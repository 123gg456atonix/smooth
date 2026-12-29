//! Unified read-only download tracker for Steam, Chromium-based browsers, and Firefox-based browsers.
//! Chromium `shared_proto_db` and Firefox `downloads.json` tracking adapted from damian5602/smooth v0.6.25.
mod chromium;
mod local;

use std::time::Instant;

#[derive(Clone, Debug, PartialEq)]
pub struct Download {
    pub source: &'static str,
    pub name: String,
    pub percent: Option<f64>,
    pub eta: Option<i64>,
    pub bytes: Option<(u64, u64)>,
    pub speed: Option<u64>,
    pub disk_speed: Option<u64>,
    pub path: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Browsers {
    pub chromium: bool,
    pub firefox: bool,
}

pub struct Report {
    pub active: Vec<Download>,
    pub notices: Vec<(Download, bool)>,
    pub next_ms: u64,
}

/// Maps an executable path to its friendly browser or launcher name.
pub fn launcher(exe: &str) -> Option<&'static str> {
    Some(match exe.rsplit(['/', '\\']).next()?.to_ascii_lowercase().as_str() {
        "chrome.exe" => "Chrome",
        "msedge.exe" => "Edge",
        "brave.exe" => "Brave",
        "vivaldi.exe" => "Vivaldi",
        "opera.exe" => "Opera",
        "opera_gx.exe" => "Opera GX",
        "arc.exe" => "Arc",
        "helium.exe" => "Helium",
        "thorium.exe" => "Thorium",
        "comet.exe" => "Comet",
        "dia.exe" => "Dia",
        "firefox.exe" => "Firefox",
        "zen.exe" => "Zen",
        "librewolf.exe" => "LibreWolf",
        "floorp.exe" => "Floorp",
        "waterfox.exe" => "Waterfox",
        "steam.exe" | "steamwebhelper.exe" => "Steam",
        _ => return None,
    })
}

#[derive(Default)]
pub struct Monitor {
    steam: Option<crate::steam::Watch>,
    local: local::Files,
    steam_was: Option<Download>,
}

impl Monitor {
    pub fn poll(&mut self, enabled: bool, browsers: Browsers) -> Report {
        if !enabled {
            self.steam_was = None;
            return Report { active: vec![], notices: vec![], next_ms: 5000 };
        }
        let now = Instant::now();
        let mut active = Vec::new();
        let mut notices = Vec::new();
        if self.steam.is_none() {
            self.steam = crate::steam::Watch::new();
        }
        let steam_now = self.steam.as_mut().and_then(|s| s.look()).filter(|p| !p.paused).map(|p| {
            let pct = (p.total > 0).then(|| (p.done as f64 / p.total as f64 * 100.0).clamp(0.0, 100.0));
            Download {
                source: "Steam",
                name: p.name.clone(),
                percent: pct,
                eta: p.left(),
                bytes: Some((p.done, p.total)),
                speed: (p.speed > 0.0).then_some(p.speed as u64),
                disk_speed: (p.disk_speed > 0.0).then_some(p.disk_speed as u64),
                path: None,
            }
        });
        if let Some(prev) = self.steam_was.take() {
            if steam_now.is_none() && prev.bytes.is_some_and(|(done, total)| total > 0 && done >= total) {
                notices.push((Download { percent: Some(100.0), eta: None, speed: None, disk_speed: None, ..prev }, false));
            }
        }
        if let Some(s) = steam_now {
            self.steam_was = Some(s.clone());
            active.push(s);
        }
        let (mut browser_active, mut browser_notices) = self.local.poll(browsers, now);
        active.append(&mut browser_active);
        notices.append(&mut browser_notices);
        let next_ms = if !active.is_empty() || self.local.pending { 750 } else { 5000 };
        Report { active, notices, next_ms }
    }
}
