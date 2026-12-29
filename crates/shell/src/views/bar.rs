//! The bar: the islands and the pill at rest.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::Align;
use smooth_core::agents::Phase;
use smooth_core::battery::{DeviceKind, Peripheral};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Ai, Count, Detail, DiskShows, Island, Ring};
use smooth_core::date::{countdown, minutes, Date};
use smooth_core::feeds::Sky;
use smooth_core::i18n::{plural, span, tr, weekday_short};
use smooth_core::{rect, Rect};

pub const H: f32 = 40.0;
pub const PILL_H: f32 = 46.0;
pub const SLOT: f32 = 42.0;
/// The sprite of the mark, among those of the apps.
const START: &str = "start:";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 34.0;
const SHOT_GAP: f32 = 6.0;
pub const SHOT_ROUND: f32 = 10.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);

/// Lays things out from left to right. Without a painter it only measures.
struct Flow<'u, 'a, 'p> {
    ui: Option<&'u mut Ui<'a, 'p>>,
    sh: &'u Shared,
    c: Palette,
    x: f32,
    h: f32,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = rect(self.x, 0.0, w, self.h);
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    fn gap(&mut self, w: f32) {
        self.x += w;
    }
    fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let h = if i == Island::Pill { pill_height(st) } else { H };
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h };
    island(&mut f, st, ctx, i);
    (f.x.ceil(), h)
}
pub fn pill_height(st: &State) -> f32 {
    match st.pill() {
        Pill::Toast => 62.0,
        _ => PILL_H,
    }
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx, c, h) = (ui.st, ui.ctx, ui.c, ui.p.area().h);
    let sh = ui.p.shared();
    if let Some(whole) = whole(st, i) {
        let a = ui.p.area();
        let s = ui.spot(a, &whole.0, a.h / 2.0, whole.1);
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = detail(st, i);
        s.take = st.shot.map(|s| s.id).filter(|_| i == Island::Pill && st.pill() == Pill::Shot);
        // Without words on it, it says them when pointed at.
        s.tip = match i {
            Island::Ai if st.cfg.ai.detail == Detail::Rings || (st.cfg.ai.detail == Detail::Accounts && (!st.cfg.ai.names || !st.cfg.ai.numbers || st.cfg.ai.rings == Ring::Dual)) => {
                Some(s.detail.clone())
            }
            Island::Batteries if !s.detail.is_empty() => Some(s.detail.clone()),
            Island::Batteries | Island::ShowDesktop => Some(s.label.clone()),
            _ => None,
        };
    }
    island(&mut Flow { ui: Some(ui), sh, c, x: 0.0, h }, st, ctx, i);
}

/// What an island says, in words.
fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => format!("{}, {}", percent(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Cpu => percent(s.cpu),
        Island::Disk => s.disks.first().map_or(String::new(), |d| match st.cfg.bar.disk {
            DiskShows::Free => format!("{}: {}", d.letter, tr("{} free").replace("{}", &bytes(d.free))),
            DiskShows::Activity => format!("{}: {}", d.letter, tr("{} active").replace("{}", &percent(d.busy))),
        }),
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(s.down), tr("Upload"), speed(s.up)),
        Island::Ai => {
            let now = utc(st);
            let all: Vec<_> = on_bar(st)
                .map(|(p, w)| {
                    if st.cfg.ai.detail == Detail::Accounts && st.cfg.ai.rings == Ring::Dual {
                        if let Some((outer, Some(inner))) = p.dual(now) {
                            return format!("{} {} / {}", p.name, percent(st.cfg.ai.shown(outer.used / 100.0)), percent(st.cfg.ai.shown(inner.used / 100.0)));
                        }
                    }
                    format!("{} {}", p.name, percent(st.cfg.ai.shown(w.used / 100.0)))
                })
                .collect();
            let what = if st.cfg.ai.count == Count::Left && !all.is_empty() { format!("{} ", tr("Left:")) } else { String::new() };
            what + &all.join(", ")
        }
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        Island::Batteries => st
            .device_batteries()
            .iter()
            .map(|d| {
                let mut parts = vec![d.name.as_str()];
                let value = device_battery_text(d);
                if !value.is_empty() {
                    parts.push(&value);
                }
                if d.charging {
                    parts.push("Charging");
                } else if !d.live {
                    parts.push("Last known");
                }
                parts.join(" · ")
            })
            .collect::<Vec<_>>()
            .join(", "),
        _ => String::new(),
    }
}

/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, i: Island) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Pill => Some(match st.pill() {
            Pill::Toast => {
                let t = st.toast.as_ref()?;
                (
                    format!("{}: {}. {}", t.note.app, t.note.title, t.note.body),
                    match &t.to {
                        To::Sender => Act::NoteOpen(t.note.id),
                        To::Thread(id) => Act::Agent(id.clone()),
                        To::Download { source, .. } => launcher_action(st, source),
                        To::Update => Act::Open(What::Update),
                    },
                )
            }
            Pill::Agents => match st.busy_agents()[..] {
                [a] => (format!("{}: {}", a.title, doing(a.phase)), Act::Agent(a.id.clone())),
                _ => ("T3 Code".into(), st.t3().map_or(Act::Toggle(What::Home), |a| Act::App(a.id.clone()))),
            },
            Pill::Download => {
                let d = st.downloads.first()?;
                let (title, detail, value) = download_labels(d);
                (format!("{} · {title} · {value} · {detail}", tr("Download")), Act::Toggle(What::Home))
            }
            Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
            Pill::Code => (format!("{}: {}", tr("Copy"), st.code.as_ref()?.digits), Act::CopyCode),
            Pill::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(What::Home)),
            _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
        }),
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Ai => w("AI limits"),
        Island::Github => w("GitHub"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::Batteries => Some(("Device batteries".to_string(), Act::Toggle(What::Widget(i)))),
        Island::Custom => Some(("Custom widgets".to_string(), Act::Toggle(What::Widget(i)))),
        Island::ShowDesktop => Some((super::settings::island_name(i).into(), Act::ShowDesktop)),
        Island::Status | Island::Apps | Island::Tray => None,
    }
}

/// The AI accounts on the bar, each with the limit that stands for it.
fn on_bar(st: &State) -> impl Iterator<Item = (&smooth_core::usage::Plan, smooth_core::usage::Window)> {
    let seats = smooth_core::usage::seats(&st.cfg.ai, &st.accounts);
    st.accounts.iter().zip(seats).filter(|x| x.1 == smooth_core::config::Seat::Bar).filter_map(|(p, _)| Some((p, p.main(st.cfg.ai.number, utc(st))?)))
}

pub fn percent(v: f32) -> String {
    smooth_core::i18n::percent((v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
    }
}
/// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let p = percent(ai.shown(used / 100.0));
    match ai.count {
        Count::Left => tr("{} left").replace("{}", &p),
        Count::Used => p,
    }
}
pub fn speed(v: f64) -> String {
    format!("{}{}", bytes(v as u64), tr("/s"))
}
pub fn mbps(bytes_per_sec: f64) -> String {
    let bits = (bytes_per_sec.max(0.0)) * 8.0;
    if bits >= 1_000_000.0 {
        format!("{:.1} Mbps", bits / 1_000_000.0)
    } else if bits >= 1_000.0 {
        format!("{:.0} Kbps", bits / 1_000.0)
    } else {
        format!("{:.0} bps", bits)
    }
}

fn gauge(f: &mut Flow, v: f32, glyph: char) {
    let c = f.c;
    f.add(24.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, load_color(&c, v), c.track);
        ui.p.icon(glyph, r, 10.0, c.dim);
    });
}

pub fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        Sky::Partly | Sky::Cloudy => "☁️",
        Sky::Fog => "🌫️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
pub fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
pub fn volume_glyph(st: &State) -> char {
    let s = &st.sound;
    match (s.volume * 100.0) as u32 {
        _ if s.muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    battery_level_glyph(b.percent, b.plugged)
}
pub fn battery_level_glyph(percent: u8, powered: bool) -> char {
    let i = (percent as usize + 5) / 10;
    if powered {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

pub(super) fn device_battery_glyph(d: &Peripheral) -> char {
    match d.kind {
        DeviceKind::Mouse => g::MOUSE,
        DeviceKind::Touchpad => g::TOUCHPAD,
        DeviceKind::Headset => g::HEADPHONES,
        DeviceKind::Keyboard => g::KEYBOARD,
        DeviceKind::Gamepad => g::GAMEPAD,
        DeviceKind::Phone => g::PHONE,
        DeviceKind::Speaker => g::SPEAKER,
        DeviceKind::Other => battery_level_glyph(d.percent.unwrap_or(0), false),
    }
}

fn device_battery_text(d: &Peripheral) -> String {
    d.level_label().unwrap_or_else(|| d.detail.clone())
}

fn pinned_tray(st: &State) -> impl Iterator<Item = usize> + '_ {
    st.cfg.bar.tray_pins.iter().filter_map(|key| st.tray.iter().position(|t| t.available() && t.pin_key == *key))
}

fn tray(f: &mut Flow, st: &State, ctx: Ctx) {
    let pins: Vec<_> = pinned_tray(st).collect();
    if pins.is_empty() {
        return;
    }
    let slots = ((ctx.w * 0.18 / 32.0) as usize).max(2);
    let visible = if pins.len() > slots { slots - 1 } else { pins.len() };
    f.gap(5.0);
    for &i in &pins[..visible] {
        f.add(32.0, |ui, r| super::quick::tray_icon(ui, i, r.center(32.0, 32.0)));
    }
    if visible < pins.len() {
        f.add(36.0, |ui, r| {
            let q = r.center(36.0, 32.0);
            ui.center(&format!("+{}", pins.len() - visible), q, 12.0, 600, ui.c.dim);
            ui.spot(q, tr("In the background"), 11.0, Act::Open(What::Quick(Quick::Main)));
        });
    }
    f.gap(5.0);
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let c = f.c;
    let day = Date::of(st.now);
    match i {
        Island::Pill => return pill(f, st, ctx.w),
        Island::Apps => return apps(f, st, ctx),
        Island::Tray => return tray(f, st, ctx),
        Island::ShowDesktop => return f.add(H, |ui, r| ui.p.icon(g::SCREEN, r, 18.0, c.text)),
        Island::Status => {
            f.gap(6.0);
            let chunk = |f: &mut Flow, label: &str, detail: String, act: Act, draw: &mut dyn FnMut(&mut Flow)| {
                let from = f.x;
                // The clickable area goes under what is drawn, so reserve it first.
                f.gap(9.0);
                draw(f);
                f.gap(9.0);
                let r = rect(from, 4.0, f.x - from, f.h - 8.0);
                if let Some(ui) = &mut f.ui {
                    let s = ui.spot(r, label, 16.0, act);
                    s.alt = Act::Open(What::Menu(Menu::Bar));
                    s.detail = detail;
                }
            };
            if let Some(w) = &st.weather {
                chunk(f, tr("Weather"), degrees(st, w.temp), Act::Toggle(What::Weather), &mut |f| {
                    f.text(sky_glyph(w.sky, w.day), 14.0, 400, c.text);
                    f.gap(5.0);
                    f.text(&degrees(st, w.temp), 13.0, 600, c.text);
                });
            }
            let now = format!("{}, {}", if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name }, percent(st.sound.volume));
            chunk(f, tr("Quick settings"), now, Act::Toggle(What::Quick(Quick::Main)), &mut |f| {
                if !st.in_use.microphone.is_empty() {
                    f.icon(g::MIC, 13.0, c.warn);
                    f.gap(7.0);
                }
                if !st.in_use.camera.is_empty() {
                    f.icon(g::CAMERA, 13.0, c.good);
                    f.gap(7.0);
                }
                f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim });
                f.gap(8.0);
                f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { c.text });
                if let Some(b) = &st.battery {
                    f.gap(8.0);
                    f.icon(battery_glyph(b), 17.0, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
                    f.gap(3.0);
                    f.sized(&smooth_core::i18n::percent(b.percent), "88%", 12.5, 400, c.dim);
                }
            });
            let now = smooth_core::i18n::long_date(day) + ", " + &st.clock_now();
            let like = if st.cfg.general.clock_seconds { smooth_core::date::clock_secs(20 * 3600 + 8 * 60 + 8, st.h24()) } else { st.clock(20 * 60) };
            chunk(f, tr("Home"), now, Act::Toggle(What::Home), &mut |f| {
                f.text(&format!("{} {}", weekday_short(day.weekday()), day.d), 13.0, 400, c.dim);
                f.gap(7.0);
                f.sized(&st.clock_now(), &like, 13.5, 600, c.text);
            });
            f.gap(6.0);
            return;
        }
        _ => {}
    }
    f.gap(10.0);
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            gauge(f, v, g::MEMORY);
            f.gap(8.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            f.gap(6.0);
            f.sized(&bytes(s.mem_used), &bytes(s.mem_total), 12.5, 400, c.dim);
        }
        Island::Cpu => {
            let v = st.stats.cpu;
            f.icon(g::CPU, 15.0, c.dim);
            f.gap(7.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            f.gap(8.0);
            f.add(52.0, |ui, r| {
                let mut h: Vec<f32> = st.cpu.iter().copied().collect();
                while h.len() < 30 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(rect(r.x, 11.0, r.w, r.h - 22.0), &h[h.len() - 30..], 1.6, load_color(&c, v), true);
            });
        }
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            match st.cfg.bar.disk {
                DiskShows::Free => {
                    let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
                    gauge(f, v, g::DISK);
                    f.gap(8.0);
                    f.text(&bytes(d.free), 13.0, 600, c.text);
                    f.gap(5.0);
                    f.text(tr("free"), 12.5, 400, c.dim);
                }
                DiskShows::Activity => {
                    gauge(f, d.busy, g::DISK);
                    f.gap(8.0);
                    f.sized(&percent(d.busy), "88%", 13.0, 600, c.text);
                }
            }
        }
        Island::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                f.text(&glyph.to_string(), 13.0, 600, c.accent);
                f.gap(4.0);
                f.sized(&speed(v), "88.8 MB/s", 12.5, 400, c.text);
                f.gap(if glyph == '↓' { 8.0 } else { 0.0 });
            }
        }
        Island::Ai => {
            let mut any = false;
            let cfg = &st.cfg.ai;
            if cfg.detail == Detail::Rings && on_bar(st).next().is_some() {
                // One small thing, quiet until a limit is nearly used up. The rest is a click away.
                f.x = (f.h - 24.0) / 2.0;
                f.add(24.0, |ui, r| {
                    for (i, (_, w)) in on_bar(st).take(3).enumerate() {
                        let v = w.used / 100.0;
                        ui.p.ring(r.cx(), r.cy(), 10.6 - 3.7 * i as f32, 2.3, cfg.shown(v), if v > 0.8 { load_color(&c, v) } else { c.dim }, load_track(&c, v));
                    }
                });
                f.x += (f.h - 24.0) / 2.0;
                return;
            }
            let now = utc(st);
            for (p, w) in on_bar(st) {
                let v = w.used / 100.0;
                let shown = cfg.shown(v);
                f.gap(if any { 12.0 } else { 0.0 });
                any = true;
                if cfg.detail == Detail::Accounts {
                    let mut part = false;
                    match cfg.rings {
                        Ring::Single => {
                            f.add(20.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 8.5, 3.0, shown, load_color(&c, v), load_track(&c, v)));
                            part = true;
                        }
                        Ring::Dual => {
                            let pair = p.dual(now);
                            f.add(24.0, |ui, r| match &pair {
                                Some((outer, Some(inner))) => {
                                    let (vo, vi) = (outer.used / 100.0, inner.used / 100.0);
                                    ui.p.ring(r.cx(), r.cy(), 10.0, 2.4, cfg.shown(vo), load_color(&c, vo), load_track(&c, vo));
                                    let inner_col = if vi > 0.8 { load_color(&c, vi) } else { c.accent.mix(c.text, 0.35) };
                                    ui.p.ring(r.cx(), r.cy(), 5.8, 2.2, cfg.shown(vi), inner_col, load_track(&c, vi));
                                }
                                _ => ui.p.ring(r.cx(), r.cy(), 8.5, 3.0, shown, load_color(&c, v), load_track(&c, v)),
                            });
                            part = true;
                        }
                        Ring::Off => {}
                    }
                    if cfg.logos {
                        if part {
                            f.gap(6.0);
                        }
                        f.add(16.0, |ui, r| super::widgets::ai_logo(ui, &p.maker, r.center(16.0, 16.0)));
                        part = true;
                    }
                    if cfg.names {
                        if part {
                            f.gap(if cfg.logos { 5.0 } else { 7.0 });
                        }
                        f.text(&p.name, 12.5, 400, c.dim);
                        part = true;
                    }
                    if cfg.numbers {
                        if part {
                            f.gap(if cfg.names || cfg.logos { 5.0 } else { 7.0 });
                        }
                        f.sized(&percent(shown), "88%", 13.0, 600, c.text);
                    }
                } else {
                    f.add(20.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 8.5, 3.0, shown, load_color(&c, v), load_track(&c, v)));
                    f.gap(7.0);
                    if cfg.detail == Detail::Names {
                        f.text(&p.name, 12.5, 400, c.dim);
                        f.gap(5.0);
                    }
                    f.sized(&percent(shown), "88%", 13.0, 600, c.text);
                }
            }
            if !any {
                f.icon(g::BOLT, 14.0, c.dim);
                f.gap(7.0);
                f.text(tr("AI limits"), 12.5, 400, c.dim);
            } else if cfg.detail == Detail::Accounts && !cfg.numbers {
                f.gap(12.0);
                return;
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(8.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            f.gap(5.0);
            f.text(tr("today"), 12.5, 400, c.dim);
            f.gap(9.0);
            for i in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i > 0 { 3.0 } else { 0.0 });
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(3.0);
            }
            f.gap(5.0);
            f.text(&span(st.screen.total(day)), 13.0, 600, c.text);
        }
        Island::Custom => {
            f.icon(g::BOLT, 14.0, c.dim);
            f.gap(8.0);
            match st.readings.iter().find(|r| r.ok) {
                Some(r) => {
                    f.text(&r.name, 12.5, 400, c.dim);
                    f.gap(6.0);
                    f.text(&format!("{}{}", r.value, if r.unit.is_empty() { String::new() } else { format!(" {}", r.unit) }), 13.0, 600, c.text);
                    let more = st.readings.iter().filter(|r| r.ok).count().saturating_sub(1);
                    if more > 0 {
                        f.gap(6.0);
                        f.text(&format!("+{more}"), 12.0, 400, c.faint);
                    }
                }
                None => f.text("Custom widgets", 12.5, 400, c.dim),
            }
        }
        Island::Batteries => {
            f.x = 0.0;
            let devices = st.device_batteries();
            if devices.is_empty() {
                f.add(H, |ui, r| ui.p.icon(g::BATTERY[0], r, 17.0, c.dim));
                return;
            }
            const PAD: f32 = 13.0;
            f.gap(PAD);
            for (i, d) in devices.iter().enumerate() {
                if i > 0 {
                    f.gap(12.0);
                }
                let col = if !d.live {
                    c.dim
                } else if d.percent.is_some_and(|p| p <= 15) && !d.charging {
                    c.bad
                } else {
                    c.text
                };
                f.add(16.0, |ui, r| ui.p.icon(device_battery_glyph(d), r, 16.0, col));
                let level = device_battery_text(d);
                if !level.is_empty() {
                    f.gap(4.0);
                    let w = f.sh.measure(&level, 13.0, 600, None).0.ceil();
                    f.add(w, |ui, r| ui.text(&level, r, 13.0, 600, col));
                }
                if d.charging {
                    f.gap(2.0);
                    f.add(11.0, |ui, r| ui.p.icon(g::BOLT, r, 11.0, c.accent));
                }
            }
            f.gap(PAD);
            return;
        }
        Island::Wallpaper => {
            f.x = 5.0;
            f.add(74.0, |ui, r| {
                let r = r.inset(0.0, 5.0);
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, r.h / 2.0, 1.0),
                    None => ui.p.fill(r, r.h / 2.0, c.track),
                }
            });
            f.gap(5.0);
            return;
        }
        _ => {}
    }
    f.gap(14.0);
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    let icon = st.cfg.bar.icon_size;
    f.gap(5.0);
    f.add(SLOT, |ui, r| {
        let a = r.center(36.0, 32.0);
        let draw = if !st.cfg.look.logo.is_empty() { st.icon(&format!("{}{}", crate::icons::FACE, st.cfg.look.logo)).map(|b| Drawn::Icon(b, 1.0)).unwrap_or(Drawn::Mark) } else { Drawn::Mark };
        ui.out.sprites.push(Sprite { key: START.into(), r: a.center(icon, icon), draw, magnify: true });
        let s = ui.spot(a, tr("Start"), 11.0, Act::Toggle(What::Start));
        s.alt = Act::Open(What::Menu(Menu::System));
        s.pic = Some(START.into());
    });
    let tasks = st.tasks_on(ctx.monitor);
    let n = tasks.len().min(ctx.apps);
    for t in &tasks[..n] {
        f.add(SLOT, |ui, r| {
            let name = st.app_name(&t.id);
            let on = t.windows.contains(&st.active);
            let alert = st.alert(t);
            let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows")) };
            let s = ui.spot(r.center(38.0, 34.0), &format!("{name}{open}"), 11.0, Act::App(t.id.clone()));
            s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
            s.tip = st.cfg.bar.labels.then(|| name.clone());
            s.drag = Some(t.id.clone());
            s.pic = s.drag.clone();
            let icon = rect(r.cx() - icon / 2.0, r.cy() - icon / 2.0 - 1.0, icon, icon);
            let key = st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id);
            let draw = match ui.st.icon(key) {
                Some(b) => Drawn::Icon(b, 1.0),
                None => Drawn::Letter(name),
            };
            ui.out.sprites.push(Sprite { key: t.id.clone(), r: icon, draw, magnify: true });
            if !t.windows.is_empty() {
                let w = if on {
                    16.0
                } else if t.windows.len() > 1 {
                    9.0
                } else {
                    4.0
                };
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.faint
                };
                ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: rect(r.cx() - w / 2.0, r.bottom() - 6.0, w, 3.4), draw: Drawn::Dot(col), magnify: false });
            }
        });
    }
    if n < tasks.len() {
        f.add(SLOT, |ui, r| {
            let alert = tasks[n..].iter().any(|t| st.alert(t));
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.spot(r.center(36.0, 32.0), tr("More apps"), 11.0, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
    f.gap(5.0);
}

/// What an agent is up to.
pub fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Question => tr("Waiting for your answer"),
        Phase::Approval => tr("Waiting for your permission"),
        Phase::Failed => tr("Stopped by an error"),
        Phase::Done => tr("Finished"),
        Phase::Working | Phase::Idle => tr("At work"),
    }
}
pub fn greeting(st: &State) -> String {
    let hello = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    };
    let name = if st.cfg.general.name.is_empty() { st.user.split(' ').next().unwrap_or("") } else { &st.cfg.general.name };
    if name.is_empty() {
        hello.into()
    } else {
        format!("{hello}, {name}")
    }
}
/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.cover
        .as_ref()
        .and_then(|c| c.2)
        .filter(|_| st.cfg.look.album_colour)
        .or_else(|| st.track.as_ref().is_some_and(|t| smooth_platform::media::is_spotify(&t.app)).then_some(smooth_core::color::rgb(0x1DB954)))
        .unwrap_or(st.pal.accent)
}

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(SHOT_GAP, (PILL_H - SHOT_H) / 2.0, w, SHOT_H))
}

/// Stable text width for the current song's pill. When lyrics are loaded, fits the
/// longest lines (up to a screen-proportional ceiling) so lines are not cut off at
/// 210 px and the pill does not resize from line to line.
fn media_text_width(st: &State, sh: &Shared, title: &str, artist: &str, screen_w: f32) -> f32 {
    let mut w = sh.measure(title, 13.0, 600, None).0;
    let max_w = (screen_w * 0.28).clamp(210.0, 380.0);
    let min_w = if st.track.as_ref().is_some_and(|t| t.can_shuffle || t.can_repeat) { 130.0 } else { 60.0 };
    if st.cfg.home.lyrics {
        if let Some((k, l)) = &st.lyrics {
            if *k == smooth_core::lyrics::key(artist, title) {
                w = w.max(sh.measure(artist, 11.5, 400, None).0);
                if !l.lines.is_empty() {
                    // Measure the 3 longest lines by byte length to catch the widest rendered line cheaply.
                    let mut top: [&str; 3] = [""; 3];
                    for (_, line) in &l.lines {
                        if let Some(min_idx) = top.iter().enumerate().min_by_key(|(_, s)| s.len()).map(|(i, _)| i) {
                            if line.len() > top[min_idx].len() {
                                top[min_idx] = line.as_str();
                            }
                        }
                    }
                    for line in top.into_iter().filter(|s| !s.is_empty()) {
                        w = w.max(sh.measure(line, 11.5, 400, None).0);
                    }
                } else if !l.plain.trim().is_empty() {
                    w = w.max(sh.measure(l.plain.trim(), 11.5, 400, None).0);
                }
                return (w.ceil() + 2.0).clamp(min_w, max_w);
            }
        }
    }
    let second = st.lyric().unwrap_or(artist);
    w = w.max(sh.measure(second, 11.5, 400, None).0);
    (w.ceil() + 2.0).clamp(min_w, 210.0)
}

fn download_eta(d: &smooth_platform::downloads::Download) -> String {
    d.eta.map_or_else(|| "--:--".into(), |s| format!("≈ {}", countdown(s)))
}

pub(super) fn download_labels(d: &smooth_platform::downloads::Download) -> (&str, String, String) {
    let title = if d.name.is_empty() { d.source } else { &d.name };
    let detail = format!("{}  ·  {}", d.source, download_eta(d));
    let value = d.percent.map_or_else(|| "…".into(), |n| format!("{}%", n.round() as u32));
    (title, detail, value)
}

pub(super) fn launcher_action(st: &State, source: &str) -> Act {
    if source == "Steam" {
        return Act::Steam;
    }
    st.wins.iter().find(|w| smooth_platform::downloads::launcher(&w.exe) == Some(source)).map_or(Act::Toggle(What::Home), |w| Act::Window(w.hwnd))
}

fn download_icon(ui: &Ui, source: &str, r: Rect, col: Color) {
    let st = ui.st;
    let key = st.wins.iter().map(|w| w.exe.as_str()).chain(st.apps.iter().map(|a| a.target.as_str())).find(|p| smooth_platform::downloads::launcher(p) == Some(source));
    if let Some(image) = key.and_then(|k| st.icon(k)) {
        ui.p.image(&image, r, 4.0, 1.0);
    } else {
        ui.p.icon(g::DOWNLOAD, r, 13.0, col);
    }
}

fn pill(f: &mut Flow, st: &State, screen_w: f32) {
    let c = f.c;
    match st.pill() {
        Pill::Download => {
            let Some(d) = st.downloads.first() else { return };
            let (title, detail, value) = download_labels(d);
            let frac = d.percent.map_or(0.0, |n| (n / 100.0).clamp(0.0, 1.0) as f32);
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 13.0, 2.5, frac, c.accent, c.track);
                download_icon(ui, d.source, r.center(18.0, 18.0), c.accent);
            });
            f.gap(10.0);
            let width = f.sh.measure(title, 13.0, 600, None).0.clamp(136.0, 200.0).max(f.sh.measure(&detail, 11.5, 400, None).0).ceil() + 2.0;
            f.add(width, |ui, r| {
                ui.text(title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(&detail, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(8.0);
            f.sized(&value, "100%", 13.5, 600, c.accent);
            f.add(0.0, |ui, _| {
                let a = ui.p.area();
                let line = rect(50.0, a.bottom() - 6.0, (a.w - 78.0).max(1.0), 2.5);
                ui.p.fill(line, 1.25, c.track);
                if frac > 0.0 {
                    ui.p.fill(rect(line.x, line.y, line.w * frac, line.h), 1.25, c.accent);
                }
            });
            if st.downloads.len() > 1 {
                f.text(&format!(" +{}", st.downloads.len() - 1), 11.5, 500, c.dim);
            }
            f.gap(14.0);
        }
        Pill::Idle => {
            f.gap(18.0);
            f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent));
            f.gap(9.0);
            f.text(&greeting(st), 13.5, 600, c.text);
            f.gap(20.0);
        }
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.gap(11.0);
            f.add(26.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0, 26.0)),
                None => ui.p.icon(g::CODE, r, 16.0, c.dim),
            });
            f.gap(10.0);
            let n = list.len() as u64;
            let title = match n {
                1 => a.title.clone(),
                _ if waits => plural(n, "agent waits for you", "agents wait for you"),
                _ => plural(n, "agent at work", "agents at work"),
            };
            let w = f.sh.measure(&title, 13.0, 600, None).0.ceil() + 2.0;
            f.add(w.clamp(60.0, 230.0), |ui, r| {
                if n > 1 {
                    return ui.text(&title, r, 13.0, 600, if waits { c.warn } else { c.text });
                }
                ui.text(&title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(doing(a.phase), rect(r.x, 23.0, r.w, 16.0), 11.5, 400, if waits { c.warn } else { c.dim });
            });
            f.gap(18.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                match &st.cover {
                    Some(k) => ui.p.image(&k.1, r, 9.0, 1.0),
                    None => ui.picture(&IconRef::App(t.app.clone()), r),
                }
            });
            f.gap(10.0);
            let shown = media_text_width(st, f.sh, &t.title, &t.artist, screen_w);
            let alpha = st.pill_btn_alpha.clamp(0.0, 1.0);
            let content_x = 8.0 + 30.0 + 10.0;
            let cover_right = 8.0 + 30.0;
            let avail = shown + 14.0 + 26.0 + 16.0;
            let pill_right = content_x + avail;
            let clip_r = rect(cover_right + 2.0, 2.0, pill_right - cover_right - 6.0, f.h - 4.0);
            let travel = f.h;
            let text_off = -alpha * travel;
            f.add(shown, |ui, r| {
                if alpha < 0.99 {
                    let full = ui.p.measure(&t.title, 13.0, 600);
                    let second = st.lyric().unwrap_or(&t.artist);
                    let (title, artist) = if second.is_empty() { (r.offset(0.0, text_off), None) } else { (rect(r.x, 6.0 + text_off, r.w, 18.0), Some(rect(r.x, 23.0 + text_off, r.w, 16.0))) };
                    let style = Ui::style(13.0, 600, c.text, Align::Left);
                    if full > r.w && st.cfg.look.marquee && st.look.animations && alpha < 0.05 {
                        ui.out.marquee = Some((title, t.title.clone(), style));
                    } else {
                        ui.p.clip(clip_r);
                        ui.p.text(&t.title, title, style);
                        ui.p.unclip();
                    }
                    if let Some(a) = artist {
                        ui.p.clip(clip_r);
                        let sub = if st.lyric().is_some() { c.accent } else { c.dim };
                        ui.text(second, a, 11.5, 400, sub);
                        ui.p.unclip();
                    }
                }
            });
            f.gap(14.0);
            f.add(26.0, |ui, r| {
                let wave_a = (1.0 - alpha * 1.6).clamp(0.0, 1.0);
                if wave_a > 0.01 {
                    ui.out.wave = Some((r.center(26.0, 20.0), music_color(st).alpha(wave_a)));
                }
                if alpha > 0.01 || st.pill_hover {
                    use smooth_platform::media::{Cmd, Repeat};
                    let tint = music_color(st);
                    let (gl, l) = if t.playing { (g::PAUSE, tr("Pause")) } else { (g::PLAY, tr("Play")) };
                    let mut items: Vec<(char, &str, Cmd, Color, bool)> = Vec::with_capacity(5);
                    if t.can_shuffle {
                        items.push((g::SHUFFLE, "Shuffle", Cmd::Shuffle, if t.shuffle { tint } else { c.dim }, false));
                    }
                    items.push((g::PREV, tr("Previous"), Cmd::Prev, c.text, false));
                    items.push((gl, l, Cmd::Toggle, c.text, true));
                    items.push((g::NEXT, tr("Next"), Cmd::Next, c.text, false));
                    if t.can_repeat {
                        let rg = if t.repeat == Repeat::One { g::REPEAT_ONE } else { g::REPEAT };
                        let rl = if t.repeat == Repeat::One { "Repeat one" } else { "Repeat" };
                        let rc = if t.repeat != Repeat::Off { tint } else { c.dim };
                        items.push((rg, rl, Cmd::Repeat, rc, false));
                    }
                    // Edge-to-edge buttons slide up from below inside the pill clip so shifting
                    // between them glides the hover highlight without flickering.
                    let btn_w = 34.0;
                    let btn_h = 32.0;
                    let ctrl_w = btn_w * items.len() as f32;
                    let x0 = (cover_right + (pill_right - cover_right - ctrl_w) / 2.0).round();
                    let y_rest = (r.h - btn_h) / 2.0;
                    let btn_off = (1.0 - alpha) * travel;
                    let ink = if c.dark { smooth_core::color::rgb(0x111114) } else { smooth_core::color::Color::WHITE };
                    ui.p.clip(clip_r);
                    for (idx, (glyph, label, cmd, col, is_play)) in items.into_iter().enumerate() {
                        let bx = x0 + idx as f32 * btn_w;
                        let br = rect(bx, y_rest + btn_off, btn_w, btn_h);
                        if is_play {
                            ui.p.circle(br.cx(), br.cy(), 15.0, col);
                            ui.p.icon(glyph, br, 13.5, ink);
                        } else {
                            let size = if matches!(cmd, Cmd::Shuffle | Cmd::Repeat) { 13.5 } else { 14.0 };
                            ui.p.icon(glyph, br, size, col);
                        }
                        if st.pill_hover {
                            ui.spot(rect(bx, y_rest, btn_w, btn_h), label, btn_h / 2.0, Act::Media(cmd));
                        }
                    }
                    ui.p.unclip();
                }
            });
            f.gap(16.0);
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            f.gap(10.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / t.total.max(1) as f32, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(10.0);
            f.sized(&countdown(left.ceil() as i64), &countdown(t.total), 15.0, 600, c.text);
            f.gap(8.0);
            f.text(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                },
                12.5,
                400,
                c.dim,
            );
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r, gl, l, Act::TimerPause);
            });
            f.gap(8.0);
        }
        Pill::Toast => {
            let Some(Toast { note: n, .. }) = &st.toast else { return };
            f.gap(16.0);
            f.add(32.0, |ui, r| match smooth_core::color::Color::parse(&n.body) {
                _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(34.0, 34.0)),
                Some(picked) => ui.p.fill(r.center(30.0, 30.0), 9.0, picked),
                None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(26.0, 26.0)),
                None => ui.p.icon(g::BELL, r, 20.0, c.dim),
            });
            f.gap(13.0);
            let body = n.body.replace('\n', " · ");
            let w = f.sh.measure(&n.title, 13.5, 600, None).0.max(f.sh.measure(&body, 12.5, 400, None).0).clamp(150.0, 330.0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(r.x, 11.0, r.w, 20.0), 13.5, 600, c.text);
                ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, 31.0, r.w, 18.0), 12.5, 400, c.dim);
            });
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
            });
            f.gap(12.0);
        }
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(sub, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(sub, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            f.gap(18.0);
            f.icon(g::KEY, 14.0, c.dim);
            f.gap(9.0);
            f.text(&spaced(&k.digits), 16.0, 600, c.text);
            f.gap(10.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
            f.gap(18.0);
        }
        Pill::Volume => {
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            f.gap(16.0);
            f.icon(volume_glyph(st), 16.0, c.text);
            f.gap(12.0);
            f.add(130.0, |ui, r| {
                let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
                ui.p.fill(b, 3.0, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.accent);
            });
            f.gap(12.0);
            f.sized(&percent(v), "100%", 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Next(start, title) => {
            let min = (start - st.now + 59) / 60;
            f.gap(16.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(10.0);
            let w = f.sh.measure(&title, 13.0, 600, None).0.min(210.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&title, r, 13.0, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { tr("in {}").replace("{}", &format!("{min} {}", tr("min"))) } else { tr("now").to_string() }, 12.5, 400, c.dim);
            f.gap(18.0);
        }
    }
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&tr("Code from {}").replace("{}", &k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.p.fill(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_battery_island_includes_every_reading() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let ctx = Ctx { apps: 0, monitor: 0, w: 1280.0, h: 800.0 };
        let mut devices = vec![Peripheral { name: "Headphones".into(), kind: DeviceKind::Headset, percent: Some(30), live: true, ..Default::default() }];
        st.peripheral_batteries = Some(devices.clone());
        let (one, _) = size(&st, &sh, ctx, Island::Batteries);
        devices.push(Peripheral { name: "Mouse".into(), kind: DeviceKind::Mouse, percent: Some(93), ..Default::default() });
        st.peripheral_batteries = Some(devices);
        let label = detail(&st, Island::Batteries);
        assert!(label.contains("Headphones") && label.contains("Mouse"));
        assert!(size(&st, &sh, ctx, Island::Batteries).0 > one + 20.0);
        assert_ne!(device_battery_glyph(&st.device_batteries()[0]), device_battery_glyph(&st.device_batteries()[1]));
    }

    #[test]
    fn device_battery_text_prefers_level_text_and_keeps_detail_fallback() {
        use super::*;
        let xinput = Peripheral { name: "Xbox".into(), kind: DeviceKind::Gamepad, percent: Some(60), level: "Medium".into(), live: true, ..Default::default() };
        let empty = Peripheral { name: "Xbox".into(), kind: DeviceKind::Gamepad, percent: Some(5), level: "Empty".into(), live: true, ..Default::default() };
        let detail_only = Peripheral { name: "Earbuds".into(), kind: DeviceKind::Headset, detail: "L 40%, R 80%".into(), live: true, ..Default::default() };
        let numeric = Peripheral { name: "Mouse".into(), kind: DeviceKind::Mouse, percent: Some(93), live: true, ..Default::default() };
        assert_eq!(device_battery_text(&xinput), "Medium");
        assert_eq!(device_battery_text(&empty), "Empty");
        assert_eq!(device_battery_text(&detail_only), "L 40%, R 80%");
        assert_eq!(device_battery_text(&numeric), "93%");
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.peripheral_batteries = Some(vec![xinput, detail_only]);
        assert_eq!(detail(&st, Island::Batteries), "Xbox · Medium, Earbuds · L 40%, R 80%");
    }

    #[test]
    fn show_desktop_is_a_button_without_a_panel() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let st = State::new(Default::default(), look);
        assert!(matches!(whole(&st, Island::ShowDesktop), Some((_, Act::ShowDesktop))));
    }

    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }

    #[test]
    fn media_width_fits_song_lyrics_without_hover_shift() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.cfg.home.lyrics = true;
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let long_line = "This is a much longer lyric line that used to get truncated";
        st.lyrics = Some((smooth_core::lyrics::key("Artist", "Song"), smooth_core::lyrics::Lyrics { lines: vec![(0.0, "Short".into()), (4.0, long_line.into())], plain: String::new() }));
        let w_rest = media_text_width(&st, &sh, "Song", "Artist", 1920.0);
        st.pill_hover = true;
        let w_hover = media_text_width(&st, &sh, "Song", "Artist", 1920.0);
        assert_eq!(w_rest, w_hover);
        assert!(w_rest > 210.0 && w_rest <= 380.0);
        st.lyrics = None;
        assert!(media_text_width(&st, &sh, "Song", "Artist", 1920.0) < 210.0);
    }
}
