//! Work done away from the interface: files, network, pictures. Each job sends its result back.
use crate::ask::{self, Audience, Outcome, Who};
use smooth_core::agents::{Agent, Maker};
use smooth_core::color::Color;
use smooth_core::config::{Ai, Config, Tool};
use smooth_core::date::{self, Date};
use smooth_core::feeds::{self, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::{self, Event};
use smooth_core::live::{self, Area, Pace, Rush};
use smooth_core::lyrics::{self, Song};
use smooth_core::removal::Remove;
use smooth_core::stash::{is_shot, read_text, Picture, StashKind};
use smooth_core::usage::{self, Plan};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use smooth_platform::util::{data_dir, hwnd, thread, to_local};
use smooth_platform::Post;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Which of several answers to the same question counts. A slow one may arrive after a newer one, or after what it is
/// about was removed from the settings. Each answer carries the number of its question.
pub struct Turn(AtomicU64);
impl Turn {
    /// Another question: answers to the ones before no longer count.
    pub fn next(&self) -> u64 {
        self.0.fetch_add(1, SeqCst) + 1
    }
    pub fn counts(&self, turn: u64) -> bool {
        self.0.load(SeqCst) == turn
    }
}
pub static WEATHER: Turn = Turn(AtomicU64::new(0));
pub static TOWNS: Turn = Turn(AtomicU64::new(0));
pub static CALENDARS: Turn = Turn(AtomicU64::new(0));
pub static GITHUB: Turn = Turn(AtomicU64::new(0));
pub static QUOTES: Turn = Turn(AtomicU64::new(0));
pub static DOCUMENTS: Turn = Turn(AtomicU64::new(0));

/// Everything that arrives from other threads. A number in front is the turn it belongs to.
pub enum Msg {
    /// What is pinned in the Start menu of Windows, if it tells.
    StartPins(Option<Vec<smooth_core::tasks::Shortcut>>),
    Key(os::keys::Key),
    Track(Option<os::media::Track>),
    Players(Vec<os::media::Player>),
    /// Recordings of the song with that key; `None` if nobody answered.
    Songs(String, Option<Vec<Song>>),
    Levels([f32; os::audio::BANDS]),
    Sound(os::audio::Sound),
    /// A key has changed the brightness, or could do no more.
    Brightness(u8),
    Net(os::net::Net),
    /// A Bluetooth device has connected or left.
    Device,
    Screens(Vec<os::power::Screen>),
    Schemes((Option<os::power::Mode>, Vec<os::power::Plan>)),
    InUse(os::privacy::InUse),
    /// Windows is in Xbox mode, or no longer.
    Xbox(bool),
    Keyboard(os::keyboard::Now),
    Desks(os::desks::Desks),
    Notes(os::notify::Event),
    Tray(os::tray::Event),
    Numbers(os::badges::Numbers),
    Windows(os::wins::Change),
    Stats(os::stats::Stats, Option<Vec<os::stats::Process>>, Option<Vec<os::stats::NetApp>>),
    MemoryCleaned(os::stats::CleanedMemory),
    SysUtil(SysUtilResult),
    PeripheralBatteries(Vec<smooth_core::battery::Peripheral>),
    MailInbox(String, Result<Vec<smooth_core::mail::MailItem>, String>),
    MailConnected(smooth_core::mail::Account, Result<Vec<smooth_core::mail::MailItem>, String>),
    MailBody(String, Result<smooth_core::mail::MailDetail, String>),
    MailOpDone(String, Result<(), String>),
    MailSent(Option<String>, Result<(), String>),
    HyperV(os::hyperv::HyperVStatus),
    HyperVDisks(String, Result<Vec<os::hyperv::VmDisk>, String>),
    HyperVDone(Result<String, String>),
    HyperVIso(String),
    /// Follows active Steam, Chromium-based, and Firefox-based downloads without opening History.
    Downloads(os::download_track::Report),
    Copied(Copied),
    /// Pictures dropped on the bar that were no files, and the text that came with them.
    Brought(Vec<Copied>, Option<String>),
    Downloaded(os::downloads::Download),
    /// Can Windows read words in pictures?
    Reads(bool),
    /// The words in a picture, or what went wrong.
    Words(Result<String, String>),
    /// The pointer moves with something dragged out of the stash.
    Dragged,
    /// It has been let go; `true` when somebody took it.
    Taken(bool),
    /// Nobody was there to hear of the click on a notification of that app.
    Unheard(String),
    /// An app with that name could not open what was dropped on it.
    NotOpened(String),
    /// To be pinned to the bar behind that app, or first of all.
    Dropped(Vec<smooth_core::tasks::Shortcut>, Option<String>),
    /// To be pinned to the Start menu.
    DroppedStart(Vec<smooth_core::tasks::Shortcut>),
    /// A file that could not be written.
    NotSaved(PathBuf),
    Icon(String, Option<Pixels>),
    /// The id and the name of an app that is gone, or what went wrong.
    Uninstalled(String, String, Result<(), String>),
    Apps(Vec<os::apps::App>),
    /// Installed apps changed on this computer.
    AppsChanged,
    /// Something was written in our own folder, by us or by somebody else.
    DataChanged,
    /// What is pinned to the Windows taskbar.
    Pins(Vec<smooth_core::tasks::Shortcut>),
    Name(String, String),
    Recent(Vec<(String, String)>),
    /// The last files of the app whose menu was opened.
    Documents(u64, Vec<String>),
    Files(String, Vec<os::files::Hit>),
    Weather(u64, Option<Weather>),
    Towns(u64, Vec<Town>),
    /// Latitude and longitude of this computer, if Windows tells.
    Here(u64, Option<(f64, f64)>),
    Events(u64, Vec<Event>),
    Github(u64, Vec<(Date, u8, u32)>),
    /// Whether `quotes.json` is installed on disk; carries no quote text in RAM.
    Quotes(u64, bool),
    Limits(Vec<Plan>, Found),
    /// One of the programs has answered, or a file with limits was written.
    MoreLimits,
    Release(crate::update::Answer),
    /// How much of the new version is here, 0–1.
    Fetched(f32),
    /// It is in place, or what went wrong.
    Updated(Result<(), String>),
    /// The agents of a program, if they could be read, and the files that tell about them where they are not always the same.
    Agents(Maker, Option<Vec<Agent>>, Vec<PathBuf>),
    /// The desktop picture of every screen, the accent colour of the main one, blurred pictures, and raw pictures for Liquid Glass.
    Wallpaper(Vec<(isize, Pixels)>, Option<Color>, Vec<(isize, Pixels)>, Vec<(isize, Pixels)>),
    /// Updated live capture frame (full screen or diff-patch) for Liquid Glass.
    GlassFrame(Vec<GlassPiece>),
    /// The wallpaper may have changed.
    DesktopChanged,
    /// Wallpaper list: `(entries, installed, running, active, recent)`.
    Wallpapers(Vec<(String, String)>, bool, bool, Option<String>, Vec<String>, Vec<String>),
    ChosenIcon(String, String),
    /// The drives that can be pulled out.
    Drives(Vec<os::drives::Drive>),
    /// Whether that one may be pulled out now.
    Ejected(os::drives::Drive, bool),
    /// What is in the recycle bin now.
    Recycled(String),
    ChosenTool(Tool, String),
    /// The settings are in the file the user chose, or what went wrong.
    Kept(Result<(), String>),
    /// Settings from such a file; `None` if there are none in it.
    Loaded(Option<Box<Config>>),
    /// Colour under the pointer while picking; `true` when it was clicked.
    Picked(Option<(Color, i32, i32, bool)>),
}

/// A way back to the interface's thread, which it wakes up.
#[derive(Clone)]
pub struct Link {
    tx: Sender<Msg>,
    host: isize,
    woken: Arc<AtomicBool>,
}
impl Link {
    pub fn new(host: isize) -> (Link, Receiver<Msg>) {
        let (tx, rx) = channel();
        (Link { tx, host, woken: Default::default() }, rx)
    }
    pub fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        // One wake-up is enough for any number of messages.
        if !self.woken.swap(true, SeqCst) {
            unsafe {
                let _ = PostMessageW(Some(hwnd(self.host)), crate::win::WAKE, WPARAM(0), LPARAM(0));
            }
        }
    }
    /// Call before reading the messages.
    pub fn awake(&self) {
        self.woken.store(false, SeqCst);
    }
    pub fn post<T: 'static>(&self, wrap: fn(T) -> Msg) -> Post<T> {
        let me = Mutex::new(self.clone());
        Arc::new(move |v| me.lock().unwrap().send(wrap(v)))
    }
}

/// Loads pictures. Windows takes some 35 ms for one icon of a store app, hence several threads.
pub struct Loader(Sender<(String, Option<isize>)>);
impl Loader {
    pub fn new(link: &Link) -> Loader {
        let (tx, rx) = channel::<(String, Option<isize>)>();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..4 {
            let (rx, link) = (rx.clone(), link.clone());
            thread("pictures", move || loop {
                let Ok((key, window)) = rx.lock().unwrap().recv() else { return };
                let p = crate::icons::load(&key, window);
                link.send(Msg::Icon(key, p));
            });
        }
        Loader(tx)
    }
    pub fn load(&self, key: String, window: Option<isize>) {
        let _ = self.0.send((key, window));
    }
}

pub struct Copied {
    pub kind: StashKind,
    pub picture: Option<Picture>,
    /// A small version of a screenshot, to show at once.
    pub small: Option<Pixels>,
}

/// Reads what was copied, when told that something was. Programs may take their time to hand it over,
/// and a big picture takes a while to save.
pub fn clips(link: &Link) -> Sender<()> {
    let (tx, rx) = channel::<()>();
    let link = link.clone();
    thread("clipboard", move || {
        let (reader, mut sequence) = (os::clipboard::reader(), 0);
        while rx.recv().is_ok() {
            // Some programs clear it first and open it again to fill it, and would find us in the way.
            std::thread::sleep(Duration::from_millis(20));
            // Of several in a row only the last is still there.
            while rx.try_recv().is_ok() {}
            // What we copied ourselves is already where it belongs.
            if os::clipboard::owner() == link.host {
                continue;
            }
            // Asked first: the program may be gone once its picture has been read.
            let from = os::clipboard::owner_program().unwrap_or_default();
            let shot = || is_shot(&from, os::keys::since_snip());
            let plain = |kind| Some(Copied { kind, picture: None, small: None });
            let c = os::clipboard::read_changed(reader, &mut sequence).and_then(|c| match c {
                os::clipboard::Clip::Text(t) => plain(StashKind::Text(t)),
                os::clipboard::Clip::Files(f) => plain(StashKind::Files(f)),
                os::clipboard::Clip::Image(p) => keep_picture(&p, None, shot()),
                os::clipboard::Clip::Png(b) => keep_picture(&os::image::decode(&b, 0).ok()?, Some(&b), shot()),
            });
            if let Some(c) = c {
                link.send(Msg::Copied(c));
            }
        }
    });
    tx
}
/// Keep pictures that came as the bytes of a file. Whatever cannot be read is left out.
pub fn bring(link: &Link, pictures: Vec<Vec<u8>>, text: Option<String>) {
    let link = link.clone();
    thread("bring", move || {
        let one = |b: &Vec<u8>| {
            let png = b.starts_with(b"\x89PNG").then_some(&b[..]);
            // Never a screenshot, whatever was pressed a moment ago.
            keep_picture(&os::image::decode(b, 0).ok()?, png, false)
        };
        link.send(Msg::Brought(pictures.iter().filter_map(one).collect(), text));
    });
}
/// The longer side of a picture that is looked at closely.
pub const BIG: u32 = 720;
/// Save a picture that was copied. It gets a name that says something wherever it is dragged to, in a
/// folder of its own.
fn keep_picture(p: &Pixels, png: Option<&[u8]>, shot: bool) -> Option<Copied> {
    let dir = data_dir().join("stash");
    // The same picture gets the same name, so copying it twice keeps it once.
    let sum = p.bgra.as_chunks::<8>().0.iter().fold(p.w as u64 * 31 + p.h as u64, |h, c| (h.rotate_left(5) ^ u64::from_le_bytes(*c)).wrapping_mul(0x517c_c1b7_2722_0a95));
    let own = dir.join(format!("{sum:016x}"));
    // Versions before 0.4 had no folders.
    let old = own.with_extension("png");
    let there = || std::fs::read_dir(&own).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "png"));
    let path = Some(old).filter(|o| o.exists()).or_else(there).unwrap_or_else(|| {
        let what = if shot { tr("Screenshot") } else { tr("Picture") };
        own.join(format!("{what} {}.png", date::stamp(os::util::local_now())))
    });
    let bytes = match os::vault::read(&path) {
        Ok(b) => b.len(),
        // Not there yet, or sealed with a key that is gone.
        Err(_) => {
            let b = png.map_or_else(|| os::image::png(p), |b| Ok(b.to_vec())).ok()?;
            let n = b.len();
            smooth_core::store::write_atomic(&path, &os::vault::seal(b)).ok()?;
            n
        }
    };
    let k = (BIG as f32 / p.w.max(p.h) as f32).min(1.0);
    Some(Copied {
        picture: Some(Picture { w: p.w, h: p.h, bytes: bytes as u64, shot }),
        small: shot.then(|| p.shrink((p.w as f32 * k) as u32, (p.h as f32 * k) as u32)),
        kind: StashKind::Image(path.to_string_lossy().into_owned()),
    })
}

pub fn reads(link: &Link) {
    let link = link.clone();
    thread("reads", move || link.send(Msg::Reads(os::ocr::ready())));
}
pub fn words(link: &Link, path: String) {
    let link = link.clone();
    thread("words", move || link.send(Msg::Words(os::ocr::read(&path).map(|l| read_text(&l)).map_err(|e| e.message()))));
}

type DownloadAsk = Option<(bool, os::download_track::Browsers)>;
static DOWNLOAD_WORKER: Mutex<Option<Sender<DownloadAsk>>> = Mutex::new(None);

/// Follows active Steam, Chromium-based, and Firefox-based downloads without opening History.
/// Uses a single parked worker thread instead of spawning an OS thread on every poll.
pub fn download_track(link: &Link, enabled: bool, browsers: os::download_track::Browsers) {
    let mut guard = DOWNLOAD_WORKER.lock().unwrap_or_else(|e| e.into_inner());
    let tx = guard.get_or_insert_with(|| {
        let (tx, rx) = channel::<DownloadAsk>();
        let link = link.clone();
        thread("download-track", move || {
            let mut mon = os::download_track::Monitor::default();
            while let Ok(mut ask) = rx.recv() {
                while let Ok(next) = rx.try_recv() {
                    ask = next;
                }
                let Some((enabled, browsers)) = ask else { break };
                link.send(Msg::Downloads(mon.poll(enabled, browsers)));
            }
        });
        tx
    });
    let _ = tx.send(Some((enabled, browsers)));
}

/// Signals the parked download-tracker worker to exit cleanly during shutdown.
pub fn stop_download_track() {
    if let Some(tx) = DOWNLOAD_WORKER.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = tx.send(None);
    }
}

/// Runs both Free up RAM and Clear Standby RAM on a worker thread.
pub fn clean_memory(link: &Link) {
    let link = link.clone();
    thread("mem-clean", move || {
        link.send(Msg::MemoryCleaned(os::stats::clean_memory()));
    });
}

/// Outcome of one of the taskbar System Utilities actions.
pub enum SysUtilResult {
    Temp(os::sys_utils::TempCleaned),
    Graphics(bool),
    Ip(os::sys_utils::IpInfo),
    IconCache(os::sys_utils::IconCacheCleaned),
    Dns(Result<(), String>),
}

pub fn clean_temp(link: &Link) {
    let link = link.clone();
    thread("clean-temp", move || {
        link.send(Msg::SysUtil(SysUtilResult::Temp(os::sys_utils::clean_temp())));
    });
}

pub fn restart_graphics(link: &Link) {
    let link = link.clone();
    thread("gpu-reset", move || {
        link.send(Msg::SysUtil(SysUtilResult::Graphics(os::sys_utils::restart_graphics_driver())));
    });
}

pub fn get_ip_address(link: &Link) {
    let link = link.clone();
    thread("get-ip", move || {
        link.send(Msg::SysUtil(SysUtilResult::Ip(os::sys_utils::local_ip_addresses())));
    });
}

static REBUILDING_CACHE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn rebuild_icon_cache(link: &Link) {
    if REBUILDING_CACHE.swap(true, SeqCst) {
        return;
    }
    let link = link.clone();
    thread("icon-cache", move || {
        let res = os::sys_utils::rebuild_icon_cache();
        REBUILDING_CACHE.store(false, SeqCst);
        link.send(Msg::SysUtil(SysUtilResult::IconCache(res)));
    });
}

pub fn flush_dns(link: &Link) {
    let link = link.clone();
    thread("flush-dns", move || {
        link.send(Msg::SysUtil(SysUtilResult::Dns(os::sys_utils::flush_dns())));
    });
}

/// Measures the computer when asked. `None`: nobody looks any more.
pub fn stats(link: &Link) -> Sender<Option<os::stats::Ask>> {
    let (tx, rx) = channel::<Option<os::stats::Ask>>();
    let link = link.clone();
    thread("stats", move || {
        let mut s = os::stats::Sampler::default();
        while let Ok(mut ask) = rx.recv() {
            while let Ok(next) = rx.try_recv() {
                ask = next;
            }
            let Some(ask) = ask else {
                s.rest();
                continue;
            };
            let now = s.sample(&ask);
            let list = match &ask.top {
                Some((by, windows)) => Some(s.top(6, *by, windows)),
                None => {
                    s.clear_top();
                    None
                }
            };
            let net = if ask.net_apps {
                Some(s.net_apps(6))
            } else {
                s.clear_net();
                None
            };
            link.send(Msg::Stats(now, list, net));
        }
    });
    tx
}

static APPS: AtomicU64 = AtomicU64::new(0);
/// `folders`: also those of the Start menu.
pub fn apps(link: &Link, folders: bool) {
    let link = link.clone();
    let turn = APPS.fetch_add(1, SeqCst) + 1;
    thread("apps", move || {
        // Quick to read, so the bar does not wait for the list of apps to have its pins.
        link.send(Msg::Pins(os::apps::taskbar_pins()));
        let mut v = os::apps::installed();
        if folders {
            os::apps::sort_into_folders(&mut v);
        }
        let games = os::apps::steam();
        fn key(a: &os::apps::App) -> (&str, &str) {
            (&a.id, &a.name)
        }
        let shortcuts = smooth_core::tasks::steam_shortcuts(v.iter().map(key), games.iter().map(key));
        for (g, shortcut) in games.into_iter().zip(shortcuts) {
            // Keep the Start shortcut and let the manifest supply the game folder.
            if let Some(i) = shortcut {
                let a = &mut v[i];
                if a.id == g.id && a.place.is_empty() {
                    a.place = g.place;
                }
            } else {
                v.push(g);
            }
        }
        v.sort_by_cached_key(|a| smooth_core::search::plain(&a.name));
        // A newer scan has started in the meantime.
        if APPS.load(SeqCst) == turn {
            link.send(Msg::Apps(v));
        }
    });
}
pub fn drives(link: &Link) {
    let link = link.clone();
    thread("drives", move || link.send(Msg::Drives(os::drives::list())));
}
pub fn eject(link: &Link, d: os::drives::Drive) {
    let link = link.clone();
    thread("eject", move || {
        let done = os::drives::eject(&d);
        link.send(Msg::Ejected(d, done));
    });
}
/// Remove an app, and tell when it is gone. An uninstaller asks questions and starts others to do the
/// work, so what counts is the list of Windows. After ten minutes nobody waits any more.
pub fn uninstall(link: &Link, a: os::apps::App) {
    let link = link.clone();
    thread("uninstall", move || {
        let there = || match &a.remove {
            Remove::Entry(e) => os::apps::listed(e),
            Remove::Steam(_) => os::apps::steam().iter().any(|g| g.id == a.id),
            _ => false,
        };
        let done = match os::apps::uninstall(&a.remove) {
            Ok(false) => return,
            Ok(true) => {
                let mut turns = 0;
                while there() {
                    turns += 1;
                    if turns > 300 {
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
                Ok(())
            }
            Err(e) => Err(e),
        };
        link.send(Msg::Uninstalled(a.id, a.name, done));
    });
}
pub fn describe(link: &Link, exe: String) {
    let link = link.clone();
    thread("name", move || {
        let name = os::wins::describe(&exe);
        link.send(Msg::Name(exe, name));
    });
}
/// Ask Windows what is pinned in its Start menu.
pub fn start_pins(link: &Link) {
    let link = link.clone();
    thread("start-pins", move || link.send(Msg::StartPins(os::apps::start_pins())));
}
pub fn recent(link: &Link) {
    let link = link.clone();
    thread("recent", move || link.send(Msg::Recent(os::apps::recent(6))));
}
pub fn documents(link: &Link, id: String) {
    let (link, turn) = (link.clone(), DOCUMENTS.next());
    thread("documents", move || link.send(Msg::Documents(turn, os::jumps::recent(&id))));
}
/// Without this one, and with the next in its place.
pub fn forget_recent(link: &Link, path: String) {
    let link = link.clone();
    thread("recent", move || {
        os::apps::forget_recent(&path);
        link.send(Msg::Recent(os::apps::recent(6)))
    });
}
pub fn wallpapers(link: &Link, include_engine: bool) {
    let link = link.clone();
    thread("wallpapers", move || {
        if !include_engine {
            let list = os::wallpaper::choices(60).into_iter().map(|p| {
                let label = os::util::file_stem(&p);
                (p, label)
            });
            link.send(Msg::Wallpapers(list.collect(), false, false, None, vec![], vec![]));
            return;
        }
        let (installed, running) = os::wallpaper_engine::status();
        let exe = (installed || running).then(|| os::wallpaper_engine::running().or_else(os::wallpaper_engine::find_install).map(|i| i.exe.to_string_lossy().into_owned())).flatten();
        let active = os::wallpaper::active_all();
        let recent = os::wallpaper_engine::recent_projects();
        let list = if running { os::wallpaper_engine::choices(120) } else { os::wallpaper::choices_named(120, 60) };
        link.send(Msg::Wallpapers(list, installed, running, exe, active, recent));
    });
}

static QUERY: AtomicU64 = AtomicU64::new(0);
/// `everything`: ask the program of that name first, if it runs.
pub fn files(link: &Link, query: String, everything: bool) {
    let link = link.clone();
    let turn = QUERY.fetch_add(1, SeqCst) + 1;
    thread("files", move || {
        const MAX: usize = 8;
        // Something else may be typed in the meantime.
        let current = || QUERY.load(SeqCst) == turn;
        if let Some(hits) = everything.then(|| os::files::everything(&query, MAX)).flatten() {
            if current() {
                link.send(Msg::Files(query, hits));
            }
            return;
        }
        let mut hits = os::files::search(&query, MAX).unwrap_or_default();
        if current() {
            link.send(Msg::Files(query.clone(), hits.clone()));
        }
        if hits.len() < MAX && current() {
            let more = os::files::elsewhere(&query, MAX - hits.len());
            if !more.is_empty() && current() {
                hits.extend(more);
                link.send(Msg::Files(query, hits));
            }
        }
    });
}

pub fn weather(link: &Link, t: &Town, air: bool) {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.3}&longitude={:.3}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day&hourly=temperature_2m,weather_code,precipitation_probability,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,uv_index_max,sunrise,sunset&timezone=auto&forecast_days=7",
        t.lat, t.lon
    );
    let air = air.then(|| format!("https://air-quality-api.open-meteo.com/v1/air-quality?latitude={:.3}&longitude={:.3}&current=european_aqi,us_aqi", t.lat, t.lon));
    let (link, turn) = (link.clone(), WEATHER.next());
    thread("weather", move || {
        let mut w = os::web::get(&url).ok().and_then(|j| feeds::weather(&j));
        if let (Some(w), Some(air)) = (&mut w, air) {
            w.air = os::web::get(&air).ok().and_then(|j| feeds::air(&j));
        }
        link.send(Msg::Weather(turn, w))
    });
}
/// The words of what plays, from where every word is timed if they are there.
pub fn songs(link: &Link, key: String, (title, artist, duration): (String, String, f64), url: String) {
    let link = link.clone();
    thread("lyrics", move || {
        let by_word = || {
            let hits = os::web::get(&lyrics::word_address(&title, &artist, duration)?).ok()?;
            lyrics::word_song(&os::web::get(&lyrics::word_match(&hits, &title, &artist, duration)?).ok()?)
        };
        if let Some(song) = by_word() {
            return link.send(Msg::Songs(key, Some(vec![song])));
        }
        let found = match os::web::get(&url) {
            Ok(j) => Some(lyrics::songs(&j)),
            Err(e) if os::web::missing(&e) => Some(vec![]),
            Err(_) => None,
        };
        link.send(Msg::Songs(key, found))
    });
}
pub fn towns(link: &Link, name: &str) {
    // It knows `zh`, but not `zh-tw`.
    let lang = smooth_core::i18n::language_code().split('-').next().unwrap_or("en");
    let (link, turn, names) = (link.clone(), TOWNS.next(), feeds::town_names(name));
    thread("towns", move || {
        let ask = |name: &String| {
            let url = format!("https://geocoding-api.open-meteo.com/v1/search?count=50&language={lang}&name={}", smooth_core::search::encode(name));
            Some(feeds::towns(&os::web::get(&url).ok()?, name)).filter(|t| !t.is_empty())
        };
        link.send(Msg::Towns(turn, names.iter().find_map(ask).unwrap_or_default()));
    });
}
pub fn here(link: &Link) {
    let (link, turn) = (link.clone(), TOWNS.next());
    thread("here", move || link.send(Msg::Here(turn, os::place::here().ok())));
}
/// Calendars from last year to next year; a calendar that cannot be fetched keeps its last copy.
pub fn calendars(link: &Link, urls: Vec<String>) {
    // Many years of appointments can be longer than other documents.
    const LARGEST: usize = 32 << 20;
    let (link, turn) = (link.clone(), CALENDARS.next());
    thread("calendars", move || {
        let today = Date::of(os::util::local_now());
        let dir = data_dir().join("calendars");
        let _ = std::fs::create_dir_all(&dir);
        let mut all = vec![];
        for u in &urls {
            let local = std::path::Path::new(u).is_file();
            let copy = dir.join(format!("{:016x}.ics", hash(u)));
            let text = if local {
                ics::read_file(std::path::Path::new(u), LARGEST).unwrap_or_default()
            } else {
                match os::web::get_up_to(u, LARGEST) {
                    Ok(t) if ics::whole(&t) => {
                        let _ = smooth_core::store::write_atomic(&copy, t.as_bytes());
                        t
                    }
                    _ => std::fs::read_to_string(&copy).unwrap_or_default(),
                }
            };
            all.extend(ics::events(&text, today.add(-60), today.add(370), &to_local));
        }
        all.sort_by_key(|e| e.start);
        link.send(Msg::Events(turn, all));
    });
}
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}
pub fn github(link: &Link, user: &str) {
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return;
    }
    let url = format!("https://github.com/users/{user}/contributions");
    let (link, turn) = (link.clone(), GITHUB.next());
    thread("github", move || {
        if let Ok(t) = os::web::get(&url) {
            link.send(Msg::Github(turn, feeds::contributions(&t)));
        }
    });
}

fn quotes_file() -> PathBuf {
    data_dir().join("quotes.json")
}
fn read_quotes_file() -> Option<String> {
    use std::io::Read;
    let f = std::fs::File::open(quotes_file()).ok()?;
    let mut text = String::new();
    f.take(feeds::QUOTES_MAX_BYTES as u64 + 1).read_to_string(&mut text).ok()?;
    (text.len() <= feeds::QUOTES_MAX_BYTES).then_some(text)
}
/// Reads only the active quote for `now` from the local `quotes.json` file.
/// Nothing is kept in RAM between calls.
pub fn daily_quote(now: i64) -> Option<String> {
    let text = read_quotes_file()?;
    feeds::pick_quote_for(&text, now)
}
/// Installs `quotes.json` once from GitHub when "Daily quotes" is enabled and no valid
/// local copy exists yet. After installation, no network requests are made.
pub fn quotes(link: &Link) {
    let (link, turn) = (link.clone(), QUOTES.next());
    thread("quotes", move || {
        if read_quotes_file().is_some_and(|t| !feeds::parse_quotes_catalog(&t).is_empty()) {
            link.send(Msg::Quotes(turn, true));
            return;
        }
        let catalog = os::web::get_up_to(feeds::QUOTES_URL, feeds::QUOTES_MAX_BYTES).ok().map(|body| feeds::parse_quotes_catalog(&body)).unwrap_or_default();
        if catalog.is_empty() {
            link.send(Msg::Quotes(turn, false));
            return;
        }
        let ok = serde_json::to_vec(&catalog).ok().is_some_and(|b| b.len() <= feeds::QUOTES_MAX_BYTES && smooth_core::store::write_atomic(&quotes_file(), &b).is_ok());
        link.send(Msg::Quotes(turn, ok));
    });
}

/// Where the status line command leaves what Claude Code told it about an account; the usual one has no name.
pub fn claude_file(account: &str) -> PathBuf {
    data_dir().join(if account.is_empty() { "claude.json".into() } else { format!("claude-{account}.json") })
}
fn age(p: &Path) -> Option<i64> {
    Some(p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64)
}
/// What the search for limits came upon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// A change to local sign-in state can mean a different account.
    pub codex_since: Option<i64>,
    /// Accounts T3 Code knows; `None` when it is not on this PC.
    pub t3: Option<usize>,
    /// The same for Orca.
    pub orca: Option<usize>,
    /// The Claude app writes its limits down here.
    pub claude: bool,
    /// Antigravity CLI (`agy`) is installed.
    pub antigravity: bool,
    /// Accounts in each source of one's own.
    pub own: Vec<usize>,
    /// GitHub Copilot has been used on this PC, and OpenCode.
    pub copilot: bool,
    pub opencode: bool,
    /// What came of asking Claude Code and Codex.
    pub asked: [Outcome; 2],
}

pub fn agents(link: &Link, by: Maker) {
    let link = link.clone();
    thread("agents", move || {
        let (all, files) = match by {
            Maker::T3 => (os::agents::root().and_then(|r| os::agents::read(&r)).map(|r| smooth_core::agents::agents(&r, by)), vec![]),
            Maker::OpenCode => (os::opencode::database().and_then(|f| os::opencode::read(&f)).map(|r| smooth_core::agents::agents(&r, by)), vec![]),
            Maker::Copilot => os::copilot::root().map(|r| os::copilot::read(&r)).map_or((None, vec![]), |(all, files)| (Some(all), files)),
        };
        link.send(Msg::Agents(by, all, files));
    });
}
/// Tells the limits, and asks the programs themselves if what they left is old and somebody would see the answer.
pub fn limits(link: &Link, cfg: &Ai, by: Audience) {
    let (link, cfg) = (link.clone(), cfg.clone());
    thread("limits", move || {
        let Some((all, found)) = read_limits(&cfg) else { return };
        let seen = |id: &str| all.iter().find(|p| p.id == id).map(|p| p.seen);
        let asks = [(Who::Claude, cfg.claude && cfg.ask_claude, seen("claude")), (Who::Codex, cfg.codex && cfg.ask_codex, seen("codex"))];
        // Nobody waits for the answers.
        link.send(Msg::Limits(all, found));
        let mut new = false;
        for (who, wanted, seen) in asks {
            if wanted {
                new |= ask::ask(who, seen, by);
            } else {
                ask::forget(who);
            }
        }
        if new {
            link.send(Msg::MoreLimits);
        }
    });
}
/// Reads the limits the tools left on this computer, and whatever else the settings name. `None` if somebody signed in meanwhile.
fn read_limits(cfg: &Ai) -> Option<(Vec<Plan>, Found)> {
    let app = claude_app_file();
    let claude = app.is_some();
    let mut all = vec![];
    if cfg.claude {
        // An account nobody has used for a month is probably gone.
        let recent = os::util::now() - 30 * 86400;
        let told = smooth_core::store::claude_files(&data_dir()).into_iter().filter_map(|(account, f)| usage::claude_of(&account, &os::util::read(&f)?, age(&f)?));
        all.extend(told.filter(|p| p.id == "claude" || p.seen > recent));
        all.extend(app.and_then(claude_app));
        all.extend(ask::known(Who::Claude).0.filter(|_| cfg.ask_claude));
    }
    let home = cfg.codex.then(codex_home).flatten();
    let since = || age(&home.as_ref()?.join("auth.json"));
    let codex_since = since();
    if let Some(home) = &home {
        all.extend(codex(home.join("sessions"), codex_since));
        let (asked, _) = ask::known(Who::Codex);
        if asked.as_ref().is_some_and(|p| codex_since.is_some_and(|t| p.seen < t)) {
            ask::forget(Who::Codex);
        } else {
            all.extend(asked.filter(|_| cfg.ask_codex));
        }
    }
    let files = os::agents::limits(cfg.t3);
    let mut t3: Vec<Plan> = files.iter().flatten().filter_map(|t| usage::t3(t)).collect();
    // It reads all accounts together, so one that stayed behind was removed there.
    let newest = t3.iter().map(|p| p.seen).max().unwrap_or(0);
    t3.retain(|p| p.seen > newest - 86400);
    let agy = agy_exe();
    if cfg.antigravity {
        if let Some(exe) = agy.as_deref() {
            all.extend(antigravity(exe));
        }
    }
    let orca = orca_file().map(|f| if cfg.orca { orca(f) } else { vec![] });
    let mut found = Found {
        codex_since,
        t3: files.map(|_| t3.len()),
        orca: orca.as_ref().map(Vec::len),
        claude,
        antigravity: agy.is_some(),
        own: vec![],
        copilot: os::copilot::root().is_some(),
        opencode: os::opencode::database().is_some(),
        asked: [Who::Claude, Who::Codex].map(|w| ask::known(w).1),
    };
    all.extend(t3);
    all.extend(orca.into_iter().flatten());
    for s in &cfg.sources {
        let own = match s.starts_with("https://") {
            true => usage::own(&fetched(s), s, os::util::now()),
            false => os::util::read(s).map(|t| usage::own(&t, s, age(s.as_ref()).unwrap_or(0))).unwrap_or_default(),
        };
        found.own.push(own.len());
        all.extend(own);
    }
    // A slow custom source may have kept this worker alive across an account switch.
    (since() == codex_since).then(|| (usage::in_order(usage::merge(all)), found))
}
fn agy_exe() -> Option<PathBuf> {
    let default = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join(r"agy\bin\agy.exe"));
    let from_path = std::env::var_os("PATH").into_iter().flat_map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).map(|d| d.join("agy.exe"));
    default.into_iter().chain(from_path).find(|p| p.is_file())
}
/// Quota from the Antigravity CLI, asked for at most every five minutes.
fn antigravity(exe: &Path) -> Option<Plan> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use windows::Win32::System::Threading::CREATE_NO_WINDOW;
    static KEPT: Mutex<Option<(Instant, Option<Plan>)>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap();
    if let Some((at, plan)) = kept.as_ref() {
        if at.elapsed().as_secs() < 290 {
            return plan.clone();
        }
    }
    let ask = || {
        let mut p = Command::new(exe).args(["usage", "--json"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn().ok()?;
        let deadline = Instant::now() + Duration::from_secs(20);
        let ok = loop {
            match p.try_wait() {
                Ok(Some(status)) => break status.success(),
                Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
                _ => {
                    let _ = p.kill();
                    break false;
                }
            }
        };
        if !ok {
            return None;
        }
        let out = p.wait_with_output().ok()?;
        usage::antigravity(&String::from_utf8_lossy(&out.stdout), os::util::now())
    };
    let plan = ask();
    *kept = Some((Instant::now(), plan.clone()));
    plan
}

/// Tells when a file with limits of one's own changes, for as long as the answer is kept. Others may be written all the time next to it.
pub fn watch_source(link: &Link, path: &str) -> Option<os::files::Watch> {
    let (link, path) = (link.clone(), PathBuf::from(path));
    let dir = path.parent()?.to_path_buf();
    let written = |p: &Path| p.metadata().and_then(|m| m.modified()).ok();
    let mut last = written(&path);
    os::files::watch(&dir, move || {
        let now = written(&path);
        if now != std::mem::replace(&mut last, now) {
            link.send(Msg::MoreLimits);
        }
    })
}
/// A page that was asked for before.
struct Page {
    url: String,
    text: String,
    /// When it came. `None` while somebody is still waiting for it.
    at: Option<Instant>,
}
/// A page, asked for at most every five minutes.
fn fetched(url: &str) -> String {
    static KEPT: Mutex<Vec<Page>> = Mutex::new(vec![]);
    kept(&KEPT, url, || os::web::get(url).unwrap_or_default())
}
/// Nobody waits for a page that somebody else is fetching: a server may take very long, and the other limits have nothing to do with it.
fn kept(pages: &Mutex<Vec<Page>>, url: &str, get: impl FnOnce() -> String) -> String {
    {
        let mut pages = pages.lock().unwrap();
        match pages.iter_mut().find(|p| p.url == url) {
            Some(p) if p.at.is_none_or(|t| t.elapsed().as_secs() < 290) => return p.text.clone(),
            Some(p) => p.at = None,
            None => pages.push(Page { url: url.into(), text: String::new(), at: None }),
        }
    }
    let text = get();
    if let Some(p) = pages.lock().unwrap().iter_mut().find(|p| p.url == url) {
        (p.text, p.at) = (text.clone(), Some(Instant::now()));
    }
    text
}
type Dated = (std::time::SystemTime, PathBuf);
fn orca_file() -> Option<Dated> {
    let f = PathBuf::from(std::env::var_os("APPDATA")?).join(r"orca\orca-usage-readings.json");
    Some((f.metadata().ok()?.modified().ok()?, f))
}
/// It keeps many readings, so they are only gone through again when there are new ones.
fn orca(f: Dated) -> Vec<Plan> {
    static KEPT: Mutex<Option<(Dated, Vec<Plan>)>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap();
    match &*kept {
        Some((of, plans)) if *of == f => plans.clone(),
        _ => {
            let plans = os::util::read(&f.1).map(|t| usage::orca(&t)).unwrap_or_default();
            kept.insert((f, plans)).1.clone()
        }
    }
}
/// In the folder of the Claude app: there is one for each edition of it, including MSIX packages.
fn claude_app_file() -> Option<Dated> {
    let dir = |v: &str| std::env::var_os(v).map(PathBuf::from);
    claude_app_file_in(dir("LOCALAPPDATA").as_deref(), dir("APPDATA").as_deref())
}
fn claude_app_file_in(local: Option<&Path>, roaming: Option<&Path>) -> Option<Dated> {
    const NAME: &str = "plan-usage-history.json";
    let editions = local.into_iter().flat_map(|d| std::fs::read_dir(d.join("Claude-Data")).into_iter().flatten().flatten().map(|e| e.path()));
    let msix = local.into_iter().flat_map(|d| {
        std::fs::read_dir(d.join("Packages"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().to_ascii_lowercase().starts_with("claude_"))
            .map(|e| e.path().join(r"LocalCache\Roaming\Claude"))
    });
    let files = editions.chain(msix).chain(roaming.map(|d| d.join("Claude"))).map(|d| d.join(NAME));
    files.filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f))).max_by_key(|f| f.0)
}
fn claude_app(f: Dated) -> Option<Plan> {
    // It is written a few times an hour and looked at more often.
    static KEPT: Mutex<Option<(Dated, String)>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap();
    if kept.as_ref().is_none_or(|k| k.0 != f) {
        let text = os::util::read(&f.1)?;
        *kept = Some((f, text));
    }
    usage::claude_app(&kept.as_ref()?.1, os::util::now())
}
fn codex_home() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME").filter(|p| !p.is_empty()).map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join(".codex")))
}
fn codex(root: PathBuf, since: Option<i64>) -> Option<Plan> {
    use std::io::{Read, Seek, SeekFrom};
    // Year, month, day: the newest folders are the last ones by name.
    let newest = |p: &PathBuf| {
        let mut v: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect();
        v.sort();
        v.reverse();
        v
    };
    let days = newest(&root).into_iter().take(2).flat_map(|y| newest(&y).into_iter().take(2)).flat_map(|m| newest(&m).into_iter().take(4));
    let mut files: Vec<_> = days.take(6).flat_map(|d| newest(&d)).filter_map(|f| Some((age(&f)?, f))).collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    files.truncate(12);
    // Nothing has to be read again while none of them has grown.
    type Seen = (Option<i64>, Vec<(PathBuf, u64)>);
    static KEPT: Mutex<Option<(Seen, Option<Plan>)>> = Mutex::new(None);
    let seen = (since, files.iter().map(|(_, f)| (f.clone(), f.metadata().map_or(0, |m| m.len()))).collect());
    let mut kept = KEPT.lock().unwrap();
    if let Some((_, plan)) = kept.as_ref().filter(|k| k.0 == seen) {
        return plan.clone();
    }
    let plan = usage::newest_codex(&files, since, |f| {
        // The limits are repeated all the time, so the end of the file is enough.
        let mut f = std::fs::File::open(f).ok()?;
        let len = f.metadata().ok()?.len();
        f.seek(SeekFrom::Start(len.saturating_sub(512 << 10))).ok()?;
        let mut b = vec![];
        f.take(512 << 10).read_to_end(&mut b).ok()?;
        Some(b)
    });
    *kept = Some((seen, plan.clone()));
    plan
}

static LOOK: AtomicU64 = AtomicU64::new(0);
/// The longer side of the small picture of a desktop.
const SMALL: f32 = 480.0;
/// One screen region captured for Liquid Glass (`at: None` replaces the full texture).
pub struct GlassPiece {
    pub screen: isize,
    pub at: Option<Area>,
    pub p: Pixels,
}

/// `[bar, panel]` capture areas for a screen.
pub type GlassAreas = [Option<Area>; 2];

#[derive(Clone, Default)]
struct GlassTarget {
    run: bool,
    live_apps: bool,
    screens: Vec<(isize, i32, i32, i32, i32)>,
    exclude: Vec<isize>,
}

static GLASS_TARGET: Mutex<Option<GlassTarget>> = Mutex::new(None);
static GLASS_AREAS: Mutex<Vec<(isize, GlassAreas)>> = Mutex::new(Vec::new());
static GLASS_RUNNING: AtomicBool = AtomicBool::new(false);
static GLASS_ALIVE: AtomicBool = AtomicBool::new(false);
static GLASS_LOST: AtomicU64 = AtomicU64::new(0);
static GLASS_PENDING: AtomicBool = AtomicBool::new(false);
static GLASS_FRESH: AtomicBool = AtomicBool::new(true);
static GLASS_READY: AtomicBool = AtomicBool::new(false);
static GLASS_SOON: Mutex<Option<Instant>> = Mutex::new(None);
const PANEL_LINGER: Duration = Duration::from_secs(30);
static GLASS_STIR: AtomicU64 = AtomicU64::new(0);
type Whole = (isize, (i32, i32));
static GLASS_WHOLE: Mutex<(u64, Vec<Whole>)> = Mutex::new((0, vec![]));
static GLASS_THREAD: Mutex<Option<std::thread::Thread>> = Mutex::new(None);
static GLASS_EPOCH: AtomicU64 = AtomicU64::new(1);

fn glass_look() {
    if let Some(t) = GLASS_THREAD.lock().unwrap().as_ref() {
        t.unpark();
    }
}
pub fn glass_frame_done() {
    GLASS_PENDING.store(false, SeqCst);
    glass_look();
}
pub fn glass_from_scratch() {
    GLASS_EPOCH.fetch_add(1, SeqCst);
    glass_look();
}
pub fn set_glass_areas(areas: Vec<(isize, GlassAreas)>) -> bool {
    let mut now = GLASS_AREAS.lock().unwrap();
    if *now == areas {
        return false;
    }
    let had = |id: isize| now.iter().any(|a| a.0 == id && a.1[1].is_some());
    let opened = areas.iter().any(|a| a.1[1].is_some() && !had(a.0));
    *now = areas;
    drop(now);
    if opened {
        GLASS_FRESH.store(false, SeqCst);
    }
    glass_look();
    opened && GLASS_RUNNING.load(SeqCst)
}

struct Eye {
    area: Area,
    caps: Magnifiers,
    last: Vec<u8>,
    spare: Vec<u8>,
    pace: Pace,
    rush: Rush,
    due: Instant,
    roomy: Option<Instant>,
}

/// Magnifiers nobody needs at the moment, and since when. Windows keeps up to 3 MB per closed magnifier,
/// so they are pooled and reused, closing only after staying idle.
#[derive(Default)]
struct Pool {
    spare: Vec<(Instant, os::wallpaper::MagCapture)>,
    out: usize,
}
thread_local! {
    static POOL: std::cell::RefCell<Pool> = std::cell::RefCell::default();
}
impl Pool {
    const LINGER: Duration = Duration::from_secs(90);
    const LOSS: u64 = 24 << 20;
    const AWAY: Duration = Duration::from_secs(600);
    fn take(exclude: &[isize]) -> Option<os::wallpaper::MagCapture> {
        POOL.with_borrow_mut(|p| {
            let m = p.spare.pop().map(|s| s.1).or_else(|| os::wallpaper::MagCapture::new(64, 64, exclude))?;
            m.anew();
            p.out += 1;
            Some(m)
        })
    }
    fn give(all: impl Iterator<Item = os::wallpaper::MagCapture>) {
        POOL.with_borrow_mut(|p| {
            for m in all {
                p.spare.push((Instant::now(), m));
                p.out = p.out.saturating_sub(1);
            }
        });
    }
    fn out() -> usize {
        POOL.with_borrow(|p| p.out)
    }
    fn tidy(looking: bool) -> bool {
        POOL.with_borrow_mut(|p| {
            while let Some((since, m)) = p.spare.first() {
                let (idle, cost) = (since.elapsed(), m.largest() as u64);
                if idle < Self::LINGER || GLASS_LOST.load(SeqCst) + cost > Self::LOSS && (looking || idle < Self::AWAY) {
                    break;
                }
                GLASS_LOST.fetch_add(cost, SeqCst);
                p.spare.remove(0);
            }
            p.spare.is_empty()
        })
    }
}

#[derive(Default)]
struct Magnifiers {
    all: Vec<os::wallpaper::MagCapture>,
    turn: usize,
    looks: u32,
    needed: Option<Instant>,
}
impl Magnifiers {
    const LINGER: Duration = Duration::from_secs(20);
    const MOST: usize = 3;
    fn new(exclude: &[isize]) -> Self {
        Self { all: Pool::take(exclude).into_iter().collect(), ..Default::default() }
    }
    fn next(&mut self, fast: bool, most: usize, exclude: &[isize]) -> Option<&mut os::wallpaper::MagCapture> {
        self.looks = self.looks.saturating_add(1);
        if fast {
            self.needed = Some(Instant::now());
            if self.all.len() < 3 && self.looks > 6 && Pool::out().saturating_sub(self.all.len()) + 3 <= most {
                self.all.extend(Pool::take(exclude));
                self.looks = 0;
            }
        } else if self.all.len() > 1 && self.needed.is_none_or(|t| t.elapsed() > Self::LINGER) {
            self.only_one();
        }
        self.turn = if self.all.len() == 3 { (self.turn + 1) % 3 } else { 0 };
        self.all.get_mut(self.turn)
    }
    fn only_one(&mut self) {
        Pool::give(self.all.drain(1.min(self.all.len())..));
    }
}
impl Drop for Magnifiers {
    fn drop(&mut self) {
        Pool::give(self.all.drain(..));
    }
}

pub fn set_glass_target(link: &Link, active: bool, live_apps: bool, screens: Vec<(isize, i32, i32, i32, i32)>, exclude: Vec<isize>) {
    let run = active && !screens.is_empty();
    let mut target = GLASS_TARGET.lock().unwrap();
    *target = Some(GlassTarget { run, live_apps, screens, exclude });
    if !run {
        return;
    }
    let ran = GLASS_RUNNING.swap(true, SeqCst);
    if GLASS_ALIVE.swap(true, SeqCst) {
        drop(target);
        if !ran {
            glass_look();
        }
        return;
    }
    drop(target);
    let link = link.clone();
    thread("glass-loop", move || {
        *GLASS_THREAD.lock().unwrap() = Some(std::thread::current());
        glass_loop(&link);
        *GLASS_THREAD.lock().unwrap() = None;
    });
}

pub fn stop_glass() {
    *GLASS_TARGET.lock().unwrap() = None;
    glass_look();
    let since = Instant::now();
    while GLASS_ALIVE.load(SeqCst) && since.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn glass_loop(link: &Link) {
    #[link(name = "winmm")]
    extern "system" {
        fn timeBeginPeriod(uperiod: u32) -> u32;
        fn timeEndPeriod(uperiod: u32) -> u32;
    }
    const MOVING: Duration = Duration::from_micros(16_600);
    let began = Instant::now();
    let mut exact = false;
    let mut eyes: std::collections::HashMap<(isize, usize), Eye> = Default::default();
    let (mut epoch, kept) = std::mem::take(&mut *GLASS_WHOLE.lock().unwrap());
    let mut whole: std::collections::HashMap<isize, (i32, i32)> = kept.into_iter().collect();
    let mut stirred = 0;
    let mut mode = None;
    let mut used: Option<Instant> = None;
    loop {
        os::wallpaper::MagCapture::listen();
        let none_left = Pool::tidy(GLASS_RUNNING.load(SeqCst));
        let t = {
            let target = GLASS_TARGET.lock().unwrap();
            let run = target.as_ref().is_some_and(|t| t.run);
            if !run {
                GLASS_RUNNING.store(false, SeqCst);
                if target.is_none() || none_left && eyes.is_empty() {
                    GLASS_ALIVE.store(false, SeqCst);
                    break;
                }
            }
            target.clone().unwrap_or_default()
        };
        if !t.run {
            eyes.clear();
            GLASS_READY.store(false, SeqCst);
            if std::mem::take(&mut exact) {
                unsafe { timeEndPeriod(1) };
            }
            std::thread::park_timeout(Duration::from_secs(5));
            continue;
        }
        if GLASS_PENDING.load(SeqCst) && GLASS_FRESH.load(SeqCst) {
            std::thread::park_timeout(Duration::from_millis(4));
            continue;
        }
        let e = GLASS_EPOCH.load(SeqCst);
        let switched = mode.replace(t.live_apps).is_some_and(|m| m != t.live_apps);
        if e != epoch || switched {
            epoch = e;
            whole.clear();
            eyes.values_mut().for_each(|e| e.last.clear());
        }
        eyes.retain(|k, _| t.screens.iter().any(|s| s.0 == k.0));
        whole.retain(|k, _| t.screens.iter().any(|s| s.0 == *k));
        let areas = GLASS_AREAS.lock().unwrap().clone();
        let start = Instant::now();
        let news = GLASS_STIR.load(SeqCst);
        if std::mem::replace(&mut stirred, news) != news {
            for e in eyes.values_mut() {
                e.pace.wake();
                e.due = e.due.min(start);
            }
        }
        let mut next = start + Duration::from_millis(250);
        let mut flushed = false;
        let mut out = vec![];
        for &(id, x, y, w, h) in &t.screens {
            if !t.live_apps {
                let eye = eyes.entry((id, 0)).or_insert_with(|| Eye {
                    area: (0, 0, w, h),
                    caps: Default::default(),
                    last: vec![],
                    spare: vec![],
                    pace: Pace::new(Duration::from_millis(33), Duration::from_millis(1000)),
                    rush: Rush::default(),
                    due: start,
                    roomy: None,
                });
                if eye.due <= start {
                    let mut news = false;
                    if let Some(p) = os::wallpaper::capture_desktop(x, y, w, h) {
                        let full = (p.w, p.h) == (w as u32, h as u32);
                        let part = full && whole.get(&id) == Some(&(w, h)) && eye.last.len() == p.bgra.len();
                        let changed = if part { live::changed(&eye.last, &p.bgra, w as usize) } else { None };
                        news = if part { changed.is_some() } else { eye.last != p.bgra };
                        if news {
                            eye.last.clone_from(&p.bgra);
                            out.push(match changed {
                                Some(n) => {
                                    let p = Pixels { w: n.2 as u32, h: n.3 as u32, bgra: live::cut(&eye.last, w as usize, n) };
                                    GlassPiece { screen: id, at: Some(n), p }
                                }
                                None => {
                                    if full {
                                        whole.insert(id, (w, h));
                                    }
                                    GlassPiece { screen: id, at: None, p }
                                }
                            });
                        }
                    }
                    eye.due = start + eye.pace.next(news);
                }
                next = next.min(eye.due);
                continue;
            }
            if whole.get(&id) != Some(&(w, h)) {
                eyes.iter_mut().filter(|e| e.0 .0 == id).for_each(|e| e.1.last.clear());
                let p = os::wallpaper::capture_desktop(x, y, w, h);
                let Some(p) = p.filter(|p| (p.w, p.h) == (w as u32, h as u32)) else { continue };
                out.push(GlassPiece { screen: id, at: None, p });
                whole.insert(id, (w, h));
            }
            let places = areas.iter().find(|a| a.0 == id).map_or([None; 2], |a| a.1);
            for (slot, place) in places.into_iter().enumerate() {
                let Some(area) = place.filter(|a| a.0 + a.2 <= w && a.1 + a.3 <= h) else {
                    if let Some(e) = eyes.get_mut(&(id, slot)) {
                        if !e.last.is_empty() {
                            used = Some(start);
                        }
                        (e.last, e.spare, e.due) = (vec![], vec![], start);
                        e.caps.only_one();
                    }
                    if slot == 1 {
                        let soon = used.max(*GLASS_SOON.lock().unwrap()).is_some_and(|t| start.saturating_duration_since(t) < PANEL_LINGER);
                        let ready = eyes.contains_key(&(id, 1));
                        if soon && !ready {
                            let caps = Magnifiers::new(&t.exclude);
                            for c in &caps.all {
                                c.capture_into(x, y, &mut vec![]);
                            }
                            eyes.insert((id, 1), Eye { area: (0, 0, w, h), caps, last: vec![], spare: vec![], pace: Pace::new(MOVING, MOVING), rush: Rush::default(), due: start, roomy: None });
                        } else if !soon && ready {
                            eyes.remove(&(id, 1));
                        }
                    }
                    continue;
                };
                let pace = Pace::new(MOVING, Duration::from_millis(if slot == 0 { 100 } else { 40 }));
                let eye = eyes.entry((id, slot)).or_insert_with(|| Eye { area, caps: Default::default(), last: vec![], spare: vec![], pace, rush: Rush::default(), due: start, roomy: None });
                let smaller = eye.area != area && live::holds(eye.area, area);
                let since = *eye.roomy.get_or_insert(start);
                if !smaller {
                    eye.roomy = None;
                }
                if eye.area != area && (!smaller || eye.last.is_empty() || start - since > Duration::from_millis(400)) {
                    (eye.area, eye.pace, eye.due, eye.roomy) = (area, pace, start, None);
                    eye.last.clear();
                }
                let area = eye.area;
                if eye.due <= start {
                    let (ax, ay, aw, ah) = area;
                    if eye.caps.all.is_empty() {
                        eye.caps = Magnifiers::new(&t.exclude);
                    }
                    let (mut news, mut again) = (None, false);
                    let mut confirm_buf = Vec::new();
                    if let Some(c) = eye.caps.next(slot == 0 && eye.rush.fast(began.elapsed()), Magnifiers::MOST + t.screens.len().saturating_sub(1), &t.exclude) {
                        c.resize(aw, ah);
                        c.set_excluded(&t.exclude);
                        // Align panel captures (Start / Win+S / menus) to a completed DWM composition
                        // frame so `MagSetWindowSource` never reads mid-frame horizontal tears.
                        if slot == 1 {
                            let _ = unsafe { windows::Win32::Graphics::Dwm::DwmFlush() };
                            flushed = true;
                        }
                        if c.capture_into(x + ax, y + ay, &mut eye.spare) {
                            news = if eye.last.len() == eye.spare.len() { live::changed(&eye.last, &eye.spare, aw as usize) } else { Some((0, 0, aw, ah)) };
                        } else {
                            again = c.in_doubt();
                        }
                    }
                    if let Some(n) = news {
                        // Never overwrite `eye.last` until the candidate frame in `eye.spare` is verified.
                        // Confirm wide partial-height bands (common DWM/translucent-window tears during redraw)
                        // using a separate confirm buffer so a rejected tear can never poison `eye.last`.
                        let torn_candidate = slot == 1 && !eye.last.is_empty() && n.2 >= (aw * 3) / 4 && n.3 < ah;
                        let confirmed = if torn_candidate {
                            if let Some(c) = eye.caps.all.first() {
                                let _ = unsafe { windows::Win32::Graphics::Dwm::DwmFlush() };
                                flushed = true;
                                if c.capture_into(x + ax, y + ay, &mut confirm_buf) && confirm_buf.len() == eye.last.len() {
                                    // Compare the re-captured post-flush frame against the last clean frame:
                                    // reject if the tear vanished; accept if both captures agree or expanded cleanly.
                                    if let Some(n2) = live::changed(&eye.last, &confirm_buf, aw as usize) {
                                        let steady = live::changed(&eye.spare, &confirm_buf, aw as usize).is_none();
                                        std::mem::swap(&mut eye.spare, &mut confirm_buf);
                                        steady || n2.3 >= n.3
                                    } else {
                                        false
                                    }
                                } else {
                                    false
                                }
                            } else {
                                false
                            }
                        } else {
                            true
                        };
                        if confirmed {
                            // Recompute dirty rect in case `confirm_buf` replaced `eye.spare`.
                            let patch = if eye.last.len() == eye.spare.len() { live::changed(&eye.last, &eye.spare, aw as usize) } else { Some((0, 0, aw, ah)) };
                            std::mem::swap(&mut eye.last, &mut eye.spare);
                            if let Some(p_rect) = patch {
                                let p = Pixels { w: p_rect.2 as u32, h: p_rect.3 as u32, bgra: live::cut(&eye.last, aw as usize, p_rect) };
                                out.push(GlassPiece { screen: id, at: Some((ax + p_rect.0, ay + p_rect.1, p_rect.2, p_rect.3)), p });
                                eye.rush.changed(began.elapsed());
                            }
                        }
                        eye.due = if again { start } else { start + eye.pace.next(confirmed) };
                    } else {
                        eye.due = if again { start } else { start + eye.pace.next(false) };
                    }
                }
                next = next.min(eye.due);
            }
        }
        GLASS_READY.store(eyes.keys().any(|k| k.1 == 1), SeqCst);
        let seen_open = eyes.iter().any(|(k, e)| k.1 == 1 && !e.last.is_empty());
        if !out.is_empty() {
            GLASS_PENDING.store(true, SeqCst);
            link.send(Msg::GlassFrame(out));
        }
        if seen_open {
            let now = GLASS_AREAS.lock().unwrap();
            if *now == areas {
                GLASS_FRESH.store(true, SeqCst);
            }
        }
        let wait = next.saturating_duration_since(Instant::now());
        let fast = wait < Duration::from_millis(20);
        if fast != exact {
            unsafe {
                if fast {
                    timeBeginPeriod(1);
                } else {
                    timeEndPeriod(1);
                }
            }
            exact = fast;
        }
        if !wait.is_zero() {
            std::thread::park_timeout(wait);
        } else if flushed || start.elapsed() > Duration::from_millis(3) {
        } else if unsafe { windows::Win32::Graphics::Dwm::DwmFlush() }.is_err() {
            std::thread::sleep(Duration::from_millis(7));
        }
    }
    *GLASS_WHOLE.lock().unwrap() = (epoch, whole.into_iter().collect());
    if exact {
        unsafe {
            timeEndPeriod(1);
        }
    }
}

/// `screens`: all with a bar, the main one first, as id, x, y, width, height. `blur`: whether the glass needs pictures too. `raw`: whether Liquid Glass needs full-res wallpaper pixels.
pub fn wallpaper(link: &Link, screens: Vec<(isize, i32, i32, i32, i32)>, blur: bool, raw: bool) {
    let link = link.clone();
    let turn = LOOK.fetch_add(1, SeqCst) + 1;
    thread("wallpaper", move || {
        let (mut small, mut accent, mut blurred, mut full) = (vec![], None, vec![], vec![]);
        for (id, x, y, w, h) in screens {
            let now = os::wallpaper::current(x + w / 2, y + h / 2);
            let k = SMALL / w.max(h).max(1) as f32;
            let p = os::wallpaper::pixels(&now, ((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1));
            if small.is_empty() {
                accent = smooth_core::color::accent(&p.rgba());
            }
            small.push((id, p));
            if blur {
                let mut p = os::wallpaper::pixels(&now, (w / 8).max(1) as u32, (h / 8).max(1) as u32);
                p.blur(9);
                blurred.push((id, p));
            }
            if raw {
                full.push((id, os::wallpaper::pixels(&now, w.max(1) as u32, h.max(1) as u32)));
            }
        }
        // Drop the result if a newer check has started.
        if LOOK.load(SeqCst) == turn {
            link.send(Msg::Wallpaper(small, accent, blurred, full));
        }
    });
}

/// Let the user choose a picture for an app.
pub fn choose_icon(link: &Link, id: String) {
    let link = link.clone();
    thread("icon", move || {
        if let Some(p) = crate::pick::picture() {
            link.send(os::image::load(&p, 16).map_or_else(|e| Msg::Kept(Err(e.message())), |_| Msg::ChosenIcon(id, p)));
        }
    });
}

/// Let the user choose a program that stands in for one of Windows.
pub fn choose_tool(link: &Link, t: Tool) {
    let link = link.clone();
    thread("tool", move || {
        if let Some(p) = crate::pick::program() {
            link.send(Msg::ChosenTool(t, p));
        }
    });
}

/// Write the settings into a file the user chooses.
pub fn keep_settings(link: &Link, cfg: Config) {
    let link = link.clone();
    thread("settings", move || {
        if let Some(p) = crate::pick::settings(true) {
            link.send(Msg::Kept(cfg.save(Path::new(&p)).map_err(|e| e.to_string())));
        }
    });
}
/// Read them from such a file.
pub fn load_settings(link: &Link) {
    let link = link.clone();
    thread("settings", move || {
        if let Some(p) = crate::pick::settings(false) {
            link.send(Msg::Loaded(std::fs::read_to_string(p).ok().and_then(|t| Config::given(&t)).map(Box::new)));
        }
    });
}

pub fn mail_connect(link: &Link, acct: smooth_core::mail::Account, password: String) {
    let link = link.clone();
    thread("mail-connect", move || {
        let res = (|| {
            os::mail::test_login(&acct, &password)?;
            os::mail::vault_save(&acct.id, &acct.email, &password)?;
            os::mail::fetch_inbox(&acct, &password, 40)
        })();
        link.send(Msg::MailConnected(acct, res));
    });
}

pub fn mail_sync(link: &Link, accounts: Vec<smooth_core::mail::Account>) {
    for acct in accounts {
        let link = link.clone();
        thread("mail-sync", move || {
            let Some(pw) = os::mail::vault_load(&acct.id) else {
                link.send(Msg::MailInbox(acct.id, Err("Password missing from Windows vault. Reconnect this account.".into())));
                return;
            };
            let res = os::mail::fetch_inbox(&acct, &pw, 40);
            link.send(Msg::MailInbox(acct.id, res));
        });
    }
}

pub fn mail_body(link: &Link, acct: smooth_core::mail::Account, msg_id: String, uid: u32) {
    let link = link.clone();
    thread("mail-body", move || {
        let res = match os::mail::vault_load(&acct.id) {
            Some(pw) => os::mail::fetch_body(&acct, &pw, uid),
            None => Err("Password missing from Windows vault.".into()),
        };
        link.send(Msg::MailBody(msg_id, res));
    });
}

pub fn mail_set_seen(link: &Link, acct: smooth_core::mail::Account, msg_id: String, uid: u32, seen: bool) {
    let link = link.clone();
    thread("mail-seen", move || {
        let res = match os::mail::vault_load(&acct.id) {
            Some(pw) => os::mail::set_seen(&acct, &pw, uid, seen),
            None => Err("Password missing from Windows vault.".into()),
        };
        link.send(Msg::MailOpDone(msg_id, res));
    });
}

pub fn mail_delete(link: &Link, acct: smooth_core::mail::Account, msg_id: String, uid: u32) {
    let link = link.clone();
    thread("mail-del", move || {
        let res = match os::mail::vault_load(&acct.id) {
            Some(pw) => os::mail::delete_message(&acct, &pw, uid),
            None => Err("Password missing from Windows vault.".into()),
        };
        link.send(Msg::MailOpDone(msg_id, res));
    });
}

pub fn mail_send(
    link: &Link,
    acct: smooth_core::mail::Account,
    draft_id: Option<String>,
    to: String,
    subject: String,
    body: String,
    in_reply_to: String,
) {
    let link = link.clone();
    thread("mail-send", move || {
        let res = match os::mail::vault_load(&acct.id) {
            Some(pw) => os::mail::send_mail(&acct, &pw, &to, &subject, &body, &in_reply_to),
            None => Err("Password missing from Windows vault. Reconnect this account.".into()),
        };
        link.send(Msg::MailSent(draft_id, res));
    });
}

pub fn hyperv_list(link: &Link) {
    static BUSY: AtomicBool = AtomicBool::new(false);
    if BUSY.swap(true, SeqCst) {
        return;
    }
    let link = link.clone();
    thread("hyperv-list", move || {
        let status = os::hyperv::list();
        BUSY.store(false, SeqCst);
        link.send(Msg::HyperV(status));
    });
}

pub fn hyperv_action(link: &Link, cmd: crate::state::HyperVCmd, name: String) {
    use crate::state::HyperVCmd as C;
    let link = link.clone();
    thread("hyperv-act", move || {
        let res = match cmd {
            C::Start => os::hyperv::start(&name),
            C::Shutdown => os::hyperv::shutdown(&name),
            C::TurnOff => os::hyperv::turn_off(&name),
            C::Restart => os::hyperv::restart(&name),
            C::Pause => os::hyperv::pause(&name),
            C::Resume => os::hyperv::resume(&name),
            C::Save => os::hyperv::save(&name),
            C::Checkpoint => {
                let stamp = os::util::local_now();
                let d = date::Date::of(stamp);
                let h = stamp.rem_euclid(86_400) / 3600;
                let m = (stamp.rem_euclid(3600)) / 60;
                let snap = format!("Smooth {:04}-{:02}-{:02} {:02}-{:02}", d.y, d.m, d.d, h, m);
                os::hyperv::create_checkpoint(&name, &snap)
            }
        };
        link.send(Msg::HyperVDone(res));
    });
}

pub fn hyperv_inspect(link: &Link, name: String) {
    let link = link.clone();
    thread("hyperv-disks", move || {
        let res = os::hyperv::inspect_disks(&name);
        link.send(Msg::HyperVDisks(name, res));
    });
}

pub fn hyperv_create(link: &Link, opts: os::hyperv::CreateOptions) {
    let link = link.clone();
    thread("hyperv-create", move || {
        let res = os::hyperv::quick_create(&opts);
        link.send(Msg::HyperVDone(res));
    });
}

pub fn hyperv_pick_iso(link: &Link) {
    let link = link.clone();
    thread("hyperv-iso", move || {
        if let Some(p) = crate::pick::iso() {
            link.send(Msg::HyperVIso(p));
        }
    });
}

pub fn hyperv_delete(link: &Link, name: String) {
    let link = link.clone();
    thread("hyperv-delete", move || {
        let res = os::hyperv::delete_vm(&name);
        link.send(Msg::HyperVDone(res));
    });
}

pub fn hyperv_restore(link: &Link, vm: String, snap: String) {
    let link = link.clone();
    thread("hyperv-restore", move || {
        let res = os::hyperv::restore_checkpoint(&vm, &snap);
        link.send(Msg::HyperVDone(res));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_app_file_finds_msix_and_picks_newest() {
        let base = std::env::temp_dir().join(format!("smooth-claude-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let local = base.join("Local");
        let roaming = base.join("Roaming");
        let old = roaming.join("Claude");
        let msix = local.join("Packages").join("Claude_pzs8sxrjxfjjc").join("LocalCache").join("Roaming").join("Claude");
        let other = local.join("Packages").join("Other_abc").join("LocalCache").join("Roaming").join("Claude");
        for d in [&old, &msix, &other] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(old.join("plan-usage-history.json"), "{}").unwrap();
        // Ensure a distinct newer timestamp for the MSIX file.
        std::thread::sleep(std::time::Duration::from_millis(20));
        let expected = msix.join("plan-usage-history.json");
        std::fs::write(&expected, "{}").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(other.join("plan-usage-history.json"), "{}").unwrap();

        let found = claude_app_file_in(Some(&local), Some(&roaming)).map(|(_, p)| p);
        assert_eq!(found, Some(expected));

        let _ = std::fs::remove_dir_all(&base);
    }
    #[test]
    fn looks_at_orca_again_when_it_wrote_something() {
        let f = std::env::temp_dir().join(format!("smooth-orca-{}.json", std::process::id()));
        let used = |used: i64, secs: u64| {
            std::fs::write(&f, format!(r#"{{"series":{{"local|codex|default|weekly":{{"points":[[100,{used},500]]}}}}}}"#)).unwrap();
            orca((std::time::UNIX_EPOCH + Duration::from_secs(secs), f.clone()))[0].windows[0].used
        };
        assert_eq!((used(15, 1), used(20, 1), used(20, 2)), (15.0, 15.0, 20.0));
        let _ = std::fs::remove_file(f);
    }
    #[test]
    fn a_slow_server_holds_up_nobody_else() {
        let pages = Mutex::new(vec![]);
        kept(&pages, "slow", || {
            // While this one is still on its way.
            assert_eq!(kept(&pages, "quick", || "b".into()), "b");
            assert_eq!(kept(&pages, "slow", || unreachable!("asked for twice")), "");
            "a".into()
        });
        for (url, text) in [("slow", "a"), ("quick", "b")] {
            assert_eq!(kept(&pages, url, || unreachable!("asked for again too soon")), text);
        }
        // Once it is old it is fetched again, and until then the last answer counts.
        pages.lock().unwrap()[0].at = Instant::now().checked_sub(std::time::Duration::from_secs(300));
        let text = kept(&pages, "slow", || {
            assert_eq!(kept(&pages, "slow", || unreachable!("asked for twice")), "a");
            "c".into()
        });
        assert_eq!(text, "c");
    }
}
