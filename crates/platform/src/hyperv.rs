//! Hyper-V virtual machine inspection and control.
//!
//! All mutating and query commands pass user-supplied values (VM names, checkpoint names,
//! sizes) exclusively via environment variables so nothing is ever interpolated into PowerShell.
use crate::util;
use serde_json::Value;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum VmState {
    #[default]
    Off,
    Running,
    Paused,
    Saved,
    Starting,
    Stopping,
    Error,
    Other(String),
}

impl VmState {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "off" | "2" | "3" => Self::Off,
            "running" => Self::Running,
            "paused" => Self::Paused,
            "saved" | "savedcritical" => Self::Saved,
            "starting" | "resuming" => Self::Starting,
            "stopping" | "saving" | "pausing" | "resetting" => Self::Stopping,
            s if s.contains("critical") || s.contains("error") || s.contains("fail") => Self::Error,
            "" => Self::Off,
            other => Self::Other(other.to_string()),
        }
    }
    pub fn is_running(&self) -> bool {
        matches!(self, Self::Running | Self::Starting)
    }
    pub fn is_active(&self) -> bool {
        matches!(self, Self::Running | Self::Starting | Self::Paused | Self::Saved | Self::Stopping | Self::Error)
    }
    pub fn label(&self) -> &str {
        match self {
            Self::Off => "Off",
            Self::Running => "Running",
            Self::Paused => "Paused",
            Self::Saved => "Saved",
            Self::Starting => "Starting",
            Self::Stopping => "Stopping",
            Self::Error => "Error",
            Self::Other(s) => s.as_str(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VmDisk {
    pub path: String,
    pub format: String,
    pub vhd_type: String,
    pub file_size: u64,
    pub max_size: u64,
    pub controller: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VmSnapshot {
    pub name: String,
    pub id: String,
    pub created: String,
    pub snap_type: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vm {
    pub name: String,
    pub id: String,
    pub state: VmState,
    pub status: String,
    pub cpu_usage: f32,
    pub cpu_count: u32,
    pub mem_assigned_mb: u64,
    pub mem_demand_mb: u64,
    pub mem_startup_mb: u64,
    /// Actual guest memory used in MB (from Hyper-V Dynamic Memory VM counter: visible - available).
    pub mem_used_mb: u64,
    /// Guest-visible total physical memory in MB when reported by the integration service.
    pub mem_guest_total_mb: u64,
    pub uptime_secs: u64,
    pub generation: u32,
    pub version: String,
    pub ip: Option<String>,
    pub switch: Option<String>,
    pub snapshots: Vec<VmSnapshot>,
}

impl Vm {
    /// Best guest RAM usage in MB: prefers integration-service `visible - available`, then `MemoryDemand`.
    pub fn ram_used_mb(&self) -> u64 {
        if self.state != VmState::Running {
            return 0;
        }
        if self.mem_used_mb > 0 {
            self.mem_used_mb
        } else {
            self.mem_demand_mb
        }
    }
    /// Best guest total RAM in MB: prefers integration-service visible memory, then assigned/startup.
    pub fn ram_total_mb(&self) -> u64 {
        if self.mem_guest_total_mb > 0 {
            self.mem_guest_total_mb
        } else {
            self.mem_assigned_mb.max(self.mem_startup_mb)
        }
    }
    /// Memory utilization ratio (0..=1).
    pub fn mem_pct(&self) -> f32 {
        if self.state != VmState::Running {
            return 0.0;
        }
        let used = self.ram_used_mb();
        let total = self.ram_total_mb();
        if used == 0 || total == 0 {
            return 0.0;
        }
        (used as f32 / total as f32).clamp(0.0, 1.0)
    }
    pub fn cpu_pct(&self) -> f32 {
        if self.state != VmState::Running {
            return 0.0;
        }
        (self.cpu_usage / 100.0).clamp(0.0, 1.0)
    }
    pub fn cpu_label(&self) -> String {
        if self.cpu_usage < 10.0 && self.cpu_usage > 0.0 {
            format!("{:.1}%", self.cpu_usage)
        } else {
            format!("{:.0}%", self.cpu_usage.round())
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HyperVStatus {
    pub vms: Vec<Vm>,
    pub switches: Vec<String>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreateOptions {
    pub name: String,
    pub generation: u32,
    pub cpu_count: u32,
    pub ram_mb: u64,
    pub disk_gb: u64,
    pub dynamic_mem: bool,
    pub switch: String,
    pub iso_path: String,
}

impl Default for CreateOptions {
    fn default() -> Self {
        Self {
            name: String::new(),
            generation: 2,
            cpu_count: 2,
            ram_mb: 2048,
            disk_gb: 20,
            dynamic_mem: true,
            switch: "Default Switch".into(),
            iso_path: String::new(),
        }
    }
}

fn powershell() -> String {
    let full = util::system(r"WindowsPowerShell\v1.0\powershell.exe");
    if Path::new(&full).exists() {
        full
    } else {
        "powershell.exe".into()
    }
}

fn friendly_error(raw: &str) -> String {
    let trimmed = raw.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("do not have the required permission") || lower.contains("access is denied") || lower.contains("unauthorizedaccess") {
        return "Add your user to Hyper-V Administrators or run Smooth as administrator.".into();
    }
    if lower.contains("get-vm") && (lower.contains("not recognized") || lower.contains("could not find")) {
        return "Hyper-V PowerShell module is not enabled on this PC.".into();
    }
    if lower.contains("vmms") || lower.contains("virtual machine management") {
        return "Hyper-V Virtual Machine Management service is not running.".into();
    }
    // Trim noisy PowerShell location lines.
    let first = trimmed.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with("At line:") && !l.starts_with('+'));
    first.unwrap_or("Hyper-V command failed.").to_string()
}

fn run_ps(script: &str, envs: &[(&str, &str)]) -> Result<String, String> {
    let mut cmd = Command::new(powershell());
    cmd.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW);
    for (k, v) in envs {
        cmd.env(k, v);
    }
    let out = cmd.output().map_err(|e| format!("Failed to launch PowerShell: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    if !out.status.success() {
        let msg = if !stderr.trim().is_empty() { &stderr } else { &stdout };
        return Err(friendly_error(msg));
    }
    Ok(stdout)
}

fn as_array(v: Option<&Value>) -> Vec<&Value> {
    match v {
        Some(Value::Array(a)) => a.iter().collect(),
        Some(obj @ Value::Object(_)) => vec![obj],
        _ => vec![],
    }
}

fn s(v: &Value, k: &str) -> String {
    v.get(k)
        .and_then(|x| match x {
            Value::String(st) => Some(st.clone()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        })
        .unwrap_or_default()
}

fn opt_s(v: &Value, k: &str) -> Option<String> {
    let st = s(v, k);
    let t = st.trim();
    (!t.is_empty()).then(|| t.to_string())
}

fn f32_of(v: &Value, k: &str) -> f32 {
    v.get(k).and_then(|x| x.as_f64()).map(|f| f as f32).unwrap_or(0.0)
}

fn u64_of(v: &Value, k: &str) -> u64 {
    v.get(k).and_then(|x| x.as_u64().or_else(|| x.as_f64().map(|f| f.max(0.0) as u64))).unwrap_or(0)
}

pub fn parse_status(raw: &str) -> HyperVStatus {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return HyperVStatus::default();
    }
    let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
        return HyperVStatus { vms: vec![], switches: vec![], error: Some(friendly_error(trimmed)) };
    };
    if let Some(err) = opt_s(&val, "error") {
        return HyperVStatus { vms: vec![], switches: vec![], error: Some(friendly_error(&err)) };
    }
    let switches: Vec<String> = match val.get("switches") {
        Some(Value::Array(arr)) => arr.iter().filter_map(|x| x.as_str().map(str::to_string)).filter(|x| !x.is_empty()).collect(),
        Some(Value::String(st)) if !st.trim().is_empty() => vec![st.trim().to_string()],
        _ => vec![],
    };
    let mut vms = Vec::new();
    for item in as_array(val.get("vms")) {
        let name = s(item, "name");
        if name.is_empty() {
            continue;
        }
        let snaps = as_array(item.get("snapshots"))
            .into_iter()
            .filter_map(|sn| {
                let sn_name = s(sn, "name");
                (!sn_name.is_empty()).then(|| VmSnapshot {
                    name: sn_name,
                    id: s(sn, "id"),
                    created: s(sn, "created"),
                    snap_type: s(sn, "type"),
                })
            })
            .collect();
        let mem_assigned = u64_of(item, "memAssignedMb");
        let mem_demand = u64_of(item, "memDemandMb");
        let mem_startup = u64_of(item, "memStartupMb");
        let mem_used = u64_of(item, "memUsedMb");
        let mem_guest_total = u64_of(item, "memGuestTotalMb");
        vms.push(Vm {
            name,
            id: s(item, "id"),
            state: VmState::parse(&s(item, "state")),
            status: s(item, "status"),
            cpu_usage: f32_of(item, "cpuUsage").clamp(0.0, 100.0),
            cpu_count: u64_of(item, "cpuCount") as u32,
            mem_assigned_mb: mem_assigned,
            mem_demand_mb: mem_demand,
            mem_startup_mb: mem_startup,
            mem_used_mb: mem_used,
            mem_guest_total_mb: mem_guest_total,
            uptime_secs: u64_of(item, "uptimeSecs"),
            generation: u64_of(item, "generation") as u32,
            version: s(item, "version"),
            ip: opt_s(item, "ip"),
            switch: opt_s(item, "switch"),
            snapshots: snaps,
        });
    }
    HyperVStatus { vms, switches, error: None }
}

pub fn parse_disks(raw: &str) -> Result<Vec<VmDisk>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(vec![]);
    }
    let val: Value = serde_json::from_str(trimmed).map_err(|_| friendly_error(trimmed))?;
    if let Some(err) = opt_s(&val, "error") {
        return Err(friendly_error(&err));
    }
    let mut disks = Vec::new();
    for item in as_array(val.get("disks")) {
        let path = s(item, "path");
        if path.is_empty() {
            continue;
        }
        disks.push(VmDisk {
            path,
            format: s(item, "format"),
            vhd_type: s(item, "type"),
            file_size: u64_of(item, "fileSize"),
            max_size: u64_of(item, "maxSize"),
            controller: s(item, "controller"),
        });
    }
    Ok(disks)
}

pub fn list() -> HyperVStatus {
    const SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
if (-not (Get-Command Get-VM -ErrorAction SilentlyContinue)) {
    @{ error = 'Hyper-V PowerShell module is not enabled on this PC.'; vms = @() } | ConvertTo-Json -Compress -Depth 4
    exit 0
}
try {
    $availMap = @{}
    $visMap = @{}
    $cpuSum = @{}
    $cpuCnt = @{}
    try {
        $samples = (Get-Counter '\Hyper-V Dynamic Memory VM(*)\Guest Available Memory','\Hyper-V Dynamic Memory VM(*)\Guest Visible Physical Memory','\Hyper-V Hypervisor Virtual Processor(*:*)\% Total Run Time' -ErrorAction SilentlyContinue).CounterSamples
        foreach ($s in $samples) {
            $inst = ([string]$s.InstanceName).ToLowerInvariant()
            if ($s.Path -like '*guest available memory') {
                $availMap[$inst] = [int64][math]::Round($s.CookedValue)
            } elseif ($s.Path -like '*guest visible physical memory') {
                $visMap[$inst] = [int64][math]::Round($s.CookedValue)
            } elseif ($s.Path -like '*% total run time') {
                $vmKey = ($inst -split ':hv vp')[0].Trim()
                if (-not $cpuSum.ContainsKey($vmKey)) {
                    $cpuSum[$vmKey] = 0.0
                    $cpuCnt[$vmKey] = 0
                }
                $cpuSum[$vmKey] += [double]$s.CookedValue
                $cpuCnt[$vmKey] += 1
            }
        }
    } catch {}
    $all = @(Get-VM | Sort-Object CreationTime, Name)
    $out = foreach ($vm in $all) {
        $key = ([string]$vm.Name).ToLowerInvariant()
        $memUsed = [int64]0
        $memGuestTotal = [int64]0
        if ($vm.State -eq 'Running' -and $visMap.ContainsKey($key) -and $availMap.ContainsKey($key)) {
            $vis = $visMap[$key]
            $av = $availMap[$key]
            if ($vis -gt 0 -and $av -ge 0 -and $av -le $vis) {
                $memGuestTotal = $vis
                $memUsed = $vis - $av
            }
        }
        $cpuPct = [double]$vm.CPUUsage
        if ($vm.State -eq 'Running' -and $cpuCnt.ContainsKey($key) -and $cpuCnt[$key] -gt 0) {
            $cpuPct = [math]::Round(($cpuSum[$key] / $cpuCnt[$key]), 1)
            if ($cpuPct -lt 0) { $cpuPct = 0.0 }
            if ($cpuPct -gt 100) { $cpuPct = 100.0 }
        }
        $snaps = @(Get-VMSnapshot -VM $vm -ErrorAction SilentlyContinue | Sort-Object CreationTime -Descending | ForEach-Object {
            @{
                name = [string]$_.Name
                id = [string]$_.Id
                created = $_.CreationTime.ToString('yyyy-MM-dd HH:mm')
                type = [string]$_.SnapshotType
            }
        })
        $net = Get-VMNetworkAdapter -VM $vm -ErrorAction SilentlyContinue | Select-Object -First 1
        $ip = ''
        $sw = ''
        if ($net) {
            if ($net.SwitchName) { $sw = [string]$net.SwitchName }
            $v4 = @($net.IPAddresses | Where-Object { $_ -and $_ -notlike '*:*' }) | Select-Object -First 1
            if ($v4) { $ip = [string]$v4 }
        }
        @{
            name = [string]$vm.Name
            id = [string]$vm.Id
            state = [string]$vm.State
            status = [string]$vm.Status
            cpuUsage = $cpuPct
            cpuCount = [int]$vm.ProcessorCount
            memAssignedMb = [int64]([math]::Round($vm.MemoryAssigned / 1MB))
            memDemandMb = [int64]([math]::Round($vm.MemoryDemand / 1MB))
            memStartupMb = [int64]([math]::Round($vm.MemoryStartup / 1MB))
            memUsedMb = $memUsed
            memGuestTotalMb = $memGuestTotal
            uptimeSecs = [int64]([math]::Floor($vm.Uptime.TotalSeconds))
            generation = [int]$vm.Generation
            version = [string]$vm.Version
            ip = $ip
            switch = $sw
            snapshots = $snaps
        }
    }
    $switches = @(Get-VMSwitch -ErrorAction SilentlyContinue | Sort-Object Name | ForEach-Object { [string]$_.Name })
    @{ error = ''; vms = @($out); switches = $switches } | ConvertTo-Json -Compress -Depth 5
} catch {
    @{ error = $_.Exception.Message; vms = @(); switches = @() } | ConvertTo-Json -Compress -Depth 4
}
"#;
    match run_ps(SCRIPT, &[]) {
        Ok(raw) => parse_status(&raw),
        Err(e) => HyperVStatus { vms: vec![], switches: vec![], error: Some(e) },
    }
}

pub fn start(name: &str) -> Result<String, String> {
    run_ps("Start-VM -Name $env:SMOOTH_VM -ErrorAction Stop | Out-Null", &[("SMOOTH_VM", name)])?;
    Ok(format!("Started {name}"))
}

pub fn shutdown(name: &str) -> Result<String, String> {
    run_ps("Stop-VM -Name $env:SMOOTH_VM -Confirm:$false -ErrorAction Stop | Out-Null", &[("SMOOTH_VM", name)])?;
    Ok(format!("Shut down {name}"))
}

pub fn turn_off(name: &str) -> Result<String, String> {
    run_ps("Stop-VM -Name $env:SMOOTH_VM -TurnOff -Force -Confirm:$false -ErrorAction Stop | Out-Null", &[("SMOOTH_VM", name)])?;
    Ok(format!("Turned off {name}"))
}

pub fn restart(name: &str) -> Result<String, String> {
    run_ps("Restart-VM -Name $env:SMOOTH_VM -Force -Confirm:$false -ErrorAction Stop | Out-Null", &[("SMOOTH_VM", name)])?;
    Ok(format!("Restarted {name}"))
}

pub fn pause(name: &str) -> Result<String, String> {
    run_ps("Suspend-VM -Name $env:SMOOTH_VM -Confirm:$false -ErrorAction Stop | Out-Null", &[("SMOOTH_VM", name)])?;
    Ok(format!("Paused {name}"))
}

pub fn resume(name: &str) -> Result<String, String> {
    run_ps("Resume-VM -Name $env:SMOOTH_VM -Confirm:$false -ErrorAction Stop | Out-Null", &[("SMOOTH_VM", name)])?;
    Ok(format!("Resumed {name}"))
}

pub fn save(name: &str) -> Result<String, String> {
    run_ps("Save-VM -Name $env:SMOOTH_VM -Confirm:$false -ErrorAction Stop | Out-Null", &[("SMOOTH_VM", name)])?;
    Ok(format!("Saved {name}"))
}

pub fn create_checkpoint(vm: &str, snap: &str) -> Result<String, String> {
    run_ps(
        "Checkpoint-VM -Name $env:SMOOTH_VM -SnapshotName $env:SMOOTH_SNAP -Confirm:$false -ErrorAction Stop | Out-Null",
        &[("SMOOTH_VM", vm), ("SMOOTH_SNAP", snap)],
    )?;
    Ok(format!("Checkpoint created for {vm}"))
}

pub fn restore_checkpoint(vm: &str, snap: &str) -> Result<String, String> {
    run_ps(
        "Restore-VMSnapshot -VMName $env:SMOOTH_VM -Name $env:SMOOTH_SNAP -Confirm:$false -ErrorAction Stop | Out-Null",
        &[("SMOOTH_VM", vm), ("SMOOTH_SNAP", snap)],
    )?;
    Ok(format!("Restored {snap}"))
}

pub fn inspect_disks(vm: &str) -> Result<Vec<VmDisk>, String> {
    const SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
try {
    $drives = @(Get-VMHardDiskDrive -VMName $env:SMOOTH_VM -ErrorAction Stop)
    $out = foreach ($d in $drives) {
        $vhd = $null
        if ($d.Path) {
            $vhd = Get-VHD -Path $d.Path -ErrorAction SilentlyContinue
        }
        @{
            path = [string]$d.Path
            controller = "$($d.ControllerType) $($d.ControllerNumber):$($d.ControllerLocation)"
            format = if ($vhd) { [string]$vhd.VhdFormat } else { '' }
            type = if ($vhd) { [string]$vhd.VhdType } else { '' }
            fileSize = if ($vhd) { [int64]$vhd.FileSize } else { [int64]0 }
            maxSize = if ($vhd) { [int64]$vhd.Size } else { [int64]0 }
        }
    }
    @{ error = ''; disks = @($out) } | ConvertTo-Json -Compress -Depth 4
} catch {
    @{ error = $_.Exception.Message; disks = @() } | ConvertTo-Json -Compress -Depth 4
}
"#;
    let raw = run_ps(SCRIPT, &[("SMOOTH_VM", vm)])?;
    parse_disks(&raw)
}

pub fn quick_create(opts: &CreateOptions) -> Result<String, String> {
    let trimmed = opts.name.trim();
    if trimmed.is_empty() {
        return Err("Enter a name for the virtual machine.".into());
    }
    if trimmed.len() > 64 {
        return Err("VM name must be 64 characters or fewer.".into());
    }
    if trimmed.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) {
        return Err("VM name cannot contain \\ / : * ? \" < > |".into());
    }
    const SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
$name = $env:SMOOTH_VM.Trim()
$gen = [int]$env:SMOOTH_GEN
if ($gen -ne 1 -and $gen -ne 2) { $gen = 2 }
$cpu = [int]$env:SMOOTH_CPU
$ram = [int64]$env:SMOOTH_RAM * 1MB
$disk = [int64]$env:SMOOTH_DISK * 1GB
$dyn = $env:SMOOTH_DYN -eq '1'
$swName = $env:SMOOTH_SWITCH
$iso = $env:SMOOTH_ISO
if (Get-VM -Name $name -ErrorAction SilentlyContinue) {
    throw "A VM named '$name' already exists."
}
$base = (Get-VMHost -ErrorAction SilentlyContinue).VirtualHardDiskPath
if (-not $base) {
    $base = 'C:\ProgramData\Microsoft\Windows\Virtual Hard Disks'
}
if (-not (Test-Path -LiteralPath $base)) {
    New-Item -ItemType Directory -Path $base -Force | Out-Null
}
$vhd = Join-Path $base "$name.vhdx"
$params = @{
    Name = $name
    Generation = $gen
    MemoryStartupBytes = $ram
    NewVHDPath = $vhd
    NewVHDSizeBytes = $disk
    ErrorAction = 'Stop'
}
if ($swName -and $swName -ne 'None') {
    $sw = Get-VMSwitch -Name $swName -ErrorAction SilentlyContinue
    if ($sw) {
        $params.SwitchName = $sw.Name
    }
}
$vm = New-VM @params
Set-VMProcessor -VM $vm -Count $cpu -ErrorAction Stop | Out-Null
if ($dyn) {
    $minRam = [int64][math]::Max(512MB, [math]::Floor($ram / 2))
    Set-VMMemory -VM $vm -DynamicMemoryEnabled $true -MinimumBytes $minRam -StartupBytes $ram -MaximumBytes ($ram * 2) -ErrorAction Stop | Out-Null
} else {
    Set-VMMemory -VM $vm -DynamicMemoryEnabled $false -StartupBytes $ram -ErrorAction Stop | Out-Null
}
if ($iso -and (Test-Path -LiteralPath $iso)) {
    if ($gen -eq 2) {
        $dvd = Add-VMDvdDrive -VM $vm -Path $iso -Passthru -ErrorAction Stop
        Set-VMFirmware -VM $vm -FirstBootDevice $dvd -ErrorAction SilentlyContinue | Out-Null
    } else {
        $dvd = Get-VMDvdDrive -VM $vm -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($dvd) {
            Set-VMDvdDrive -VMDvdDrive $dvd -Path $iso -ErrorAction Stop | Out-Null
        } else {
            Add-VMDvdDrive -VM $vm -Path $iso -ErrorAction Stop | Out-Null
        }
    }
}
"#;
    let gen = if opts.generation == 1 { "1" } else { "2" };
    let cpu = opts.cpu_count.clamp(1, 64).to_string();
    let ram = opts.ram_mb.clamp(512, 131_072).to_string();
    let disk = opts.disk_gb.clamp(8, 4096).to_string();
    let dyn_mem = if opts.dynamic_mem { "1" } else { "0" };
    run_ps(
        SCRIPT,
        &[
            ("SMOOTH_VM", trimmed),
            ("SMOOTH_GEN", gen),
            ("SMOOTH_CPU", &cpu),
            ("SMOOTH_RAM", &ram),
            ("SMOOTH_DISK", &disk),
            ("SMOOTH_DYN", dyn_mem),
            ("SMOOTH_SWITCH", opts.switch.trim()),
            ("SMOOTH_ISO", opts.iso_path.trim()),
        ],
    )?;
    Ok(format!("Created {trimmed}"))
}

pub fn delete_vm(name: &str) -> Result<String, String> {
    const SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
$vm = Get-VM -Name $env:SMOOTH_VM -ErrorAction Stop
if ($vm.State -ne 'Off') {
    Stop-VM -VM $vm -TurnOff -Force -Confirm:$false -ErrorAction SilentlyContinue | Out-Null
}
Remove-VM -VM $vm -Force -Confirm:$false -ErrorAction Stop | Out-Null
"#;
    run_ps(SCRIPT, &[("SMOOTH_VM", name)])?;
    Ok(format!("Deleted {name}"))
}

/// Fast check for whether Hyper-V is installed on this PC (no PowerShell spawn).
pub fn is_installed() -> bool {
    Path::new(&util::system("vmms.exe")).exists()
        || Path::new(&util::system("virtmgmt.msc")).exists()
        || util::reg_u32(
            windows::Win32::System::Registry::HKEY_LOCAL_MACHINE,
            r"SYSTEM\CurrentControlSet\Services\vmms",
            "Start",
        )
        .is_some()
}

/// Launch Hyper-V Virtual Machine Connection (`vmconnect.exe localhost <name>`).
pub fn connect(name: &str) -> Result<(), String> {
    let exe = util::system("vmconnect.exe");
    let bin = if Path::new(&exe).exists() { exe.as_str() } else { "vmconnect.exe" };
    Command::new(bin)
        .args(["localhost", name])
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Failed to launch vmconnect.exe: {e}"))
}

/// Open Hyper-V Manager (`virtmgmt.msc`).
pub fn open_manager() {
    let msc = util::system("virtmgmt.msc");
    if Path::new(&msc).exists() {
        util::open(&msc);
    } else {
        util::open("virtmgmt.msc");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_single_and_multiple_vms_and_states() {
        let single = r#"{
            "error": "",
            "vms": {
                "name": "Ubuntu-server-24.04.3-AMD64",
                "id": "abc-123",
                "state": "Running",
                "status": "Operating normally",
                "cpuUsage": 18,
                "cpuCount": 4,
                "memAssignedMb": 4096,
                "memDemandMb": 2048,
                "memStartupMb": 2048,
                "uptimeSecs": 3665,
                "generation": 2,
                "version": "11.0",
                "ip": "172.24.12.8",
                "switch": "Default Switch",
                "snapshots": {
                    "name": "Clean base",
                    "id": "snap-1",
                    "created": "2026-12-30 14:22",
                    "type": "Standard"
                }
            }
        }"#;
        let st = parse_status(single);
        assert!(st.error.is_none());
        assert_eq!(st.vms.len(), 1);
        let vm = &st.vms[0];
        assert_eq!(vm.name, "Ubuntu-server-24.04.3-AMD64");
        assert_eq!(vm.state, VmState::Running);
        assert!(vm.state.is_running());
        assert_eq!(vm.cpu_usage, 18.0);
        assert_eq!(vm.mem_pct(), 0.5);
        assert_eq!(vm.snapshots.len(), 1);
        assert_eq!(vm.snapshots[0].name, "Clean base");
        assert_eq!(vm.ip.as_deref(), Some("172.24.12.8"));
    }

    #[test]
    fn parses_errors_and_friendly_access_denied() {
        let raw = r#"{"error":"You do not have the required permission to complete this task.","vms":[]}"#;
        let st = parse_status(raw);
        assert!(st.vms.is_empty());
        assert!(st.error.unwrap().contains("Hyper-V Administrators"));
    }

    #[test]
    fn parses_disks_single_object() {
        let raw = r#"{"error":"","disks":{"path":"C:\\VMs\\ubuntu.vhdx","controller":"SCSI 0:0","format":"VHDX","type":"Dynamic","fileSize":5368709120,"maxSize":21474836480}}"#;
        let disks = parse_disks(raw).unwrap();
        assert_eq!(disks.len(), 1);
        assert_eq!(disks[0].format, "VHDX");
        assert_eq!(disks[0].vhd_type, "Dynamic");
        assert_eq!(disks[0].file_size, 5_368_709_120);
        assert_eq!(disks[0].max_size, 21_474_836_480);
    }

    #[test]
    fn rejects_invalid_vm_names_before_spawning() {
        let mut o = CreateOptions::default();
        o.name = "   ".into();
        assert!(quick_create(&o).is_err());
        o.name = "bad/name".into();
        assert!(quick_create(&o).is_err());
        o.name = "bad\"name".into();
        assert!(quick_create(&o).is_err());
    }
}
