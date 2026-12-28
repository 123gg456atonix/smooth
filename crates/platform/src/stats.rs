//! Processor, memory, disks, network traffic. Read only while something shows them.
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::ProcessStatus::*;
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
    pub memory: u64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct NetApp {
    pub exe: String,
    /// Bytes per second.
    pub down: f64,
    pub up: f64,
    pub connections: u32,
}

type ConnKey = (u32, u32, u32, u32);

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
    /// `(bytes_in, bytes_out)` per established TCPv4 connection for `net_apps()`.
    per_conn: HashMap<ConnKey, (u64, u64)>,
    net_at: Option<Instant>,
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

impl Sampler {
    pub fn sample(&mut self, disks: bool, disk_activity: bool) -> Stats {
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
        Stats { cpu: if first || dt == 0 { 0.0 } else { 1.0 - di as f32 / dt as f32 }, mem_used: m.ullTotalPhys - m.ullAvailPhys, mem_total: m.ullTotalPhys, disks: list, down, up }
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
    }

    /// The hungriest programs, processes of one program added together.
    pub fn top(&mut self, n: usize, by_memory: bool) -> Vec<Process> {
        let now = Instant::now();
        // When the widget was closed (e.g. with no stats island on the bar), old deltas are stale.
        if self.top_at.is_some_and(|t| now.saturating_duration_since(t) > Duration::from_secs(5)) {
            self.clear_top();
        }
        let mut by_exe: HashMap<String, (f32, u64)> = HashMap::new();
        let mut seen = HashMap::with_capacity(self.per_process.len());
        let (_, total) = cpu_times();
        let dt = total.saturating_sub(self.process_total).max(1);
        let mut buf = [0u16; 1024];
        unsafe {
            let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return vec![] };
            let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut more = Process32FirstW(s, &mut e).is_ok();
            while more {
                let pid = e.th32ProcessID;
                if let Some(p) = (pid > 4).then(|| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()).flatten() {
                    let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
                    let _ = GetProcessMemoryInfo(p, &mut c as *mut _ as _, size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32);
                    let (mut a, mut b, mut k, mut u) = Default::default();
                    let _ = GetProcessTimes(p, &mut a, &mut b, &mut k, &mut u);
                    let mut len = buf.len() as u32;
                    let exe = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).map(|_| String::from_utf16_lossy(&buf[..len as usize])).unwrap_or_default();
                    let _ = CloseHandle(p);
                    let (created, used) = (ft(a), ft(k) + ft(u));
                    let cpu = process_cpu(self.per_process.get(&pid).copied(), created, used, dt);
                    seen.insert(pid, (created, used));
                    if !exe.is_empty() {
                        let entry = by_exe.entry(exe).or_insert((0.0, 0));
                        entry.0 += cpu;
                        entry.1 += c.PrivateUsage as u64;
                    }
                }
                more = Process32NextW(s, &mut e).is_ok();
            }
            let _ = CloseHandle(s);
        }
        self.per_process = seen;
        self.process_total = total;
        self.top_at = Some(now);
        let mut out: Vec<Process> = by_exe.into_iter().map(|(exe, (cpu, memory))| Process { exe, cpu, memory }).collect();
        if by_memory {
            out.sort_by_key(|p| std::cmp::Reverse(p.memory));
        } else {
            out.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.memory.cmp(&a.memory)));
        }
        out.truncate(n);
        out
    }

    /// Drop cached per-connection network counters so reopening the widget starts fresh.
    pub fn clear_net(&mut self) {
        self.per_conn.clear();
        self.net_at = None;
    }

    /// Apps currently using the network, grouped by executable path.
    /// Reads live TCPv4 byte deltas via `GetPerTcpConnectionEStats` (when permitted) and
    /// includes active non-loopback TCPv4/TCPv6 connection counts for every app.
    pub fn net_apps(&mut self, n: usize) -> Vec<NetApp> {
        let now = Instant::now();
        if self.net_at.is_some_and(|t| now.saturating_duration_since(t) > Duration::from_secs(5)) {
            self.clear_net();
        }
        let dt = self.net_at.map(|t| now.saturating_duration_since(t).as_secs_f64()).filter(|&s| s > 0.05);
        let mut by_exe: HashMap<String, (f64, f64, u32)> = HashMap::new();
        let mut exe_cache: HashMap<u32, Option<String>> = HashMap::new();
        let mut resolve = |pid: u32| -> Option<String> { exe_cache.entry(pid).or_insert_with(|| if pid == 0 { None } else { crate::util::process_path(pid).map(|p| p.to_lowercase()) }).clone() };
        let mut seen = HashMap::with_capacity(self.per_conn.len());
        for (row, pid) in tcp4_connections() {
            if is_loopback_v4(row.dwRemoteAddr) {
                continue;
            }
            let Some(exe) = resolve(pid) else { continue };
            let key: ConnKey = (row.dwLocalAddr, row.dwLocalPort, row.dwRemoteAddr, row.dwRemotePort);
            let mut down = 0.0;
            let mut up = 0.0;
            if let Some((rx, tx)) = tcp4_estats(&row) {
                if let (Some(secs), Some(&(rx0, tx0))) = (dt, self.per_conn.get(&key)) {
                    down = rx.saturating_sub(rx0) as f64 / secs;
                    up = tx.saturating_sub(tx0) as f64 / secs;
                }
                seen.insert(key, (rx, tx));
            }
            let e = by_exe.entry(exe).or_default();
            e.0 += down;
            e.1 += up;
            e.2 += 1;
        }
        for (remote, pid) in tcp6_connections() {
            if is_loopback_v6(&remote) {
                continue;
            }
            let Some(exe) = resolve(pid) else { continue };
            by_exe.entry(exe).or_default().2 += 1;
        }
        self.per_conn = seen;
        self.net_at = Some(now);
        let mut out: Vec<NetApp> = by_exe.into_iter().map(|(exe, (down, up, connections))| NetApp { exe, down, up, connections }).collect();
        sort_net_apps(&mut out);
        out.truncate(n);
        out
    }
}

fn is_loopback_v4(addr: u32) -> bool {
    let b = addr.to_ne_bytes();
    b[0] == 127 || addr == 0
}

fn is_loopback_v6(addr: &[u8; 16]) -> bool {
    let loopback = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
    *addr == loopback || addr.iter().all(|&b| b == 0)
}

fn sort_net_apps(list: &mut [NetApp]) {
    list.sort_by(|a, b| {
        let ra = a.down + a.up;
        let rb = b.down + b.up;
        rb.total_cmp(&ra).then_with(|| b.connections.cmp(&a.connections)).then_with(|| a.exe.cmp(&b.exe))
    });
}

fn tcp4_connections() -> Vec<(MIB_TCPROW_LH, u32)> {
    const AF_INET: u32 = 2;
    let mut size = 0u32;
    unsafe {
        let _ = GetExtendedTcpTable(None, &mut size, false, AF_INET, TCP_TABLE_OWNER_PID_CONNECTIONS, 0);
        if size < 4 {
            return vec![];
        }
        let mut buf = vec![0u8; size as usize];
        if GetExtendedTcpTable(Some(buf.as_mut_ptr() as *mut _), &mut size, false, AF_INET, TCP_TABLE_OWNER_PID_CONNECTIONS, 0) != 0 {
            return vec![];
        }
        let table = &*(buf.as_ptr() as *const MIB_TCPTABLE_OWNER_PID);
        let count = table.dwNumEntries as usize;
        let max = buf.len().saturating_sub(4) / size_of::<MIB_TCPROW_OWNER_PID>();
        let rows = std::slice::from_raw_parts(table.table.as_ptr(), count.min(max));
        rows.iter()
            .filter(|r| r.dwState == MIB_TCP_STATE_ESTAB.0 as u32)
            .map(|r| {
                let row = MIB_TCPROW_LH {
                    Anonymous: MIB_TCPROW_LH_0 { dwState: r.dwState },
                    dwLocalAddr: r.dwLocalAddr,
                    dwLocalPort: r.dwLocalPort,
                    dwRemoteAddr: r.dwRemoteAddr,
                    dwRemotePort: r.dwRemotePort,
                };
                (row, r.dwOwningPid)
            })
            .collect()
    }
}

fn tcp6_connections() -> Vec<([u8; 16], u32)> {
    const AF_INET6: u32 = 23;
    let mut size = 0u32;
    unsafe {
        let _ = GetExtendedTcpTable(None, &mut size, false, AF_INET6, TCP_TABLE_OWNER_PID_CONNECTIONS, 0);
        if size < 4 {
            return vec![];
        }
        let mut buf = vec![0u8; size as usize];
        if GetExtendedTcpTable(Some(buf.as_mut_ptr() as *mut _), &mut size, false, AF_INET6, TCP_TABLE_OWNER_PID_CONNECTIONS, 0) != 0 {
            return vec![];
        }
        let table = &*(buf.as_ptr() as *const MIB_TCP6TABLE_OWNER_PID);
        let count = table.dwNumEntries as usize;
        let max = buf.len().saturating_sub(4) / size_of::<MIB_TCP6ROW_OWNER_PID>();
        let rows = std::slice::from_raw_parts(table.table.as_ptr(), count.min(max));
        rows.iter().filter(|r| r.dwState == MIB_TCP_STATE_ESTAB.0 as u32).map(|r| (r.ucRemoteAddr, r.dwOwningPid)).collect()
    }
}

fn tcp4_estats(row: &MIB_TCPROW_LH) -> Option<(u64, u64)> {
    unsafe {
        let mut rw = TCP_ESTATS_DATA_RW_v0 { EnableCollection: false };
        let rw_bytes = std::slice::from_raw_parts_mut(&mut rw as *mut _ as *mut u8, size_of::<TCP_ESTATS_DATA_RW_v0>());
        let mut rod = TCP_ESTATS_DATA_ROD_v0::default();
        let rod_bytes = std::slice::from_raw_parts_mut(&mut rod as *mut _ as *mut u8, size_of::<TCP_ESTATS_DATA_ROD_v0>());
        if GetPerTcpConnectionEStats(row, TcpConnectionEstatsData, Some(rw_bytes), 0, None, 0, Some(rod_bytes), 0) != 0 {
            return None;
        }
        if !rw.EnableCollection {
            let on = TCP_ESTATS_DATA_RW_v0 { EnableCollection: true };
            let on_bytes = std::slice::from_raw_parts(&on as *const _ as *const u8, size_of::<TCP_ESTATS_DATA_RW_v0>());
            let _ = SetPerTcpConnectionEStats(row, TcpConnectionEstatsData, on_bytes, 0, 0);
            return None;
        }
        Some((rod.DataBytesIn, rod.DataBytesOut))
    }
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

/// Result of a memory optimization pass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CleanedMemory {
    pub freed: u64,
    pub mem_used: u64,
    pub mem_total: u64,
}

const SYSTEM_MEMORY_LIST_INFORMATION: u32 = 80;
const MEMORY_EMPTY_WORKING_SETS: u32 = 2;
const MEMORY_FLUSH_MODIFIED_LIST: u32 = 3;
const MEMORY_PURGE_STANDBY_LIST: u32 = 4;
const MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST: u32 = 5;

type NtSetSystemInformationFn = unsafe extern "system" fn(u32, *const std::ffi::c_void, u32) -> i32;

unsafe fn enable_privilege(name: PCWSTR) {
    use windows::Win32::Security::{AdjustTokenPrivileges, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY};
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token).is_err() {
            return;
        }
        let mut luid = LUID::default();
        if LookupPrivilegeValueW(None, name, &mut luid).is_ok() {
            let mut tp = TOKEN_PRIVILEGES { PrivilegeCount: 1, ..Default::default() };
            tp.Privileges[0].Luid = luid;
            tp.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
            let _ = AdjustTokenPrivileges(token, false, Some(&tp), 0, None, None);
        }
        let _ = CloseHandle(token);
    }
}

unsafe fn memory_list_command(nt: Option<NtSetSystemInformationFn>, cmd: u32) {
    if let Some(f) = nt {
        unsafe {
            let _ = f(SYSTEM_MEMORY_LIST_INFORMATION, &cmd as *const u32 as *const std::ffi::c_void, size_of::<u32>() as u32);
        }
    }
}

unsafe fn trim_process_working_sets() {
    unsafe {
        let me = GetCurrentProcessId();
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return };
        let mut pe = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(snap, &mut pe).is_ok() {
            loop {
                let pid = pe.th32ProcessID;
                if pid != 0 && pid != 4 && pid != me {
                    let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, false, pid).or_else(|_| OpenProcess(PROCESS_SET_QUOTA, false, pid));
                    if let Ok(h) = proc {
                        let _ = K32EmptyWorkingSet(h);
                        let _ = CloseHandle(h);
                    }
                }
                if Process32NextW(snap, &mut pe).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        let _ = K32EmptyWorkingSet(GetCurrentProcess());
    }
}

/// Runs both **Free up RAM** (empty system & process working sets) and **Clear Standby RAM**
/// (flush modified list, purge low-priority & full standby lists, reset system file cache).
/// Adapted from MemoryOptimizer (`sarasen33pl-bit/MemoryOptimizer`, MIT).
pub fn clean_memory() -> CleanedMemory {
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows::Win32::System::Memory::SetSystemFileCacheSize;
    unsafe {
        let query = || {
            let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
            let _ = GlobalMemoryStatusEx(&mut m);
            (m.ullAvailPhys, m.ullTotalPhys)
        };
        let (avail_before, _) = query();
        for priv_name in [w!("SeProfileSingleProcessPrivilege"), w!("SeIncreaseQuotaPrivilege"), w!("SeDebugPrivilege")] {
            enable_privilege(priv_name);
        }
        let nt: Option<NtSetSystemInformationFn> = GetModuleHandleW(w!("ntdll.dll")).ok().and_then(|m| {
            let p = GetProcAddress(m, s!("NtSetSystemInformation"))?;
            Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, NtSetSystemInformationFn>(p))
        });
        // 1. Free up RAM: empty system & process working sets.
        memory_list_command(nt, MEMORY_EMPTY_WORKING_SETS);
        trim_process_working_sets();
        // 2. Clear Standby RAM: flush modified list, purge standby lists, flush file cache.
        memory_list_command(nt, MEMORY_FLUSH_MODIFIED_LIST);
        memory_list_command(nt, MEMORY_PURGE_LOW_PRIORITY_STANDBY_LIST);
        memory_list_command(nt, MEMORY_PURGE_STANDBY_LIST);
        let _ = SetSystemFileCacheSize(usize::MAX, usize::MAX, 0);
        let (avail_after, total_after) = query();
        CleanedMemory { freed: avail_after.saturating_sub(avail_before), mem_used: total_after.saturating_sub(avail_after), mem_total: total_after }
    }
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
    fn sample_skips_disks_and_clears_drive_history_when_unused() {
        let mut s = Sampler::default();
        s.drives.insert(0, (10, 20));
        let out = s.sample(false, false);
        assert!(out.disks.is_empty());
        assert!(s.drives.is_empty());
    }
    #[test]
    fn net_apps_filters_loopback_and_sorts_by_rate_then_connections() {
        assert!(is_loopback_v4(0));
        assert!(is_loopback_v4(u32::from_ne_bytes([127, 0, 0, 1])));
        assert!(!is_loopback_v4(u32::from_ne_bytes([8, 8, 8, 8])));
        assert!(is_loopback_v6(&[0; 16]));
        assert!(is_loopback_v6(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]));
        assert!(!is_loopback_v6(&[0x20, 0x01, 0x48, 0x60, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x88, 0x88]));
        let mut apps = vec![
            NetApp { exe: "idle_a".into(), down: 0.0, up: 0.0, connections: 2 },
            NetApp { exe: "busy".into(), down: 100.0, up: 50.0, connections: 1 },
            NetApp { exe: "idle_b".into(), down: 0.0, up: 0.0, connections: 5 },
        ];
        sort_net_apps(&mut apps);
        assert_eq!(apps.iter().map(|a| a.exe.as_str()).collect::<Vec<_>>(), ["busy", "idle_b", "idle_a"]);
        let mut s = Sampler { net_at: Some(Instant::now()), ..Default::default() };
        s.per_conn.insert((1, 2, 3, 4), (10, 20));
        s.clear_net();
        assert!(s.per_conn.is_empty());
        assert!(s.net_at.is_none());
    }
}
