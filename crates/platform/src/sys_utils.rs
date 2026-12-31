//! Windows system utility actions (zero-UAC where Windows permits).
use crate::{keys, taskbar, util, wins};
use std::collections::HashSet;
use std::net::UdpSocket;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::core::{s, w};
use windows::Win32::Foundation::FreeLibrary;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_B, VK_LCONTROL, VK_LSHIFT, VK_LWIN};

const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;

/// Summary of a temporary files cleanup run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TempCleaned {
    pub freed: u64,
    pub files: usize,
    pub skipped: usize,
}

/// Primary local IP addresses discovered without sending network traffic.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IpInfo {
    pub ipv4: Option<String>,
    pub ipv6: Option<String>,
}

impl IpInfo {
    pub fn primary(&self) -> Option<&str> {
        self.ipv4.as_deref().or(self.ipv6.as_deref())
    }

    pub fn summary(&self) -> String {
        match (&self.ipv4, &self.ipv6) {
            (Some(v4), Some(v6)) => format!("{v4} · {v6}"),
            (Some(v4), None) => v4.clone(),
            (None, Some(v6)) => v6.clone(),
            (None, None) => String::new(),
        }
    }
}

/// Summary of rebuilding Explorer's icon and thumbnail cache.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IconCacheCleaned {
    pub removed: usize,
    pub skipped: usize,
}

fn stop_explorer() {
    let mut pids: Vec<u32> = taskbar::explorer_bars().into_iter().map(wins::pid).collect();
    pids.dedup();
    for p in pids {
        wins::end(p);
    }
}

fn ensure_explorer(wait: Duration) {
    // Windows usually restarts Explorer automatically.
    std::thread::sleep(wait);
    if taskbar::explorer_bars().is_empty() {
        util::run(&util::explorer(), "", false);
    }
}

/// Terminates Explorer and restarts it if Windows does not bring it back automatically.
pub fn restart_explorer() {
    stop_explorer();
    ensure_explorer(Duration::from_secs(3));
}

fn clean_dir_contents(dir: &Path, out: &mut TempCleaned) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries {
        let Ok(entry) = entry else {
            out.skipped += 1;
            continue;
        };
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            out.skipped += 1;
            continue;
        };
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            continue;
        }
        if meta.is_dir() {
            clean_dir_contents(&path, out);
            if std::fs::remove_dir(&path).is_err() {
                out.skipped += 1;
            }
        } else {
            let len = meta.len();
            match std::fs::remove_file(&path) {
                Ok(()) => {
                    out.freed += len;
                    out.files += 1;
                }
                Err(_) => out.skipped += 1,
            }
        }
    }
}

fn temp_roots() -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut roots = Vec::new();
    let mut push = |p: PathBuf| {
        let key = p.to_string_lossy().to_lowercase();
        if p.is_dir() && seen.insert(key) {
            roots.push(p);
        }
    };
    push(std::env::temp_dir());
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        push(PathBuf::from(local).join("Temp"));
    }
    roots
}

/// Removes unlocked files and empty folders under the current user's temp directories.
/// Never follows symlinks or junctions.
pub fn clean_temp() -> TempCleaned {
    let mut out = TempCleaned::default();
    for root in temp_roots() {
        clean_dir_contents(&root, &mut out);
    }
    out
}

/// Sends `Win + Ctrl + Shift + B` to ask Windows to reset the graphics driver.
pub fn restart_graphics_driver() -> bool {
    // Give the context menu a moment to dismiss before injecting the chord.
    std::thread::sleep(Duration::from_millis(50));
    keys::shortcut(&[VK_LWIN, VK_LCONTROL, VK_LSHIFT], VK_B)
}

fn probe_local_ip(bind: &str, target: &str) -> Option<String> {
    let sock = UdpSocket::bind(bind).ok()?;
    sock.connect(target).ok()?;
    let ip = sock.local_addr().ok()?.ip();
    (!ip.is_loopback() && !ip.is_unspecified()).then(|| ip.to_string())
}

/// Resolves the machine's primary local IPv4 and IPv6 addresses via OS routing tables.
pub fn local_ip_addresses() -> IpInfo {
    IpInfo {
        ipv4: probe_local_ip("0.0.0.0:0", "1.1.1.1:80"),
        ipv6: probe_local_ip("[::]:0", "[2606:4700:4700::1111]:80"),
    }
}

fn is_explorer_cache_file(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".db") && (lower.starts_with("iconcache") || lower.starts_with("thumbcache"))
}

fn remove_cache_files(local_app_data: &Path) -> IconCacheCleaned {
    let mut out = IconCacheCleaned::default();
    let legacy = local_app_data.join("IconCache.db");
    if legacy.is_file() {
        match std::fs::remove_file(&legacy) {
            Ok(()) => out.removed += 1,
            Err(_) => out.skipped += 1,
        }
    }
    let explorer_dir = local_app_data.join("Microsoft").join("Windows").join("Explorer");
    if let Ok(entries) = std::fs::read_dir(explorer_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            if is_explorer_cache_file(&name.to_string_lossy()) {
                match std::fs::remove_file(entry.path()) {
                    Ok(()) => out.removed += 1,
                    Err(_) => out.skipped += 1,
                }
            }
        }
    }
    out
}

/// Stops Explorer, removes icon and thumbnail cache `.db` files under `%LOCALAPPDATA%`,
/// and ensures Explorer is running again.
pub fn rebuild_icon_cache() -> IconCacheCleaned {
    stop_explorer();
    // Wait briefly so Explorer releases its memory-mapped cache handles.
    std::thread::sleep(Duration::from_millis(600));
    let out = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).map(|p| remove_cache_files(&p)).unwrap_or_default();
    ensure_explorer(Duration::from_secs(2));
    out
}

/// Flushes the Windows DNS resolver cache via `dnsapi.dll!DnsFlushResolverCache`.
pub fn flush_dns() -> Result<(), String> {
    type DnsFlushFn = unsafe extern "system" fn() -> i32;
    unsafe {
        let module = LoadLibraryW(w!("dnsapi.dll")).map_err(|e| e.message())?;
        let proc = GetProcAddress(module, s!("DnsFlushResolverCache"));
        let res = match proc {
            Some(p) => {
                let f: DnsFlushFn = std::mem::transmute::<unsafe extern "system" fn() -> isize, DnsFlushFn>(p);
                if f() != 0 { Ok(()) } else { Err("DnsFlushResolverCache failed".into()) }
            }
            None => Err("DnsFlushResolverCache unavailable".into()),
        };
        let _ = FreeLibrary(module);
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explorer_cache_file_matcher() {
        assert!(is_explorer_cache_file("iconcache_32.db"));
        assert!(is_explorer_cache_file("ThumbCache_256.DB"));
        assert!(is_explorer_cache_file("iconcache_idx.db"));
        assert!(!is_explorer_cache_file("notes.db"));
        assert!(!is_explorer_cache_file("iconcache_32.txt"));
    }

    #[test]
    fn clean_dir_contents_removes_files_and_empty_dirs_keeping_root() {
        let root = std::env::temp_dir().join(format!("smooth-sysutils-test-{}", std::process::id()));
        let sub = root.join("nested");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(root.join("a.tmp"), b"12345").unwrap();
        std::fs::write(sub.join("b.tmp"), b"67890").unwrap();

        let mut out = TempCleaned::default();
        clean_dir_contents(&root, &mut out);

        assert!(root.is_dir(), "root directory must remain");
        assert!(!sub.exists(), "empty subdir should be removed");
        assert_eq!(out.files, 2);
        assert_eq!(out.freed, 10);
        assert_eq!(out.skipped, 0);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn ip_info_primary_and_summary() {
        let both = IpInfo { ipv4: Some("192.168.1.10".into()), ipv6: Some("fe80::1".into()) };
        assert_eq!(both.primary(), Some("192.168.1.10"));
        assert_eq!(both.summary(), "192.168.1.10 · fe80::1");
        let only_v6 = IpInfo { ipv4: None, ipv6: Some("fe80::1".into()) };
        assert_eq!(only_v6.primary(), Some("fe80::1"));
        assert_eq!(IpInfo::default().primary(), None);
        assert_eq!(IpInfo::default().summary(), "");
    }
}
