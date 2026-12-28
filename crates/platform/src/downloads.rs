//! Read-only watcher for active Chromium and Firefox downloads in the user's Downloads folder.
use crate::sqlite::Db;
use smooth_core::steam::{classify_partial, Progress, Source};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

/// Ignore partial files that have not changed in this long.
const STALE: Duration = Duration::from_secs(120);
/// Retry reading browser SQLite metadata at most this often while total size is unknown.
const META_RETRY: Duration = Duration::from_secs(10);

struct SeenFile {
    at: Instant,
    bytes: u64,
    speed: f64,
    total: u64,
    browser: String,
    meta_at: Option<Instant>,
}

#[derive(Default)]
pub struct Watch {
    dir: Option<PathBuf>,
    seen: HashMap<PathBuf, SeenFile>,
}

impl Watch {
    pub fn new() -> Self {
        Self { dir: downloads_dir(), seen: HashMap::new() }
    }

    pub fn look(&mut self) -> Option<Progress> {
        let dir = self.dir.clone().or_else(|| {
            self.dir = downloads_dir();
            self.dir.clone()
        })?;
        let now_sys = SystemTime::now();
        let now = Instant::now();
        let entries = std::fs::read_dir(&dir).ok()?;
        let mut best: Option<(SystemTime, PathBuf, String, String, u64)> = None;
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(file_name) = path.file_name().and_then(|s| s.to_str()) else { continue };
            let Some((display, browser)) = classify_partial(file_name) else { continue };
            let (display, browser) = (display.to_string(), browser.to_string());
            let Ok(meta) = entry.metadata() else { continue };
            let Ok(modified) = meta.modified() else { continue };
            if now_sys.duration_since(modified).is_ok_and(|age| age > STALE) {
                continue;
            }
            let size = meta.len();
            if best.as_ref().is_none_or(|b| modified > b.0) {
                best = Some((modified, path, display, browser, size));
            }
        }
        let Some((_, path, name, default_browser, done)) = best else {
            self.seen.clear();
            return None;
        };
        self.seen.retain(|p, _| p == &path);
        let state = self.seen.entry(path.clone()).or_insert_with(|| SeenFile { at: now, bytes: done, speed: 0.0, total: 0, browser: default_browser.clone(), meta_at: None });
        let dt = now.duration_since(state.at).as_secs_f64();
        if dt >= 0.5 {
            state.speed = done.saturating_sub(state.bytes) as f64 / dt;
            state.bytes = done;
            state.at = now;
        }
        if state.total == 0 && state.meta_at.is_none_or(|t| now.duration_since(t) >= META_RETRY) {
            state.meta_at = Some(now);
            let target_name = name.clone();
            if default_browser == "Firefox" {
                if let Some((total, label)) = lookup_firefox_total(&target_name) {
                    state.total = total;
                    state.browser = label;
                }
            } else if let Some((total, label)) = lookup_chromium_total(&target_name) {
                state.total = total;
                state.browser = label;
            }
        }
        // Stable synthetic ID per path so speed history resets cleanly on a new file.
        let app = path_id(&path);
        Some(Progress {
            app,
            name,
            label: state.browser.clone(),
            source: Source::Browser,
            path: path.to_string_lossy().into_owned(),
            done,
            total: state.total,
            paused: false,
            speed: state.speed,
            disk_speed: state.speed,
        })
    }
}

fn path_id(path: &Path) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for b in path.to_string_lossy().as_bytes() {
        hash ^= *b as u32;
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash | 0x8000_0000
}

/// Resolves the user's real Downloads folder from Windows Shell Folders.
fn downloads_dir() -> Option<PathBuf> {
    if let Some(raw) = crate::util::reg_text(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders", "{374DE290-123F-4565-9164-39C4925E467B}") {
        let expanded = expand_env(&raw);
        let p = PathBuf::from(expanded);
        if p.is_dir() {
            return Some(p);
        }
    }
    let home = std::env::var_os("USERPROFILE")?;
    let p = PathBuf::from(home).join("Downloads");
    p.is_dir().then_some(p)
}

fn expand_env(raw: &str) -> String {
    let mut out = String::from(raw);
    for key in ["USERPROFILE", "HOMEPATH", "LOCALAPPDATA"] {
        let token = format!("%{key}%");
        if out.to_ascii_uppercase().contains(&token) {
            if let Ok(val) = std::env::var(key) {
                let start = out.to_ascii_uppercase().find(&token).unwrap();
                out.replace_range(start..start + token.len(), &val);
            }
        }
    }
    out
}

/// Queries a temporary snapshot of Chromium `History` databases for an active download's total bytes.
fn lookup_chromium_total(target_name: &str) -> Option<(u64, String)> {
    let local = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    let roaming = std::env::var_os("APPDATA").map(PathBuf::from);
    let mut candidates: Vec<(&str, PathBuf)> = vec![
        ("Chrome", local.join(r"Google\Chrome\User Data\Default\History")),
        ("Edge", local.join(r"Microsoft\Edge\User Data\Default\History")),
        ("Brave", local.join(r"BraveSoftware\Brave-Browser\User Data\Default\History")),
        ("Vivaldi", local.join(r"Vivaldi\User Data\Default\History")),
        ("Chromium", local.join(r"Chromium\User Data\Default\History")),
    ];
    if let Some(roaming) = roaming {
        candidates.push(("Opera", roaming.join(r"Opera Software\Opera Stable\History")));
    }
    let needle = target_name.to_ascii_lowercase();
    let tmp = std::env::temp_dir().join(format!("smooth-dl-ch-{}.db", std::process::id()));
    for (browser, hist) in candidates {
        if !hist.is_file() || std::fs::copy(&hist, &tmp).is_err() {
            continue;
        }
        let found = Db::open(&tmp).and_then(|db| db.rows(c"SELECT target_path, current_path, total_bytes FROM downloads WHERE state = 0 ORDER BY start_time DESC LIMIT 10", 0)).and_then(|rows| {
            rows.into_iter().find_map(|r| {
                let target = r.first()?.to_ascii_lowercase();
                let current = r.get(1)?.to_ascii_lowercase();
                let total = r.get(2)?.parse::<u64>().ok()?;
                (total > 0 && (target.ends_with(&needle) || current.contains(&needle))).then_some((total, browser.to_string()))
            })
        });
        let _ = std::fs::remove_file(&tmp);
        if found.is_some() {
            return found;
        }
    }
    None
}

/// Queries a temporary snapshot of Firefox `places.sqlite` for an active download's total bytes.
fn lookup_firefox_total(target_name: &str) -> Option<(u64, String)> {
    let roaming = PathBuf::from(std::env::var_os("APPDATA")?);
    let profiles = roaming.join(r"Mozilla\Firefox\Profiles");
    let entries = std::fs::read_dir(profiles).ok()?;
    let needle = target_name.to_ascii_lowercase();
    let tmp = std::env::temp_dir().join(format!("smooth-dl-ff-{}.db", std::process::id()));
    for entry in entries.flatten() {
        let db_path = entry.path().join("places.sqlite");
        if !db_path.is_file() || std::fs::copy(&db_path, &tmp).is_err() {
            continue;
        }
        let found = Db::open(&tmp)
            .and_then(|db| {
                db.rows(
                    c"SELECT a.content, b.content FROM moz_annos a \
                      JOIN moz_anno_attributes na ON na.id = a.anno_attribute_id AND na.name = 'downloads/metaData' \
                      JOIN moz_annos b ON b.place_id = a.place_id \
                      JOIN moz_anno_attributes nb ON nb.id = b.anno_attribute_id AND nb.name = 'downloads/destinationFileURI' \
                      ORDER BY a.dateAdded DESC LIMIT 10",
                    0,
                )
            })
            .and_then(|rows| {
                rows.into_iter().find_map(|r| {
                    let meta = r.first()?;
                    let uri = r.get(1)?.to_ascii_lowercase();
                    if !uri.ends_with(&needle) && !uri.contains(&needle.replace(' ', "%20")) {
                        return None;
                    }
                    let total = parse_json_u64(meta, "\"fileSize\":")?;
                    (total > 0).then_some((total, "Firefox".to_string()))
                })
            });
        let _ = std::fs::remove_file(&tmp);
        if found.is_some() {
            return found;
        }
    }
    None
}

fn parse_json_u64(json: &str, key: &str) -> Option<u64> {
    let rest = json.split_once(key)?.1.trim_start();
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}
