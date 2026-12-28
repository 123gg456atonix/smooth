//! Processor, graphics, memory, disks, network traffic. Read only while something shows them.
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::Performance::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::DeviceIoControl;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Disk {
    pub letter: char,
    pub label: String,
    pub free: u64,
    pub total: u64,
    /// How much of the time the drive it is on was at work, 0–1.
    pub busy: f32,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Stats {
    /// 0–1.
    pub cpu: f32,
    pub gpu: f32,
    pub mem_used: u64,
    pub mem_total: u64,
    pub disks: Vec<Disk>,
    /// Bytes per second.
    pub down: f64,
    pub up: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Process {
    pub exe: String,
    pub cpu: f32,
    pub gpu: f32,
    pub memory: u64,
}

#[derive(Default)]
pub struct Sampler {
    cpu: (u64, u64),
    net: Option<(u64, u64, Instant)>,
    /// Idle time and clock of each drive, by its number.
    drives: HashMap<u32, (i64, i64)>,
    /// `(creation_time, kernel + user)` per PID for `top()`.
    per_process: HashMap<u32, (u64, u64)>,
    process_total: u64,
    top_at: Option<Instant>,
    /// `(creation_time, path)` per PID, and what Windows writes its list into.
    names: HashMap<u32, (u64, String)>,
    list: Vec<u64>,
    sampled: Option<Instant>,
    gpu: Option<Gpu>,
    engines: Vec<Engine>,
}

fn ft(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}
fn cpu_times() -> (u64, u64) {
    let (mut i, mut k, mut u) = Default::default();
    unsafe {
        let _ = GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u));
    }
    // Kernel time includes idle time.
    (ft(i), ft(k) + ft(u))
}

/// How busy one process keeps one engine of a graphics card, 0–1.
struct Engine {
    pid: u32,
    name: String,
    load: f32,
}
/// What Task Manager reads too. It covers every program, also those that belong to Windows.
struct Gpu {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
    buf: Vec<u64>,
}
impl Gpu {
    fn new() -> Option<Gpu> {
        let mut g = Gpu { query: Default::default(), counter: Default::default(), buf: vec![] };
        unsafe {
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut g.query) != 0 {
                return None;
            }
            (PdhAddEnglishCounterW(g.query, w!(r"\GPU Engine(*)\Utilization Percentage"), 0, &mut g.counter) == 0).then_some(g)
        }
    }
    /// Since the last look; the first one finds nothing.
    fn look(&mut self) -> Vec<Engine> {
        // `PDH_FMT_NOCAP100`
        const NOT_CAPPED: u32 = 0x8000;
        let format = PDH_FMT(PDH_FMT_DOUBLE.0 | NOT_CAPPED);
        let (mut size, mut n) = (0u32, 0u32);
        unsafe {
            if PdhCollectQueryData(self.query) != 0 || PdhGetFormattedCounterArrayW(self.counter, format, &mut size, &mut n, None) != PDH_MORE_DATA {
                return vec![];
            }
            self.buf.resize(size as usize / 8 + 1, 0);
            let items = self.buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            if PdhGetFormattedCounterArrayW(self.counter, format, &mut size, &mut n, Some(items)) != 0 {
                return vec![];
            }
            let all = std::slice::from_raw_parts(items, n as usize).iter();
            all.filter(|i| i.FmtValue.CStatus <= 1 && i.FmtValue.Anonymous.doubleValue > 0.0)
                .filter_map(|i| {
                    let (pid, name) = engine(&i.szName.to_string().ok()?)?;
                    Some(Engine { pid, name, load: i.FmtValue.Anonymous.doubleValue as f32 / 100.0 })
                })
                .collect()
        }
    }
}
impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}
/// `pid_42_luid_0x0_0x1_phys_0_eng_3_engtype_3D`: whose it is, and which engine of which card.
fn engine(s: &str) -> Option<(u32, String)> {
    let (pid, rest) = s.strip_prefix("pid_")?.split_once('_')?;
    Some((pid.parse().ok()?, rest.split("_engtype").next()?.to_string()))
}
/// The engine with the most to do says how busy a card is, as in Task Manager.
fn busiest<'a>(all: impl Iterator<Item = &'a Engine>) -> f32 {
    let mut sums: HashMap<&str, f32> = HashMap::new();
    for e in all {
        *sums.entry(&e.name).or_default() += e.load;
    }
    sums.into_values().fold(0.0, f32::max).min(1.0)
}

/// The beginning of `SYSTEM_PROCESS_INFORMATION`: all processes in one call, without opening any of them.
#[repr(C)]
#[derive(Clone, Copy)]
struct Entry {
    next: u32,
    threads: u32,
    private_set: i64,
    faults: u32,
    peak: u32,
    cycles: u64,
    created: u64,
    user: u64,
    kernel: u64,
    name: UNICODE_STRING,
    priority: i32,
    pid: usize,
    parent: usize,
    handles: u32,
    session: u32,
    key: usize,
    /// Virtual size, faults, working set, pools and page file, each with its peak.
    sizes: [usize; 11],
    private: usize,
}
windows::core::link!("ntdll.dll" "system" fn NtQuerySystemInformation(class: i32, out: *mut core::ffi::c_void, len: u32, needs: *mut u32) -> i32);

/// Read all processes into `buf` and go through them.
fn processes(buf: &mut Vec<u64>, mut each: impl FnMut(&Entry)) {
    const ALL_PROCESSES: i32 = 5;
    for _ in 0..4 {
        let mut needs = 0;
        let r = unsafe { NtQuerySystemInformation(ALL_PROCESSES, buf.as_mut_ptr() as _, (buf.len() * 8) as u32, &mut needs) };
        if r >= 0 {
            let mut at = 0;
            while at + size_of::<Entry>() <= buf.len() * 8 {
                let e = unsafe { ((buf.as_ptr() as *const u8).add(at) as *const Entry).read_unaligned() };
                each(&e);
                if e.next == 0 {
                    return;
                }
                at += e.next as usize;
            }
            return;
        }
        // Some more, for those that start in the meantime.
        *buf = vec![0; needs as usize / 8 + 8192];
    }
}

/// Where a program is. Windows does not say it of its own, but they are all in one folder.
fn path(pid: u32, name: &UNICODE_STRING) -> String {
    let mut buf = [0u16; 1024];
    unsafe {
        if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
            let _ = CloseHandle(p);
            if ok {
                return String::from_utf16_lossy(&buf[..len as usize]);
            }
        }
        if name.Buffer.is_null() {
            return String::new();
        }
        let name = String::from_utf16_lossy(std::slice::from_raw_parts(name.Buffer.0, name.Length as usize / 2));
        let n = GetSystemDirectoryW(Some(&mut buf)) as usize;
        let full = std::path::Path::new(&String::from_utf16_lossy(&buf[..n.min(buf.len())])).join(name);
        if full.is_file() {
            full.to_string_lossy().into_owned()
        } else {
            String::new()
        }
    }
}

impl Sampler {
    /// Whether there was no look for so long that what happened since says nothing about now.
    pub fn stale(&self) -> bool {
        self.sampled.is_none_or(|t| t.elapsed() > Duration::from_secs(5))
    }
    pub fn sample(&mut self, disks: bool, disk_activity: bool, gpu: bool) -> Stats {
        self.sampled = Some(Instant::now());
        if !gpu {
            (self.gpu, self.engines) = (None, vec![]);
        } else if self.gpu.is_none() {
            self.gpu = Gpu::new();
        }
        if let Some(g) = &mut self.gpu {
            self.engines = g.look();
        }
        let (idle, total) = cpu_times();
        let (di, dt) = (idle.saturating_sub(self.cpu.0), total.saturating_sub(self.cpu.1));
        let first = self.cpu.1 == 0;
        self.cpu = (idle, total);
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        unsafe {
            let _ = GlobalMemoryStatusEx(&mut m);
        }
        let (rx, tx) = traffic();
        let now = Instant::now();
        let (mut down, mut up) = (0.0, 0.0);
        if let Some((r0, t0, at)) = self.net {
            let s = (now - at).as_secs_f64().max(0.001);
            (down, up) = (rx.saturating_sub(r0) as f64 / s, tx.saturating_sub(t0) as f64 / s);
        }
        self.net = Some((rx, tx, now));
        let mut list = if disks { self::disks() } else { vec![] };
        if disk_activity && !list.is_empty() {
            self.activity(&mut list);
        } else {
            self.drives.clear();
        }
        Stats {
            cpu: if first || dt == 0 { 0.0 } else { 1.0 - di as f32 / dt as f32 },
            gpu: busiest(self.engines.iter()),
            mem_used: m.ullTotalPhys - m.ullAvailPhys,
            mem_total: m.ullTotalPhys,
            disks: list,
            down,
            up,
        }
    }

    /// Partitions of one drive share its activity, as in Task Manager.
    fn activity(&mut self, disks: &mut [Disk]) {
        let mut seen = std::collections::HashMap::new();
        for d in disks {
            let Some(n) = drive(d.letter) else { continue };
            let Some(now) = seen.get(&n).copied().or_else(|| drive_times(n)) else { continue };
            seen.insert(n, now);
            d.busy = self.drives.get(&n).map_or(0.0, |was| busy(*was, now));
        }
        self.drives = seen;
    }

    /// Drop cached per-process timings so reopening the widget starts fresh.
    pub fn clear_top(&mut self) {
        self.per_process.clear();
        self.process_total = 0;
        self.top_at = None;
        (self.names, self.list) = Default::default();
    }

    /// The hungriest programs, processes of one program added together: the first `n` in each of memory, processor and
    /// graphics. After `sample`, which looks at the graphics card.
    pub fn top(&mut self, n: usize) -> Vec<Process> {
        let now = Instant::now();
        // When the widget was closed (e.g. with no stats island on the bar), old deltas are stale.
        if self.top_at.is_some_and(|t| now.saturating_duration_since(t) > Duration::from_secs(5)) {
            self.clear_top();
        }
        let mut by_exe: HashMap<String, (f32, u64)> = HashMap::new();
        let (mut seen, mut names) = (HashMap::with_capacity(self.per_process.len()), HashMap::with_capacity(self.names.len()));
        let (_, total) = cpu_times();
        let dt = total.saturating_sub(self.process_total).max(1);
        processes(&mut self.list, |e| {
            let pid = e.pid as u32;
            if pid <= 4 {
                return;
            }
            let used = e.kernel + e.user;
            let cpu = process_cpu(self.per_process.get(&pid).copied(), e.created, used, dt);
            seen.insert(pid, (e.created, used));
            let exe = self.names.remove(&pid).filter(|o| o.0 == e.created).map_or_else(|| path(pid, &e.name), |o| o.1);
            if !exe.is_empty() {
                let entry = by_exe.entry(exe.clone()).or_insert((0.0, 0));
                entry.0 += cpu;
                entry.1 += e.private as u64;
            }
            names.insert(pid, (e.created, exe));
        });
        self.per_process = seen;
        self.names = names;
        self.process_total = total;
        self.top_at = Some(now);
        let mut engines: HashMap<&str, Vec<&Engine>> = HashMap::new();
        for e in &self.engines {
            if let Some((_, exe)) = self.names.get(&e.pid) {
                engines.entry(exe).or_default().push(e);
            }
        }
        let gpu = |exe: &str| engines.get(exe).map_or(0.0, |v| busiest(v.iter().copied()));
        first(by_exe.into_iter().map(|(exe, (cpu, memory))| Process { gpu: gpu(&exe), exe, cpu, memory }).collect(), n)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Memory,
    Cpu,
    Gpu,
}
/// The most first.
pub fn sort(v: &mut [Process], by: By) {
    v.sort_by(|a, b| {
        let first = match by {
            By::Memory => std::cmp::Ordering::Equal,
            By::Cpu => b.cpu.total_cmp(&a.cpu),
            By::Gpu => b.gpu.total_cmp(&a.gpu),
        };
        first.then(b.memory.cmp(&a.memory))
    });
}
/// Those that are among the first `n` in anything.
fn first(mut v: Vec<Process>, n: usize) -> Vec<Process> {
    let mut out: Vec<Process> = vec![];
    for by in [By::Memory, By::Cpu, By::Gpu] {
        sort(&mut v, by);
        for p in v.iter().take(n) {
            if !out.iter().any(|o| o.exe == p.exe) {
                out.push(p.clone());
            }
        }
    }
    out
}

fn process_cpu(old: Option<(u64, u64)>, created: u64, used: u64, dt: u64) -> f32 {
    match old {
        // Ignore a reused PID so a new process does not inherit an old one's CPU delta.
        Some((old_created, old_used)) if old_created == created && dt > 0 => used.saturating_sub(old_used) as f32 / dt as f32,
        _ => 0.0,
    }
}

fn traffic() -> (u64, u64) {
    unsafe {
        // Only the interface that leads to the internet; virtual ones would count twice.
        let mut i = 0u32;
        if GetBestInterface(u32::from_le_bytes([1, 1, 1, 1]), &mut i) != 0 {
            return (0, 0);
        }
        let mut row = MIB_IF_ROW2 { InterfaceIndex: i, ..Default::default() };
        if GetIfEntry2(&mut row).is_err() {
            return (0, 0);
        }
        (row.InOctets, row.OutOctets)
    }
}

/// The part of the time between two readings of (idle time, clock) that was not idle.
fn busy(was: (i64, i64), now: (i64, i64)) -> f32 {
    let (idle, time) = (now.0 - was.0, now.1 - was.1);
    if time <= 0 {
        return 0.0;
    }
    (1.0 - idle as f64 / time as f64).clamp(0.0, 1.0) as f32
}
/// Ask a drive something that needs no rights and does not wake it up.
fn ask<T: Default>(path: &str, code: u32) -> Option<T> {
    unsafe {
        let h = CreateFileW(&HSTRING::from(path), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok()?;
        let (mut out, mut n) = (T::default(), 0u32);
        let done = DeviceIoControl(h, code, None, 0, Some(&mut out as *mut T as _), size_of::<T>() as u32, Some(&mut n), None);
        let _ = CloseHandle(h);
        done.ok().map(|_| out)
    }
}
/// The number of the drive a letter is on. A volume over several drives has none.
fn drive(letter: char) -> Option<u32> {
    ask::<STORAGE_DEVICE_NUMBER>(&format!(r"\\.\{letter}:"), IOCTL_STORAGE_GET_DEVICE_NUMBER).map(|d| d.DeviceNumber)
}
fn drive_times(n: u32) -> Option<(i64, i64)> {
    ask::<DISK_PERFORMANCE>(&format!(r"\\.\PhysicalDrive{n}"), IOCTL_DISK_PERFORMANCE).map(|p| (p.IdleTime, p.QueryTime))
}

/// The letters of the disks that are built in, or behave like it.
pub(crate) fn fixed() -> Vec<char> {
    const FIXED: u32 = 3;
    let mask = unsafe { GetLogicalDrives() };
    let letters = (0..26u32).filter(|i| mask & (1 << i) != 0).map(|i| (b'A' + i as u8) as char);
    letters.filter(|l| unsafe { GetDriveTypeW(&HSTRING::from(format!("{l}:\\"))) == FIXED }).collect()
}
pub fn disks() -> Vec<Disk> {
    fixed()
        .into_iter()
        .filter_map(|letter| unsafe {
            let root = HSTRING::from(format!("{letter}:\\"));
            let (mut free, mut total) = (0u64, 0u64);
            GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None).ok()?;
            let mut b = [0u16; 64];
            let _ = GetVolumeInformationW(&root, Some(&mut b), None, None, None, None);
            (total > 0).then(|| Disk { letter, label: crate::util::text(&b), free, total, busy: 0.0 })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn activity_is_the_time_not_idle() {
        assert_eq!(busy((0, 0), (75, 100)), 0.25);
        assert_eq!(busy((50, 100), (50, 200)), 1.0);
        // The two clocks are not read at the very same moment.
        assert_eq!(busy((0, 0), (101, 100)), 0.0);
        assert_eq!(busy((10, 100), (10, 100)), 0.0);
        // After a drive was taken out and another has its number.
        assert_eq!(busy((500, 900), (1, 2)), 0.0);
    }
    #[test]
    fn process_cpu_ignores_reused_pids_and_clears_state() {
        assert_eq!(process_cpu(None, 10, 50, 100), 0.0);
        assert_eq!(process_cpu(Some((10, 20)), 10, 45, 100), 0.25);
        assert_eq!(process_cpu(Some((10, 20)), 99, 45, 100), 0.0);
        let mut s = Sampler { process_total: 123, top_at: Some(Instant::now()), ..Default::default() };
        s.per_process.insert(42, (10, 20));
        s.clear_top();
        assert!(s.per_process.is_empty());
        assert_eq!(s.process_total, 0);
        assert!(s.top_at.is_none());
    }
    #[test]
    fn engines_add_up_and_the_busiest_counts() {
        assert_eq!(engine("pid_42_luid_0x0_0x1_phys_0_eng_3_engtype_3D"), Some((42, "luid_0x0_0x1_phys_0_eng_3".into())));
        assert_eq!(engine("_Total"), None);
        let e = |pid, name: &str, load| Engine { pid, name: name.into(), load };
        let all = [e(1, "a", 0.25), e(2, "a", 0.5), e(1, "b", 0.5)];
        assert_eq!(busiest(all.iter()), 0.75);
        assert_eq!(busiest(all.iter().filter(|e| e.pid == 1)), 0.5);
        assert_eq!(busiest([].iter()), 0.0);
    }
    #[test]
    fn the_list_has_the_first_of_everything() {
        let p = |exe: &str, cpu, gpu, memory| Process { exe: exe.into(), cpu, gpu, memory };
        let v = first(vec![p("large", 0.0, 0.0, 9), p("busy", 0.9, 0.0, 1), p("game", 0.1, 0.9, 5), p("idle", 0.0, 0.0, 2)], 1);
        assert_eq!(v.iter().map(|p| p.exe.as_str()).collect::<Vec<_>>(), ["large", "busy", "game"]);
    }
    #[test]
    fn this_program_is_among_the_processes() {
        let mut found = None;
        processes(&mut vec![], |e| {
            if e.pid as u32 == std::process::id() {
                found = Some((e.created > 0, e.private > 1 << 16, path(e.pid as u32, &e.name)));
            }
        });
        let (created, memory, exe) = found.unwrap();
        assert!(created && memory);
        assert_eq!(exe.to_lowercase(), std::env::current_exe().unwrap().to_string_lossy().to_lowercase());
    }
    #[test]
    fn sample_skips_disks_and_clears_drive_history_when_unused() {
        let mut s = Sampler::default();
        s.drives.insert(0, (10, 20));
        let out = s.sample(false, false, false);
        assert!(out.disks.is_empty());
        assert!(s.drives.is_empty());
    }
}
