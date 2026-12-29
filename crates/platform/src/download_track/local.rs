//! Tracks Firefox (`downloads.json`) and Chromium (`shared_proto_db`) partial files directly.
//! Adapted from damian5602/smooth v0.6.25 (https://github.com/damian5602/smooth).
use super::{chromium, Browsers, Download};
use serde_json::Value;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Component, Path, PathBuf};
use std::time::{Instant, SystemTime};
use windows::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;

const FIREFOX: &str = "Firefox";

type Notice = (Download, bool);
type FirefoxCache = HashMap<PathBuf, (Vec<Entry>, Vec<Notice>)>;

#[derive(Default)]
pub(super) struct Files {
    chromium: chromium::Index,
    firefox_stamps: HashMap<PathBuf, (u64, SystemTime)>,
    firefox_entries: FirefoxCache,
    parts: HashMap<String, Part>,
    pub(super) pending: bool,
}

#[derive(Clone)]
pub(super) struct Entry {
    pub source: &'static str,
    pub current: PathBuf,
    pub target: PathBuf,
    pub total: u64,
}

struct Part {
    source: &'static str,
    name: String,
    target: PathBuf,
    before: Option<(u64, SystemTime)>,
    done: u64,
    total: u64,
    at: Instant,
    speed: Option<u64>,
    eta: Option<i64>,
}

pub(super) fn local(path: &Path) -> bool {
    use windows::Win32::Storage::FileSystem::GetDriveTypeW;
    let Some(root) = path.to_str().and_then(|s| s.get(..3)) else { return false };
    path.is_absolute() && root.as_bytes()[1] == b':' && matches!(unsafe { GetDriveTypeW(&windows::core::HSTRING::from(root)) }, 2 | 3 | 6)
}

fn stamp(path: &Path) -> Option<(u64, SystemTime)> {
    let m = fs::symlink_metadata(path).ok()?;
    m.is_file().then_some((m.len(), m.modified().ok()?))
}

fn read(path: &Path, limit: u64) -> Option<String> {
    let mut text = String::new();
    File::open(path).ok()?.take(limit + 1).read_to_string(&mut text).ok()?;
    (text.len() <= limit as usize).then_some(text)
}

fn firefox_entries(app_data: &Path, stamps: &mut HashMap<PathBuf, (u64, SystemTime)>, cache: &mut FirefoxCache) -> (Vec<Entry>, Vec<Notice>) {
    let mut entries = vec![];
    let mut notices = vec![];
    let mut seen_files = Vec::new();
    for (source, rel) in [(FIREFOX, r"Mozilla\Firefox"), ("Zen", r"zen"), ("LibreWolf", r"LibreWolf"), ("Floorp", r"Floorp"), ("Waterfox", r"Waterfox")] {
        let root = app_data.join(rel);
        let ini = read(&root.join("profiles.ini"), 128 * 1024).unwrap_or_default();
        for path in ini.lines().filter_map(|line| line.trim().strip_prefix("Path=")).take(32) {
            let profile = root.join(path);
            if !local(&profile) || profile.components().any(|c| c == Component::ParentDir) {
                continue;
            }
            let file = profile.join("downloads.json");
            let Some(meta) = stamp(&file) else { continue };
            seen_files.push(file.clone());
            if stamps.get(&file) == Some(&meta) {
                if let Some((cached_entries, _)) = cache.get(&file) {
                    entries.extend(cached_entries.iter().cloned());
                }
                continue;
            }
            let Some(text) = read(&file, 4 * 1024 * 1024) else { continue };
            let Ok(data) = serde_json::from_str::<Value>(&text) else { continue };
            let Some(list) = data["list"].as_array() else { continue };
            let mut file_entries = vec![];
            let mut file_notices = vec![];
            for row in list.iter().take(256) {
                if row["source"]["isPrivate"] == true || row["isPrivate"] == true {
                    continue;
                }
                let target = &row["target"];
                let (Some(path), Some(id)) = (target["path"].as_str(), target["partFilePath"].as_str()) else { continue };
                let (path, part) = (Path::new(path), Path::new(id));
                if !local(path) || !local(part) || !id.ends_with(".part") {
                    continue;
                }
                if row["canceled"] == true || !row["errorObj"].is_null() {
                    if row["canceled"] != true {
                        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or(source).to_string();
                        file_notices.push((Download { source, name, percent: None, eta: None, bytes: None, speed: None, disk_speed: None, path: None }, true));
                    }
                    continue;
                }
                if row["succeeded"] == true {
                    continue;
                }
                file_entries.push(Entry { source, current: part.into(), target: path.into(), total: row["totalBytes"].as_u64().unwrap_or(0) });
            }
            stamps.insert(file.clone(), meta);
            entries.extend(file_entries.iter().cloned());
            notices.extend(file_notices.iter().cloned());
            cache.insert(file, (file_entries, file_notices));
        }
    }
    stamps.retain(|p, _| seen_files.contains(p));
    cache.retain(|p, _| seen_files.contains(p));
    (entries, notices)
}

impl Files {
    pub(super) fn poll(&mut self, options: Browsers, now: Instant) -> (Vec<Download>, Vec<(Download, bool)>) {
        let app_data = options.firefox.then(|| std::env::var_os("APPDATA")).flatten().map(PathBuf::from);
        if options.chromium {
            self.chromium.refresh(now);
        } else {
            self.chromium = chromium::Index::default();
        }
        self.parts.retain(|_, old| {
            let is_ff = matches!(old.source, "Firefox" | "Zen" | "LibreWolf" | "Floorp" | "Waterfox");
            if is_ff {
                app_data.is_some()
            } else {
                options.chromium
            }
        });
        self.pending = false;
        let mut previous = std::mem::take(&mut self.parts);
        let (firefox, mut notices) = match app_data.as_deref() {
            Some(dir) => firefox_entries(dir, &mut self.firefox_stamps, &mut self.firefox_entries),
            None => {
                self.firefox_stamps.clear();
                self.firefox_entries.clear();
                Default::default()
            }
        };
        let mut active = Vec::new();
        for entry in firefox.iter().chain(&self.chromium.files) {
            let Entry { source, current: part, target: path, total } = entry;
            let (source, total) = (*source, *total);
            let Some(id) = part.to_str() else { continue };
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
            if self.parts.contains_key(id) {
                continue;
            }
            // Open with zero access so Windows reports the true live file length even while the browser writes.
            let Some(done) = File::options().access_mode(0).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0).open(part).and_then(|f| f.metadata()).ok().filter(|m| m.is_file()).map(|m| m.len()) else {
                continue;
            };
            let mut sample = Part { source, name: name.to_string(), target: path.to_owned(), before: None, done, total, at: now, speed: None, eta: None };
            if let Some(old) = previous.remove(id).filter(|old| old.source == source && old.target == *path && old.done <= done) {
                sample.before = old.before;
                let elapsed = now.duration_since(old.at).as_secs_f64();
                if done > old.done && elapsed > 0.0 {
                    let speed = ((done - old.done) as f64 / elapsed) as u64;
                    sample.speed = Some(speed);
                    sample.eta = (total > 0 && speed > 0 && done < total).then(|| i64::try_from((total - done).div_ceil(speed)).ok()).flatten();
                } else {
                    sample.at = old.at;
                    if elapsed > 15.0 {
                        continue;
                    }
                    sample.speed = Some(0);
                    sample.eta = None;
                }
                let percent = (total > 0 && done <= total).then(|| (done as f64 / total as f64 * 100.0 + 1e-8).floor());
                active.push(Download {
                    source,
                    name: name.chars().filter(|c| !c.is_control()).take(120).collect(),
                    percent,
                    eta: sample.eta,
                    bytes: Some((done, total)),
                    speed: sample.speed,
                    disk_speed: sample.speed,
                    path: Some(path.to_string_lossy().into_owned()),
                });
            } else {
                // Confirm growth before showing a leftover partial file from a closed browser.
                sample.before = stamp(path);
                self.pending = true;
            }
            self.parts.insert(id.to_owned(), sample);
        }
        // Only notify completion when the partial vanished AND a matching final file appeared.
        for (id, old) in previous {
            let final_file = stamp(&old.target);
            let complete =
                final_file != old.before && final_file.is_some_and(|(len, _)| len > 0 && len >= old.done && (old.total == 0 || len == old.total)) && matches!(Path::new(&id).try_exists(), Ok(false));
            if complete {
                notices.push((
                    Download {
                        source: old.source,
                        name: old.name,
                        percent: Some(100.0),
                        eta: None,
                        bytes: Some((old.total.max(old.done), old.total)),
                        speed: None,
                        disk_speed: None,
                        path: Some(old.target.to_string_lossy().into_owned()),
                    },
                    false,
                ));
            }
        }
        (active, notices)
    }
}
