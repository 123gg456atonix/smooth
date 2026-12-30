//! Single-thread `WaitForMultipleObjects` multiplexer for lightweight Win32 kernel-handle watchers.
//!
//! Avoids dedicating a separate 512 KB-stack OS thread to each registry key or directory notification.
use std::sync::{mpsc, Mutex, OnceLock};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects, INFINITE};

type OnSignal = Box<dyn FnMut() -> bool + Send>;

struct Entry {
    handle: isize,
    on_signal: OnSignal,
    on_drop: Option<Box<dyn FnOnce() + Send>>,
}

struct Hub {
    wake: isize,
    tx: mpsc::Sender<Cmd>,
}

enum Cmd {
    Add(Entry),
    Remove(isize),
}

const MAX_WATCHES: usize = 63; // Slot 0 is reserved for the wake event (MAXIMUM_WAIT_OBJECTS = 64).

static HUB: OnceLock<Mutex<Option<Hub>>> = OnceLock::new();

fn hub() -> Option<Hub> {
    let cell = HUB.get_or_init(|| Mutex::new(None));
    let mut guard = cell.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(h) = guard.as_ref() {
        return Some(Hub { wake: h.wake, tx: h.tx.clone() });
    }
    let wake = unsafe { CreateEventW(None, false, false, None).ok()? };
    let wake_raw = wake.0 as isize;
    let (tx, rx) = mpsc::channel::<Cmd>();
    crate::util::thread("handle-watch", move || {
        let mut entries: Vec<Entry> = Vec::new();
        let mut handles: Vec<HANDLE> = Vec::with_capacity(64);
        loop {
            while let Ok(cmd) = rx.try_recv() {
                match cmd {
                    Cmd::Add(e) if entries.len() < MAX_WATCHES => entries.push(e),
                    Cmd::Add(mut e) => {
                        if let Some(drop_fn) = e.on_drop.take() {
                            drop_fn();
                        }
                    }
                    Cmd::Remove(h) => {
                        if let Some(pos) = entries.iter().position(|e| e.handle == h) {
                            let mut e = entries.remove(pos);
                            if let Some(drop_fn) = e.on_drop.take() {
                                drop_fn();
                            }
                        }
                    }
                }
            }
            handles.clear();
            handles.push(HANDLE(wake_raw as _));
            for e in &entries {
                handles.push(HANDLE(e.handle as _));
            }
            let r = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
            let idx = r.0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
            if idx == 0 {
                continue;
            }
            if let Some(pos) = idx.checked_sub(1).filter(|i| *i < entries.len()) {
                let keep = (entries[pos].on_signal)();
                if !keep {
                    let mut e = entries.remove(pos);
                    if let Some(drop_fn) = e.on_drop.take() {
                        drop_fn();
                    }
                }
            } else {
                break;
            }
        }
        for mut e in entries {
            if let Some(drop_fn) = e.on_drop.take() {
                drop_fn();
            }
        }
        unsafe {
            let _ = CloseHandle(HANDLE(wake_raw as _));
        }
    });
    let h = Hub { wake: wake_raw, tx };
    *guard = Some(Hub { wake: h.wake, tx: h.tx.clone() });
    Some(h)
}

/// Registers a kernel handle with the shared `WaitForMultipleObjects` thread.
/// `on_signal` returns `true` to keep watching or `false` to unregister and invoke `on_drop`.
pub fn register(handle: HANDLE, on_signal: impl FnMut() -> bool + Send + 'static, on_drop: impl FnOnce() + Send + 'static) -> bool {
    let Some(h) = hub() else { return false };
    let ok = h.tx.send(Cmd::Add(Entry { handle: handle.0 as isize, on_signal: Box::new(on_signal), on_drop: Some(Box::new(on_drop)) })).is_ok();
    if ok {
        unsafe {
            let _ = SetEvent(HANDLE(h.wake as _));
        }
    }
    ok
}

/// Unregisters a previously registered handle and runs its `on_drop` cleanup on the watcher thread.
pub fn unregister(handle: HANDLE) {
    if let Some(cell) = HUB.get() {
        if let Some(h) = cell.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            let _ = h.tx.send(Cmd::Remove(handle.0 as isize));
            unsafe {
                let _ = SetEvent(HANDLE(h.wake as _));
            }
        }
    }
}
