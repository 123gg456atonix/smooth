//! The pill's main panel: music, timer, things kept, the day.
use super::bar::{greeting, music_color};
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::date::{countdown, minutes, part, Part};
use smooth_core::i18n::{capital, pair, tr, weekday_short};
use smooth_core::stash::StashKind;
use smooth_core::{rect, Rect};

const W: f32 = 456.0;
const PAD: f32 = 18.0;
/// The list under the tabs, with three notifications in it, and with six.
const LIST: f32 = 186.0;
const LIST_MOST: f32 = 406.0;
/// Shorter than this a list is of no use.
const SHORT: f32 = 120.0;
/// A row in the list of the day, and how many of them show at once.
const EVENT: f32 = 40.0;
const EVENTS: usize = 4;

fn tabs(st: &State) -> Vec<Tab> {
    let h = &st.cfg.home;
    let dl = st.cfg.alerts.downloads && !st.downloads.is_empty();
    [(h.stash, Tab::Stash), (h.todo, Tab::Todo), (h.notifications, Tab::Notes), (dl, Tab::Downloads)].into_iter().filter(|t| t.0).map(|t| t.1).collect()
}
fn has_lyrics(st: &State) -> bool {
    st.cfg.pill.lyrics && st.music().is_some()
}
/// The tab on show; the chosen one may have been switched off.
fn tab(st: &State) -> Option<Tab> {
    // The words have their button where the song is.
    if st.tab == Tab::Lyrics && has_lyrics(st) {
        return Some(Tab::Lyrics);
    }
    let t = tabs(st);
    t.iter().copied().find(|x| *x == st.tab).or(t.first().copied())
}
fn weeks(st: &State) -> usize {
    if !st.month {
        return 1;
    }
    let (first, len) = st.month_of(st.day);
    let start = first.week_start(st.first_day());
    ((first.days() - start.days() + len) as usize).div_ceil(7)
}

/// What there is room for.
struct Parts {
    media: bool,
    timer: bool,
    /// How tall the list under the tabs is.
    list: Option<f32>,
    events: usize,
}
impl Parts {
    fn height(&self, st: &State, weeks: usize) -> f32 {
        let mut y = PAD + 50.0 + 12.0;
        if self.media {
            y += 116.0 + 10.0;
        }
        if self.timer {
            y += 52.0 + 10.0;
        }
        if let Some(list) = self.list {
            // A single list needs no switch above it.
            y += if tabs(st).len() > 1 { 36.0 + 10.0 } else { 0.0 } + list + 10.0;
        }
        let _ = weeks;
        y + PAD - 10.0
    }
}
/// The field for a new event is at the very end. To keep it in reach on a low screen the day shows fewer events and the
/// list gets shorter. What is above the calendar leaves only for the whole month, and is back when that is closed.
fn parts(st: &State, ctx: Ctx) -> Parts {
    let (h, room) = (&st.cfg.home, crate::layout::room(st, ctx));
    let mut p = Parts { media: h.media && st.track.is_some(), timer: h.timer, list: tab(st).map(|_| SHORT), events: 1 };
    let _ = h;
    let weeks = weeks(st);
    let more = ((room - p.height(st, weeks)) / EVENT).max(0.0) as usize;
    p.events = st.agenda(st.day).len().min(EVENTS).min(1 + more).max(1);
    let most = SHORT + room - p.height(st, weeks);
    // A longer list leaves the bar free, and a little air above the panel.
    let roomy = needs(st).min(LIST_MOST).min(most - crate::layout::strip(st) - 16.0);
    p.list = p.list.map(|_| most.min(LIST).max(roomy).max(SHORT));
    p
}
/// How tall the list has to be for all that waits there. The same for every tab, so that they stay where they are when
/// another one is chosen. What was copied is always a lot, and has a window of its own.
fn needs(st: &State) -> f32 {
    tabs(st).into_iter().map(|t| if t == Tab::Stash { 0.0 } else { tab_height(st, t) + if t == Tab::Todo { 42.0 } else { 34.0 } }).fold(0.0, f32::max)
}
/// Whether the whole month leaves no room for the lists.
pub fn crowded_out(st: &State, ctx: Ctx) -> bool {
    tab(st).is_some() && parts(st, ctx).list.is_none()
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    (W, parts(st, ctx).height(st, weeks(st)).min(ctx.h - 24.0))
}

pub fn player_size(st: &State) -> (f32, f32) {
    (W, PAD * 2.0 + 116.0 + if tab(st) == Some(Tab::Lyrics) { 10.0 + LIST } else { 0.0 })
}
pub fn draw_player(ui: &mut Ui) {
    let mut a = ui.p.area().inset(PAD, PAD);
    media(ui, a.cut_top(116.0));
    a.cut_top(10.0);
    if tab(ui.st) == Some(Tab::Lyrics) {
        match rows(ui.st, Tab::Lyrics) {
            0 => no_words(ui, a),
            n => ui.out.body = Some((a, n as f32 * row_height(Tab::Lyrics))),
        }
    }
}
fn no_words(ui: &mut Ui, list: Rect) {
    let st = ui.st;
    // Until there is an answer it only says whose words they are going to be.
    let title = if st.lyrics.is_some() { tr("No lyrics for this song") } else { st.track.as_ref().map_or("", |t| &t.title) };
    ui.empty(list, g::TEXT, title, tr("They come from lrc.red & lrclib.net"));
}

/// Draws a crisp theme-harmonized sun (with rays / horizon by solar phase) or moon (8 synodic phases) beside the greeting.
pub(super) fn draw_sky_icon(ui: &mut Ui, r: Rect, icon: smooth_core::sky::SkyIcon) {
    use smooth_core::sky::{MoonPhase, SkyIcon, SolarPhase};
    let c = ui.c;
    let dim = r.w.min(r.h);
    let (cx, cy, rad) = (r.cx(), r.cy(), dim * 0.38);
    match icon {
        SkyIcon::Sun(phase) => {
            let core = match phase {
                SolarPhase::Sunrise => c.warn.mix(c.bad, 0.35),
                SolarPhase::Morning => c.warn.mix(c.text, 0.12),
                SolarPhase::Noon => c.warn,
                SolarPhase::Afternoon => c.warn.mix(c.bad, 0.16),
                SolarPhase::Sunset => c.bad.mix(c.warn, 0.42),
            };
            if matches!(phase, SolarPhase::Sunrise | SolarPhase::Sunset) {
                // Warm low sun peeking over a crisp horizon line with short upper rays.
                let hy = cy + rad * 0.25;
                ui.p.circle(cx, hy, rad * 1.15, core.alpha(0.24));
                ui.p.clip(rect(r.x, r.y, r.w, hy - r.y));
                ui.p.circle(cx, hy + rad * 0.08, rad * 0.68, core);
                ui.p.unclip();
                ui.p.fill(rect(cx - rad * 1.12, hy, rad * 2.24, 1.6), 0.8, core.mix(c.text, 0.15));
                for deg in [-55.0_f32, -25.0, 0.0, 25.0, 55.0] {
                    let a = (deg - 90.0).to_radians();
                    let rx = cx + a.cos() * rad * 0.98;
                    let ry = hy + a.sin() * rad * 0.98;
                    ui.p.circle(rx, ry, (dim * 0.062).max(0.9), core);
                }
            } else {
                // Crisp full vector sun with rays + soft warm halo.
                ui.p.circle(cx, cy, rad * 1.22, core.alpha(0.24));
                ui.p.icon(g::SUN, r.center(dim * 1.05, dim * 1.05), dim * 0.95, core);
            }
        }
        SkyIcon::Moon(phase) => {
            let lit = c.text.mix(c.accent, 0.22);
            let dark = smooth_core::color::rgb(if c.dark { 0x161925 } else { 0x2a3142 });
            ui.p.circle(cx, cy, rad * 1.25, lit.alpha(if phase == MoonPhase::Full { 0.24 } else { 0.12 }));
            match phase {
                MoonPhase::New => {
                    ui.p.circle(cx, cy, rad, dark.alpha(0.85));
                    ui.p.stroke(rect(cx - rad, cy - rad, rad * 2.0, rad * 2.0), rad, 1.1, lit.alpha(0.55));
                    return;
                }
                MoonPhase::WaxingCrescent | MoonPhase::WaningCrescent => {
                    // Use crisp vector crescent glyph so small sizes never look like a dot.
                    ui.p.icon(g::MOON, r.center(dim, dim), dim * 0.85, lit);
                    return;
                }
                MoonPhase::FirstQuarter => {
                    ui.p.circle(cx, cy, rad, dark);
                    ui.p.clip(rect(cx, cy - rad, rad, rad * 2.0));
                    ui.p.circle(cx, cy, rad, lit);
                    ui.p.unclip();
                }
                MoonPhase::LastQuarter => {
                    ui.p.circle(cx, cy, rad, dark);
                    ui.p.clip(rect(cx - rad, cy - rad, rad, rad * 2.0));
                    ui.p.circle(cx, cy, rad, lit);
                    ui.p.unclip();
                }
                MoonPhase::WaxingGibbous => {
                    ui.p.circle(cx, cy, rad, lit);
                    ui.p.clip(rect(cx - rad, cy - rad, rad * 2.0, rad * 2.0));
                    ui.p.circle(cx - rad * 1.08, cy, rad * 0.92, dark);
                    ui.p.unclip();
                }
                MoonPhase::WaningGibbous => {
                    ui.p.circle(cx, cy, rad, lit);
                    ui.p.clip(rect(cx - rad, cy - rad, rad * 2.0, rad * 2.0));
                    ui.p.circle(cx + rad * 1.08, cy, rad * 0.92, dark);
                    ui.p.unclip();
                }
                MoonPhase::Full => {
                    ui.p.circle(cx, cy, rad, lit);
                    ui.p.circle(cx - rad * 0.28, cy - rad * 0.22, rad * 0.18, lit.mix(dark, 0.22));
                    ui.p.circle(cx + rad * 0.30, cy + rad * 0.18, rad * 0.14, lit.mix(dark, 0.18));
                    ui.p.circle(cx + rad * 0.10, cy - rad * 0.38, rad * 0.10, lit.mix(dark, 0.16));
                }
            }
            ui.p.stroke(rect(cx - rad, cy - rad, rad * 2.0, rad * 2.0), rad, 0.9, lit.alpha(0.42));
        }
    }
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let parts = parts(st, ui.ctx);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(50.0);
    a.cut_top(12.0);
    let set = head.cut_right(36.0);
    ui.icon_button(set.center(34.0, 34.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    if st.cfg.home.mail {
        let mail_btn = head.cut_right(34.0).center(34.0, 34.0);
        ui.icon_button(mail_btn, '\u{E715}', tr("Mail"), Act::MailOpen);
        if st.mail.unread_count() > 0 {
            ui.p.circle(mail_btn.right() - 7.0, mail_btn.y + 8.0, 4.0, c.accent);
        }
    }
    if let Some(r) = st.update.newer() {
        let b = head.cut_right(36.0).center(30.0, 30.0);
        ui.chosen(b, 15.0, 0.18);
        ui.p.icon(g::DOWNLOAD, b, 14.0, c.accent);
        ui.spot(b, &tr("Update to {}").replace("{}", &r.version.to_string()), 15.0, Act::Open(What::Update));
        head.cut_right(8.0);
    }
    let time = st.clock(minutes(st.now));
    let w = ui.p.measure(&time, 30.0, 600) + 6.0;
    ui.right(&time, head.cut_right(w), 30.0, 600, c.text);
    head.cut_right(10.0);
    let greet_r = rect(head.x, head.y + 2.0, head.w, 26.0);
    draw_sky_icon(ui, rect(greet_r.x, greet_r.y + 3.0, 20.0, 20.0), smooth_core::sky::icon_for(st.now));
    ui.text(&greeting(st), rect(greet_r.x + 26.0, greet_r.y, (greet_r.w - 26.0).max(0.0), greet_r.h), 19.0, 600, c.text);
    let mut date = capital(&st.long_date(st.today()));
    if let Some(d) = st.second(st.today()) {
        date += &format!(" · {}", d.full);
    }
    ui.text(&date, rect(head.x, head.y + 28.0, head.w, 18.0), 12.5, 400, c.dim);

    if parts.media {
        media(ui, a.cut_top(116.0));
        a.cut_top(10.0);
    }
    if parts.timer {
        timer(ui, a.cut_top(52.0));
        a.cut_top(10.0);
    }
    if let (Some(on), Some(height)) = (tab(st), parts.list) {
        if tabs(st).len() > 1 {
            let items: Vec<_> = tabs(st)
                .into_iter()
                .map(|t| {
                    let (name, n) = match t {
                        Tab::Stash => (tr("Stash"), 0),
                        Tab::Todo => (tr("To do"), st.todos.iter().filter(|t| !t.done).count()),
                        Tab::Notes => (tr("Notifications"), st.unread()),
                        Tab::Downloads => (tr("Downloads"), st.downloads.len()),
                        Tab::Lyrics => (tr("Lyrics"), 0),
                    };
                    (if n > 0 { format!("{name}  {n}") } else { name.to_string() }, t == on, Act::Tab(t))
                })
                .collect();
            ui.segments(a.cut_top(36.0), &items);
            a.cut_top(10.0);
        }
        let mut list = a.cut_top(height);
        a.cut_top(10.0);
        if on == Tab::Todo {
            ui.field(list.cut_bottom(36.0), Field::Todo, tr("Add a to-do"), Some(g::ADD), 13.0);
            list.cut_bottom(6.0);
        }
        let rows = rows(st, on);
        // Keep actions outside the scrolling body, even with a long clipboard history.
        if rows > 0 && matches!(on, Tab::Stash | Tab::Notes) {
            let footer = list.cut_bottom(28.0);
            list.cut_bottom(6.0);
            let clear = tr("Clear everything");
            if on == Tab::Stash {
                let can_clear = st.stash.items.iter().any(|i| !i.pinned);
                let buttons = footer.columns(if can_clear { 2 } else { 1 }, 8.0);
                ui.button(buttons[0], None, tr("Show everything"), Kind::Quiet, Act::Open(What::Clips));
                if can_clear {
                    ui.button(buttons[1], Some(g::DELETE), clear, Kind::Normal, Act::StashClear);
                }
            } else {
                ui.button(footer.center(206.0, footer.h), Some(g::DELETE), clear, Kind::Normal, Act::NotesClear);
            }
        }
        if rows == 0 {
            match on {
                Tab::Stash => ui.empty(list, g::STASH, tr("Nothing here yet"), tr("What you copy waits here for you")),
                Tab::Todo => ui.empty(list, g::TODO, tr("All done"), tr("Write down what you must not forget")),
                Tab::Notes if st.notes_denied => {
                    ui.empty(rect(list.x, list.y, list.w, list.h - 40.0), g::BELL, tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"));
                    let b = rect(list.cx() - 80.0, list.bottom() - 44.0, 160.0, 32.0);
                    ui.button(b, None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
                }
                Tab::Notes => ui.empty(list, g::BELL, tr("No notifications"), tr("Enjoy the quiet")),
                Tab::Downloads => ui.empty(list, g::DOWNLOAD, tr("No active downloads"), tr("Steam and browser downloads appear here")),
                Tab::Lyrics => no_words(ui, list),
            }
        } else {
            ui.out.body = Some((list, tab_height(st, on)));
        }
    }
}

/// How many weeks the calendar of the clock shows when expanded: always six so the panel height stays fixed.
const WEEKS: usize = 6;
const CAL_HEAD: f32 = 44.0;
const CAL_STATUS: f32 = 76.0;
const CAL_PAD: f32 = 12.0;

fn month_weeks(st: &State) -> usize {
    if st.month {
        WEEKS
    } else {
        1
    }
}
fn shows_cal_status(st: &State, ctx: Ctx) -> bool {
    !st.month || crate::layout::room(st, ctx) >= 620.0
}
fn month_events(st: &State, ctx: Ctx) -> (usize, f32) {
    let w = month_weeks(st);
    let status_h = if shows_cal_status(st, ctx) { CAL_STATUS + 10.0 } else { 0.0 };
    let cal_h = CAL_PAD * 2.0 + 30.0 + 22.0 + w as f32 * 40.0;
    let agenda_overhead = if st.month { 10.0 + 8.0 + 40.0 } else { 0.0 };
    let rest = PAD * 2.0 + CAL_HEAD + 10.0 + status_h + cal_h + agenda_overhead;
    if !st.month {
        return (0, rest);
    }
    let most = ((crate::layout::room(st, ctx) - rest) / EVENT).max(1.0) as usize;
    let n = st.agenda(st.day).len().clamp(1, EVENTS).min(most);
    (n, rest + n as f32 * EVENT)
}
pub fn month_size(st: &State, ctx: Ctx) -> (f32, f32) {
    (384.0, month_events(st, ctx).1.min(crate::layout::room(st, ctx)))
}
/// The Refract-style clock calendar panel: date header with Mail / Settings / DND icons, status card,
/// and a collapsible week-strip ↔ full-month calendar card.
pub fn month(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let today = st.today();
    let ev_count = st.agenda(st.day).len();
    let unread_notes = st.unread();
    let dnd = st.cfg.alerts.do_not_disturb;

    // Header: "Wednesday, December 23" / subtitle + [Mail] [Settings] [Moon]
    let mut head = a.cut_top(CAL_HEAD);
    a.cut_top(10.0);
    let dnd_r = head.cut_right(32.0).center(30.0, 30.0);
    if dnd {
        ui.p.fill(dnd_r, 15.0, c.accent.alpha(0.22));
    }
    ui.icon_button(
        dnd_r,
        g::MOON,
        tr("Do not disturb"),
        Act::Set(std::rc::Rc::new(|cfg: &mut smooth_core::config::Config| cfg.alerts.do_not_disturb ^= true)),
    )
    .role = Role::Toggle(dnd);
    head.cut_right(2.0);
    ui.icon_button(head.cut_right(32.0).center(30.0, 30.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    if st.cfg.home.mail {
        head.cut_right(2.0);
        let mail_btn = head.cut_right(32.0).center(30.0, 30.0);
        ui.icon_button(mail_btn, '\u{E715}', tr("Mail"), Act::MailOpen);
        if st.mail.unread_count() > 0 {
            ui.p.circle(mail_btn.right() - 6.0, mail_btn.y + 7.0, 3.8, c.accent);
        }
    }
    head.cut_right(6.0);
    let date_title = capital(&st.long_date(st.day));
    ui.text(&date_title, head.cut_top(23.0), 16.5, 700, c.text);
    let sub = if ev_count > 0 {
        format!("{ev_count} {}", if ev_count == 1 { tr("event") } else { tr("events") })
    } else if unread_notes > 0 && st.day == today {
        format!("{unread_notes} {}", tr("unread"))
    } else {
        tr("Nothing new").to_string()
    };
    ui.text(&sub, head.cut_top(18.0), 12.0, 400, c.dim);

    // Status card: green checkmark halo + "You're all caught up" (matches screenshot)
    if shows_cal_status(st, ui.ctx) {
        let card = a.cut_top(CAL_STATUS);
        a.cut_top(10.0);
        ui.card(card);
        if ev_count == 0 {
            let mid = card.center(card.w - 24.0, 50.0);
            let cx = mid.cx();
            ui.p.circle(cx, mid.y + 15.0, 14.5, c.good.alpha(0.18));
            ui.p.circle(cx, mid.y + 15.0, 11.5, c.good);
            ui.p.icon(g::CHECK, rect(cx - 10.0, mid.y + 5.0, 20.0, 20.0), 11.5, smooth_core::color::Color::WHITE);
            ui.center(tr("You're all caught up"), rect(mid.x, mid.y + 33.0, mid.w, 18.0), 12.5, 500, c.dim);
        } else {
            let (start, end, title, _, _, _) = &st.agenda(st.day)[0];
            let mut inner = card.inset(14.0, 12.0);
            let accent = inner.cut_left(4.0).inset(0.0, 6.0);
            ui.p.fill(accent, 2.0, c.accent);
            inner.cut_left(10.0);
            ui.text(title, inner.cut_top(20.0), 13.5, 600, c.text);
            let detail = if *end - *start >= 86_340 {
                tr("All day").to_string()
            } else {
                st.clock(minutes(*start))
            };
            let extra = if ev_count > 1 { format!(" · +{} {}", ev_count - 1, tr("more")) } else { String::new() };
            ui.text(&format!("{detail}{extra}"), inner.cut_top(18.0), 12.0, 400, c.dim);
        }
    }

    // Collapsible calendar card (week strip by default, full month when expanded)
    let w_count = month_weeks(st);
    let whole = st.month;
    let cal_h = CAL_PAD * 2.0 + 30.0 + 22.0 + w_count as f32 * 40.0;
    let cal_card = a.cut_top(cal_h);
    ui.card(cal_card);
    let mut ca = cal_card.inset(CAL_PAD, CAL_PAD);
    ui.out.leaves = Some(rect(ca.x, ca.y, ca.w, 30.0 + 22.0 + w_count as f32 * 40.0));

    let mut ch = ca.cut_top(30.0);
    let expand_glyph = if whole { '\u{E73F}' } else { '\u{E740}' };
    ui.icon_button(ch.cut_right(26.0).center(26.0, 26.0), expand_glyph, tr("Whole month"), Act::Month).role = Role::Toggle(whole);
    ch.cut_right(2.0);
    ui.icon_button(ch.cut_right(26.0).center(26.0, 26.0), if whole { g::UP } else { g::DOWN }, tr("Whole month"), Act::Month).role = Role::Toggle(whole);
    ch.cut_right(2.0);
    let step = |n: i64| Act::Day(st.leaf(n, whole));
    ui.icon_button(ch.cut_right(26.0).center(26.0, 26.0), g::RIGHT, tr("Later"), step(1));
    ui.icon_button(ch.cut_right(26.0).center(26.0, 26.0), g::LEFT, tr("Earlier"), step(-1));
    if st.day != today {
        ui.button(ch.cut_right(58.0).inset(2.0, 2.0), None, tr("Today"), Kind::Normal, Act::Day(today));
    }
    let title = st.month_year(st.day);
    let tw = (ui.p.measure(&title, 13.5, 600) + 6.0).min(ch.w);
    let t_rect = ch.cut_left(tw);
    ui.text(&title, t_rect, 13.5, 600, c.text);
    ui.spot(t_rect.inset(-2.0, 2.0), tr("Whole month"), 8.0, Act::Month).role = Role::Toggle(whole);

    let (from, len) = st.month_of(st.day);
    let first = if whole { from } else { st.day }.week_start(st.first_day());
    let names = ca.cut_top(22.0).columns(7, 4.0);
    for (i, r) in names.into_iter().enumerate() {
        let wd = weekday_short(first.add(i as i64).weekday()).trim_end_matches('.');
        let initial: String = wd.chars().take(1).collect();
        ui.center(if whole { wd } else { &initial }, r, 11.0, 600, c.faint);
    }
    for week in 0..w_count {
        for (i, r) in ca.cut_top(40.0).inset(0.0, 1.0).columns(7, 4.0).into_iter().enumerate() {
            let d = first.add((week * 7 + i) as i64);
            let on = d == st.day;
            let q = r.center(34.0, 34.0);
            if on {
                ui.p.fill(q, 10.0, if d == today { c.track } else { c.accent });
                if d == today {
                    ui.p.stroke(q, 10.0, 1.0, c.text.alpha(0.18));
                }
            } else if d == today {
                ui.p.stroke(q, 10.0, 1.4, c.accent);
            }
            let col = if on {
                if d == today { c.text } else { c.on_accent }
            } else if whole && !(0..len).contains(&(d.days() - from.days())) {
                c.faint
            } else {
                c.dim
            };
            ui.center(&st.day_number(d), rect(q.x, q.y - 1.0, q.w, q.h - 2.0), 13.0, 600, col);
            let n = st.count(d, 3);
            for k in 0..n {
                ui.p.circle(q.cx() + (k as f32 - (n as f32 - 1.0) / 2.0) * 5.0, q.bottom() - 5.5, 1.6, if on { c.text } else { c.accent });
            }
            let spot = ui.spot(q, &st.long_date(d), 10.0, Act::Day(d));
            spot.role = Role::Radio(on);
        }
    }

    // Agenda list + quick-add input when expanded into the full month view.
    if whole {
        a.cut_top(10.0);
        let events = month_events(st, ui.ctx).0;
        let list = a.cut_top(events as f32 * EVENT);
        match st.agenda(st.day).len() {
            0 => ui.text(tr("Nothing planned"), list.inset(4.0, 0.0), 13.0, 400, c.dim),
            n => ui.out.day = Some((list, n as f32 * EVENT)),
        }
        a.cut_top(8.0);
        let hint = if st.day == today { tr("Add to today: lunch 13:00") } else { tr("Add to this day: lunch 13:00") };
        ui.field(a.cut_top(40.0), Field::Agenda, hint, Some(g::ADD), 13.0);
    }
}

fn player_target(st: &State, source: &str) -> Option<Act> {
    if source.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    if let Some(id) = smooth_core::tasks::media_owner(source, windows) {
        return Some(Act::App(id.to_owned()));
    }
    let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
    let idx = smooth_core::tasks::media_app(source, &apps)?;
    Some(Act::Launch(st.apps[idx].id.clone()))
}

/// The name of a program that plays. Some go by a file, others by a number.
pub fn player_name(st: &State, source: &str) -> String {
    match player_target(st, source) {
        Some(Act::App(id) | Act::Launch(id)) => st.app_name(&id),
        _ => st.app_name(source),
    }
}

fn media(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    let tint = music_color(st);
    let open = player_target(st, &t.app).map(|act| match act {
        Act::App(id) => Act::Playing(id),
        other => other,
    });
    ui.wash(r, 18.0, tint, 0.07);
    let mut a = r.inset(12.0, 12.0);
    let cover = a.cut_left(92.0);
    match &st.cover {
        Some(k) => ui.p.image(&k.1, cover, 13.0, 1.0),
        None => {
            ui.plate(cover, 13.0, c.track);
            ui.picture(&IconRef::App(t.app.clone()), cover.center(44.0, 44.0));
        }
    }
    if let Some(act) = &open {
        let s = ui.spot(cover, tr("Open"), 13.0, act.clone());
        s.detail = t.title.clone();
    }
    a.cut_left(14.0);
    let mut top = a.cut_top(40.0);
    if t.sources > 1 {
        use smooth_platform::media::Cmd;
        // With a dot for each, one goes straight to the right one. A long row of them says nothing.
        let dots = if t.sources <= 5 { t.sources } else { 0 };
        let b = top.cut_right((dots as f32 * 13.0).max(30.0));
        ui.icon_button(rect(b.cx() - 14.0, b.y - 3.0, 28.0, 28.0), g::CAST, tr("Another player"), Act::Media(Cmd::Source(t.source.map_or(0, |i| (i + 1) % t.sources))));
        for i in 0..dots {
            let r = rect(b.cx() + (i as f32 - dots as f32 / 2.0) * 13.0, b.y + 25.0, 13.0, 15.0);
            let on = t.source == Some(i);
            ui.p.circle(r.cx(), r.cy(), if on { 3.0 } else { 2.5 }, if on { c.text } else { c.faint });
            let who = st.players.get(i).filter(|_| st.players.len() == t.sources).map(|p| player_name(st, &p.app));
            let s = ui.spot(r, who.as_deref().unwrap_or(tr("Another player")), 6.5, Act::Media(Cmd::Source(i)));
            s.role = Role::Toggle(on);
            s.tip = who;
        }
        top.cut_right(6.0);
    }
    if has_lyrics(st) {
        let on = tab(st) == Some(Tab::Lyrics);
        let b = top.cut_right(34.0);
        let b = rect(b.x, b.y - 3.0, 28.0, 28.0);
        if on {
            ui.p.fill(b, 14.0, tint.alpha(0.3));
        }
        let back = tabs(st).first().copied().unwrap_or_default();
        ui.icon_button(b, g::TEXT, tr("Lyrics"), Act::Tab(if on { back } else { Tab::Lyrics })).role = Role::Toggle(on);
    }
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    ui.text(&t.title, rect(top.x, top.y, top.w, 21.0), 14.5, 600, c.text);
    ui.text(artist, rect(top.x, top.y + 20.0, top.w, 18.0), 12.5, 400, c.dim);
    if let Some(act) = open {
        let tw = ui.p.measure(&t.title, 14.5, 600).max(ui.p.measure(artist, 12.5, 400));
        let hit = rect(top.x - 4.0, top.y, (tw + 8.0).min(top.w + 4.0), top.h);
        let s = ui.spot(hit, tr("Open"), 8.0, act);
        s.detail = t.title.clone();
    }
    let mut keys = a.cut_bottom(32.0);
    let now = t.now();
    if t.duration > 0.0 {
        // A song runs from left to right in every language.
        let mut ends = [now, t.duration].map(|s| countdown(s as i64));
        let w = ui.p.measure(&ends[1], 11.5, 400) + 10.0;
        if st.rtl {
            ends.reverse();
        }
        let mut row = rect(a.x, a.y + 3.0, a.w, 14.0);
        ui.text(&ends[0], row.cut_left(w), 11.5, 400, c.dim);
        ui.right(&ends[1], row.cut_right(w), 11.5, 400, c.dim);
        let line = row;
        let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
        let v = (now / t.duration) as f32;
        ui.p.fill(bar, 2.0, c.track);
        ui.p.fill(ui.fixed(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), bar), 2.0, tint);
        if t.can_seek {
            ui.p.circle(ui.fixed(rect(bar.x + bar.w * v, bar.y, 0.0, 4.0), bar).x, bar.cy(), 5.0, tint.mix(c.text, 0.3));
            let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
            s.role = Role::Slider;
            s.glow = None;
            s.value = v;
        }
    }
    use smooth_platform::media::Cmd;
    transport_keys(ui, keys.cut_left(128.0), t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
    keys.cut_left(18.0);
    loudness(ui, keys, &t.app);
}

/// The volume of the program that plays, not of the computer.
fn loudness(ui: &mut Ui, mut r: Rect, source: &str) {
    let (st, c) = (ui.st, ui.c);
    let app = st.apps.iter().find(|a| a.id.eq_ignore_ascii_case(source));
    let windows = st.wins.iter().flat_map(|w| [w.aumid.as_str(), st.owner.get(&w.hwnd).map_or("", String::as_str)].map(|id| (id, w.exe.as_str())));
    let programs = windows.chain(app.map(|a| (a.id.as_str(), a.target.as_str())));
    let mixer = &st.sound.sessions;
    let found = smooth_core::tasks::media_audio(source, mixer.iter().map(|s| s.exe.as_str()), programs, app.map_or("", |a| a.place.trim_end_matches('\\')));
    let Some(s) = found.and_then(|exe| mixer.iter().find(|s| s.exe == exe)) else { return };
    let (name, v) = (player_name(st, source), if s.muted { 0.0 } else { s.volume.clamp(0.0, 1.0) });
    let icon = ui.icon_button(
        r.cut_left(28.0).center(28.0, 28.0),
        if s.muted { g::MUTE } else { super::bar::loud(v) },
        &format!("{} {name}", if s.muted { tr("Unmute") } else { tr("Mute") }),
        Act::MuteApp(s.exe.clone(), !s.muted),
    );
    icon.role = Role::Toggle(s.muted);
    let line = rect(r.x + 4.0, r.y, r.w - 10.0, r.h);
    let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
    ui.p.fill(bar, 2.0, c.track);
    ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, c.dim);
    ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, c.text);
    let spot = ui.spot(line, &pair(tr("Volume"), &name), 0.0, Act::Slide(Slide::App(s.exe.clone())));
    (spot.role, spot.glow, spot.value) = (Role::Slider, None, v);
    spot.tip = Some(format!("{name}{}{}", smooth_core::i18n::comma(), super::bar::percent(v)));
}

pub(super) fn transport_keys(
    ui: &mut Ui,
    keys: Rect,
    playing: bool,
    prev: Option<smooth_platform::media::Cmd>,
    toggle: Option<smooth_platform::media::Cmd>,
    next: Option<smooth_platform::media::Cmd>,
) {
    let c = ui.c;
    let m = keys.center(128.0, 32.0);
    // They point along the song, so they stay in their order.
    let [p, k, n] = [0.0, 48.0, 96.0].map(|x| ui.fixed(rect(m.x + x, m.y, 32.0, 32.0), m));
    if let Some(cmd) = prev {
        ui.icon_button(p, g::PREV, tr("Previous"), Act::Media(cmd));
    }
    if let Some(cmd) = toggle {
        ui.p.circle(k.cx(), k.cy(), 16.0, c.text);
        let ink = match c.edge {
            Some(_) => c.solid,
            None if c.dark => smooth_core::color::rgb(0x111114),
            None => smooth_core::color::Color::WHITE,
        };
        ui.p.icon(if playing { g::PAUSE } else { g::PLAY }, k, 14.0, ink);
        ui.spot(k, if playing { tr("Pause") } else { tr("Play") }, 16.0, Act::Media(cmd));
    }
    if let Some(cmd) = next {
        ui.icon_button(n, g::NEXT, tr("Next"), Act::Media(cmd));
    }
}

fn timer(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut a = r.inset(10.0, 9.0);
    if let Some(t) = &st.timer {
        let (time, full) = t.shown();
        let ring = a.cut_left(34.0);
        ui.p.ring(ring.cx(), ring.cy(), 13.0, 3.2, full, c.accent, c.track);
        a.cut_left(10.0);
        ui.text(&time, a.cut_left(86.0), 20.0, 600, c.text);
        ui.icon_button(a.cut_right(34.0), g::CLOSE, tr("End"), Act::TimerStop);
        a.cut_right(4.0);
        let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
        ui.icon_button(a.cut_right(34.0), gl, l, Act::TimerPause);
        let what = match t {
            t if t.focus => tr("Focus: alerts are quiet"),
            t if t.counts_up() => tr("Stopwatch"),
            _ => tr("Timer"),
        };
        ui.text(what, a, 12.5, 400, c.dim);
        return;
    }
    let label = format!("{} {}", tr("Focus"), st.cfg.home.focus_minutes);
    let focus = a.cut_right((ui.p.measure(&label, 13.0, 600) + 40.0).max(118.0));
    ui.button(focus, Some(g::FOCUS), &label, Kind::Primary, Act::Focus);
    a.cut_right(8.0);
    // A time that was typed can be started without Enter too, and has more room.
    if st.drafts.get(&Field::Timer).is_some_and(|t| !t.composing() && smooth_core::quickadd::duration(&t.text).is_some()) {
        ui.icon_button(a.cut_right(34.0), g::PLAY, tr("Set a timer"), Act::Submit(Field::Timer));
    } else {
        for n in st.cfg.home.timers.into_iter().rev() {
            let label = format!("{n} {}", tr("min"));
            let w = (ui.p.measure(&label, 13.0, 600) + 24.0).max(55.0);
            ui.button(a.cut_right(w), None, &label, Kind::Normal, Act::Timer(n * 60)).label = format!("{} {label}", tr("Timer"));
            a.cut_right(6.0);
        }
    }
    ui.spot(a, tr("Set a timer"), 10.0, Act::Field(Field::Timer)).role = Role::Field;
    ui.icon_button(a.cut_left(24.0).center(28.0, 28.0), g::TIMER, tr("Stopwatch"), Act::Stopwatch).tip = Some(tr("Stopwatch").into());
    a.cut_left(4.0);
    ui.edit(a, Field::Timer, tr("Timer: 1h 30…"), 13.0);
}

fn rows(st: &State, t: Tab) -> usize {
    match t {
        Tab::Stash => st.stash.items.len(),
        Tab::Todo => st.todos.len(),
        Tab::Lyrics => st.lyrics.as_ref().map_or(0, |l| l.len()),
        Tab::Notes => st.note_rows().len(),
        Tab::Downloads => st.downloads.len() + usize::from(!st.steam_speeds.is_empty()),
    }
}
const DOWNLOAD_ROW: f32 = 70.0;
const DOWNLOAD_CHART: f32 = 92.0;
fn tab_height(st: &State, t: Tab) -> f32 {
    if t == Tab::Downloads {
        st.downloads.len() as f32 * DOWNLOAD_ROW + if !st.steam_speeds.is_empty() { DOWNLOAD_CHART } else { 0.0 }
    } else {
        rows(st, t) as f32 * row_height(t)
    }
}
fn row_height(t: Tab) -> f32 {
    match t {
        Tab::Stash => 46.0,
        Tab::Todo => 36.0,
        Tab::Notes => 62.0,
        Tab::Lyrics => 34.0,
        Tab::Downloads => DOWNLOAD_ROW,
    }
}
pub fn ago(st: &State, utc: i64) -> String {
    let s = (super::bar::utc(st) - utc).max(0);
    match s {
        0..=59 => tr("now").into(),
        60..=3599 => format!("{} {}", s / 60, tr("min")),
        3600..=86399 => format!("{} {}", s / 3600, tr("h")),
        _ => smooth_core::i18n::plural((s / 86400) as u64, "day", "days"),
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = tab(st) else { return };
    let mut a = ui.p.area();
    let h = row_height(t);
    match t {
        Tab::Stash => {
            for i in &st.stash.items {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let title = super::clips::title(i);
                let sub = if matches!(i.kind, StashKind::Code { .. }) { super::clips::about(i) } else { String::new() };
                let s = ui.spot(hit, &pair(tr("Copy"), &title), 12.0, Act::StashCopy(i.id));
                s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
                s.take = Some(i.id);
                r.cut_left(6.0);
                super::clips::tile(ui, i, r.cut_left(34.0).center(34.0, 34.0), 9.0);
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Delete"), Act::StashDelete(i.id));
                if i.pinned {
                    ui.p.icon(g::PIN, r.cut_right(20.0), 12.0, c.accent);
                }
                ui.right(&ago(st, i.at), r.cut_right(58.0), 11.5, 400, c.faint);
                r.cut_right(8.0);
                if sub.is_empty() {
                    ui.p.verbatim(|| ui.text(&title, r, 13.0, 400, c.text));
                } else {
                    ui.p.verbatim(|| ui.text(&title, rect(r.x, r.y + 5.0, r.w, 20.0), 14.0, 600, c.text));
                    ui.text(&sub, rect(r.x, r.y + 24.0, r.w, 16.0), 11.5, 400, c.dim);
                }
            }
        }
        Tab::Downloads => {
            for d in &st.downloads {
                let r = a.cut_top(70.0).inset(0.0, 3.0);
                ui.card(r);
                let mut inside = r.inset(12.0, 9.0);
                let name = if d.name.is_empty() { d.source } else { &d.name };
                let value = d.percent.map_or_else(|| "…".into(), |n| format!("{}%", n.round() as u32));
                let mut top = inside.cut_top(18.0);
                ui.right(&value, top.cut_right(46.0), 12.5, 600, c.accent);
                ui.text(name, top, 12.5, 600, c.text);
                let mut sub = inside.cut_top(16.0);
                if let Some((done, total)) = d.bytes {
                    let amount = if total > 0 { format!("{} / {}", bytes(done), bytes(total)) } else { bytes(done) };
                    ui.right(&amount, sub.cut_right(160.0), 11.5, 400, c.dim);
                }
                ui.text(d.source, sub, 11.5, 400, c.dim);
                inside.cut_top(4.0);
                let line = inside.cut_top(4.0);
                ui.p.fill(line, 2.0, c.track);
                let progress = d.percent.map_or(0.0, |n| (n / 100.0).clamp(0.0, 1.0) as f32);
                if progress > 0.0 {
                    ui.p.fill(rect(line.x, line.y, line.w * progress, line.h), 2.0, c.accent);
                }
                inside.cut_top(5.0);
                if let Some(rate) = d.speed {
                    ui.text(&format!("↓ {}", super::bar::mbps(rate as f64)), inside, 12.0, 600, c.good);
                }
                let eta = d.eta.map_or_else(|| "--:--".into(), |s| format!("≈ {}", countdown(s)));
                ui.right(&eta, inside, 12.0, 400, c.dim);
                ui.spot(r, name, 12.0, super::bar::launcher_action(st, d.source)).detail = format!("{} · {}", d.source, value);
            }
            if !st.steam_speeds.is_empty() && a.h >= 84.0 {
                let card = a.cut_top(92.0).inset(0.0, 4.0);
                ui.card(card);
                let peak = st.steam_speeds.iter().chain(st.steam_disk_speeds.iter()).copied().fold(64.0 * 1024.0, f32::max);
                const BARS: usize = 40;
                let mut dl: Vec<f32> = st.steam_speeds.iter().map(|v| (v / peak).clamp(0.0, 1.0)).collect();
                let mut dk: Vec<f32> = st.steam_disk_speeds.iter().map(|v| (v / peak).clamp(0.0, 1.0)).collect();
                if dl.len() > BARS {
                    dl = dl.split_off(dl.len() - BARS);
                }
                if dk.len() > BARS {
                    dk = dk.split_off(dk.len() - BARS);
                }
                while dl.len() < BARS {
                    dl.insert(0, 0.0);
                }
                while dk.len() < BARS {
                    dk.insert(0, 0.0);
                }
                let dl_col = c.accent.alpha(0.75);
                let dk_col = c.good;
                let mut lx = card.x + 12.0;
                ui.p.fill(rect(lx, card.y + 8.0, 6.0, 9.0), 1.5, dl_col);
                lx += 10.0;
                ui.text(tr("Network"), rect(lx, card.y + 5.0, 52.0, 15.0), 10.5, 400, c.dim);
                lx += 49.0;
                ui.p.fill(rect(lx, card.y + 11.5, 10.0, 2.5), 1.0, dk_col);
                lx += 14.0;
                ui.text(tr("Disk"), rect(lx, card.y + 5.0, 60.0, 15.0), 10.5, 400, c.dim);
                ui.right(&super::bar::mbps(peak as f64), rect(card.x, card.y + 5.0, card.w - 10.0, 14.0), 10.5, 400, c.faint);
                let plot = rect(card.x + 12.0, card.y + 24.0, card.w - 24.0, card.h - 32.0);
                let slot = plot.w / BARS as f32;
                let bar_w = (slot * 0.58).max(2.0);
                for (i, v) in dl.iter().enumerate() {
                    if *v > 0.002 {
                        let bh = (*v * plot.h).max(2.0);
                        let x = plot.x + i as f32 * slot + (slot - bar_w) / 2.0;
                        ui.p.fill(rect(x, plot.bottom() - bh, bar_w, bh), 1.0, dl_col);
                    }
                }
                let line_area = rect(plot.x + slot / 2.0, plot.y, (plot.w - slot).max(1.0), plot.h);
                ui.p.polyline(line_area, &dk, 2.0, dk_col);
            }
        }
        Tab::Todo => {
            for (i, t) in st.todos.iter().enumerate() {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let s = ui.spot(hit, &t.text, 10.0, Act::TodoDone(i));
                s.role = Role::Toggle(t.done);
                r.cut_left(8.0);
                let b = r.cut_left(20.0).center(18.0, 18.0);
                if t.done {
                    ui.p.fill(b, 6.0, c.accent);
                    ui.p.icon(g::CHECK, b, 11.0, c.on_accent);
                } else {
                    ui.p.stroke(b, 6.0, 1.6, c.faint);
                }
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::TodoDelete(i));
                ui.text(&t.text, r, 13.0, 400, if t.done { c.faint } else { c.text });
            }
        }
        Tab::Lyrics => {
            let now = st.line();
            let seek = st.track.as_ref().is_some_and(|t| t.can_seek);
            for (i, l) in st.lyrics.iter().flat_map(|l| l.iter()).enumerate() {
                let r = a.cut_top(h);
                let words = if l.text.is_empty() { "♪" } else { &l.text };
                if i == now.unwrap_or(0) {
                    ui.out.centre = Some(r);
                }
                if seek {
                    ui.spot(r.inset(0.0, 1.0), words, 10.0, Act::Seek(l.at));
                }
                let r = r.inset(12.0, 0.0);
                if now != Some(i) {
                    ui.text(words, r, 13.5, 400, c.dim);
                    continue;
                }
                let size = [16.0, 15.0, 14.5].into_iter().find(|s| ui.p.measure(words, *s, 600) <= r.w).unwrap_or(13.5);
                // On a page that is read from right to left the line is on the other side.
                match st.music().filter(|_| !st.rtl).and_then(|t| super::bar::by_word(ui, t, l, size, 0.0, r.w)) {
                    Some(sung) => {
                        ui.out.sung = Some(sung);
                        ui.out.verse = Some((r, words.into(), Ui::style(size, 600, super::bar::unsung(c.text), Align::Left)));
                    }
                    None => ui.text(words, r, size, 600, c.text),
                }
            }
        }
        Tab::Notes => {
            let rows = st.note_rows();
            if let Some(first) = rows.iter().position(|r| r.open) {
                let n = rows.iter().filter(|r| r.open).count();
                ui.plate(rect(a.x, a.y + first as f32 * h + 1.0, a.w, n as f32 * h - 2.0), 12.0, c.card);
            }
            for row in rows {
                let n = &st.notes[row.i];
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                ui.spot(hit, &pair(n.whole_sender(), format!("{}. {}", n.title, n.body)), 12.0, Act::NoteOpen(n.id)).alt = super::note::about(st, n, false).unwrap_or(Act::None);
                r.cut_left(8.0);
                ui.sender(n, r.cut_left(34.0).center(32.0, 32.0));
                r.cut_left(10.0);
                let close = r.cut_right(30.0).center(28.0, 28.0);
                if row.open || row.behind.is_empty() {
                    ui.icon_button(close, g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
                } else {
                    ui.icon_button(close, g::CLOSE, tr("Dismiss all"), Act::NotesDismiss(std::iter::once(n.id).chain(row.behind.iter().copied()).collect()));
                }
                ui.right(&ago(st, n.at), rect(r.right() - 60.0, r.y + 8.0, 56.0, 16.0), 11.5, 400, c.faint);
                ui.headline(&n.title, n.source.as_deref(), rect(r.x, r.y + 6.0, r.w - 64.0, 20.0), 13.0);
                let body = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " ") };
                let mut words = rect(r.x, r.y + 25.0, r.w, 32.0);
                if let Some(from) = row.group {
                    let b = words.cut_right(60.0);
                    let b = rect(b.x + 4.0, b.y + 3.0, 54.0, 24.0);
                    let label = if row.open { tr("Only the newest") } else { tr("Show all of them") };
                    ui.plate(b, 12.0, c.card);
                    ui.p.icon(if row.open { g::UP } else { g::DOWN }, rect(b.right() - 24.0, b.y, 20.0, b.h), 10.0, c.dim);
                    ui.right(&format!("+{}", row.behind.len()), rect(b.x, b.y, b.w - 26.0, b.h), 11.5, 600, c.dim);
                    ui.spot(b, label, 12.0, Act::Unfold(from)).detail = n.app.clone();
                }
                ui.p.text(&body, words, smooth_compose::TextStyle { size: 12.0, weight: 400, align: Align::Left, color: c.dim, wrap: true });
            }
        }
    }
}

/// Used only by clock calendar tests and legacy day layout helpers.
#[allow(dead_code)]
fn calendar(ui: &mut Ui, mut a: Rect, events: usize, fixed: Option<usize>) {
    let (st, c) = (ui.st, ui.c);
    let (whole, weeks) = (fixed.is_some() || st.month, fixed.unwrap_or_else(|| weeks(st)));
    let today = st.today();
    ui.out.leaves = Some(rect(a.x, a.y, a.w, 34.0 + 22.0 + weeks as f32 * 40.0));
    let mut head = a.cut_top(34.0);
    let step = |n: i64| Act::Day(st.leaf(n, whole));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Later"), step(1));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Earlier"), step(-1));
    if st.day != today {
        ui.button(head.cut_right(68.0).inset(2.0, 3.0), None, tr("Today"), Kind::Normal, Act::Day(today));
    }
    let title = st.month_year(st.day);
    let w = ui.p.measure(&title, 14.0, 600) + 34.0;
    let mut t = head.cut_left(w);
    if fixed.is_none() {
        ui.spot(t.inset(-4.0, 3.0), tr("Whole month"), 9.0, Act::Month).role = Role::Toggle(st.month);
        ui.p.icon(if st.month { g::UP } else { g::DOWN }, t.cut_right(20.0), 10.0, c.dim);
        head.cut_left(8.0);
    }
    ui.text(&title, t, 14.0, 600, c.text);
    // What the chosen day is called in the second calendar, if that fits.
    if let Some(d) = st.second(st.day).filter(|d| ui.p.measure(&d.full, 12.0, 400) <= head.w) {
        ui.text(&d.full, head, 12.0, 400, c.faint);
    }

    let (from, len) = st.month_of(st.day);
    let first = if whole { from } else { st.day }.week_start(st.first_day());
    let names = a.cut_top(22.0).columns(7, 4.0);
    for (i, r) in names.into_iter().enumerate() {
        ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'), r, 11.5, 400, c.faint);
    }
    for week in 0..weeks {
        for (i, r) in a.cut_top(40.0).inset(0.0, 1.0).columns(7, 4.0).into_iter().enumerate() {
            let d = first.add((week * 7 + i) as i64);
            let on = d == st.day;
            let q = r.center(36.0, 36.0);
            if on {
                ui.p.fill(q, 12.0, c.accent);
            } else if d == today {
                ui.p.stroke(q, 12.0, 1.5, c.accent);
            }
            let col = if on {
                c.on_accent
            } else if whole && !(0..len).contains(&(d.days() - from.days())) {
                c.faint
            } else {
                c.text
            };
            let mut number = rect(q.x, q.y - 1.0, q.w, q.h - 4.0);
            let mut dots = q.bottom() - 6.5;
            let mut detail = String::new();
            // The day of the second calendar goes between the two, so that the month needs no more room.
            if let Some(o) = st.second(d) {
                number.y -= 4.5;
                dots += 2.5;
                let color = if on || col == c.faint {
                    col
                } else if o.marked(st.cfg.general.second_calendar) {
                    c.accent
                } else {
                    c.dim
                };
                // The first of a month says which one it is.
                let short = if o.first() && ui.p.measure(&o.title, 9.0, 400) <= r.w { &o.title } else { &o.number };
                ui.center(short, rect(r.x, q.y + 18.0, r.w, 12.0), 9.0, 400, color);
                detail = o.full.clone();
            }
            ui.center(&st.day_number(d), number, 13.5, 600, col);
            let n = st.count(d, 3);
            for k in 0..n {
                ui.p.circle(q.cx() + (k as f32 - (n as f32 - 1.0) / 2.0) * 5.0, dots, 1.7, if on { c.on_accent } else { c.accent });
            }
            let spot = ui.spot(q, &st.long_date(d), 12.0, Act::Day(d));
            spot.role = Role::Radio(on);
            spot.detail = detail;
        }
    }
    a.cut_top(8.0);
    let list = a.cut_top(events as f32 * EVENT);
    match st.agenda(st.day).len() {
        0 => ui.text(tr("Nothing planned"), list.inset(4.0, 0.0), 13.0, 400, c.dim),
        n => ui.out.day = Some((list, n as f32 * EVENT)),
    }
    a.cut_top(8.0);
    let hint = if st.day == today { tr("Add to today: lunch 13:00") } else { tr("Add to this day: lunch 13:00") };
    ui.field(a.cut_top(40.0), Field::Agenda, hint, Some(g::ADD), 13.0);
}

/// Where a row of the list of the day is.
pub fn day_row(w: f32, i: usize) -> Rect {
    rect(0.0, i as f32 * EVENT, w, EVENT)
}
/// The list of the day, which scrolls when it is long.
pub fn day(ui: &mut Ui) {
    let (st, c, w) = (ui.st, ui.c, ui.p.area().w);
    let list = st.agenda(st.day);
    let times: Vec<(bool, String)> = list
        .iter()
        .map(|(start, end, _, _, own, _)| match part(*start, *end, st.day) {
            Part::Whole => (true, tr("All day").into()),
            // One of your own without a time is kept at midnight.
            Part::From(0) if own.is_some() => (true, tr("All day").into()),
            Part::From(m) => (false, st.clock(m)),
            Part::Until(m) => (false, format!("– {}", st.clock(m))),
        })
        .collect();
    // The titles stay in line, also behind a long time.
    let wide = times.iter().map(|t| ui.p.measure(&t.1, 12.5, 600) + 8.0).fold(62.0, f32::max);
    for (i, ((_, end, title, place, own, link), (all_day, when))) in list.iter().zip(&times).enumerate() {
        let mut r = day_row(w, i).inset(0.0, 2.0);
        ui.plate(r, 11.0, c.card);
        let past = st.day < st.today() || !all_day && *end < st.now;
        ui.p.fill(rect(r.x + 7.0, r.y + 8.0, 3.0, r.h - 16.0), 1.5, if past { c.faint } else { c.accent });
        r.cut_left(18.0);
        ui.text(when, r.cut_left(wide), 12.5, 600, c.dim);
        if let Some(k) = own {
            ui.icon_button(r.cut_right(32.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::EventDelete(*k));
        }
        if let Some(link) = link.as_ref().filter(|_| !past) {
            let w = ui.p.measure(tr("Join"), 12.5, 600) + 22.0;
            ui.button(r.cut_right(w + 5.0).center(w, 26.0), None, tr("Join"), Kind::Normal, Act::Join(link.clone())).detail = title.clone();
            r.cut_right(6.0);
        }
        let w = ui.p.measure(title, 13.0, 400).min(r.w);
        ui.text(title, r, 13.0, 400, if past { c.dim } else { c.text });
        if !place.is_empty() && r.w - w > 60.0 {
            ui.text(place, rect(r.x + w + 10.0, r.y, r.w - w - 18.0, r.h), 12.0, 400, c.faint);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{screen, state, Easel};
    use smooth_platform::notify::Note;

    fn notes(n: u32) -> Vec<Note> {
        (1..=n)
            .map(|id| Note { id, app: "Mail".into(), aumid: String::new(), title: "Hi".into(), body: String::new(), at: 0, face: None, click: None, source: None, tray: None, asks: false })
            .collect()
    }

    #[test]
    fn many_notifications_do_not_push_the_button_to_clear_them_out_of_sight() {
        let easel = Easel::new();
        let mut st = state();
        st.tab = Tab::Notes;
        let clear = |out: &Out| out.spots.iter().find(|s| matches!(s.act, Act::NotesClear)).map(|s| s.r);
        let ctx = screen(1080.0);
        assert!(clear(&easel.draw(&st, ctx, size(&st, ctx), draw)).is_none(), "nothing to clear");
        st.notes = notes(5);
        let out = easel.draw(&st, ctx, size(&st, ctx), draw);
        let (list, total) = out.body.unwrap();
        assert!(clear(&out).unwrap().y >= list.bottom());
        assert!(clear(&easel.draw(&st, ctx, (list.w, total), body)).is_none(), "one is enough");
    }
    #[test]
    fn older_ones_of_a_sender_wait_behind_the_newest() {
        let easel = Easel::new();
        let (ctx, mut st) = (screen(1080.0), state());
        st.tab = Tab::Notes;
        st.notes = notes(5);
        assert_eq!(st.note_rows().len(), 5, "one sender needs no group");
        st.notes[1].app = "Clock".into();
        let shown = |st: &State| easel.draw(st, ctx, (420.0, 400.0), body).spots.iter().filter_map(|s| if let Act::NoteOpen(id) = s.act { Some(id) } else { None }).collect::<Vec<_>>();
        assert_eq!(shown(&st), [1, 2]);
        let all = easel.draw(&st, ctx, (420.0, 400.0), body).spots.into_iter().find_map(|s| if let Act::NotesDismiss(ids) = s.act { Some(ids) } else { None });
        assert_eq!(all, Some(vec![1, 3, 4, 5]), "what cannot be seen goes as well");
        st.unfolded = st.note_rows()[0].group.clone();
        assert_eq!(shown(&st), [1, 3, 4, 5, 2]);
    }
    #[test]
    fn a_typed_time_has_one_button_to_start_it() {
        let easel = Easel::new();
        let (ctx, mut st) = (screen(1080.0), state());
        st.drafts.insert(Field::Timer, smooth_core::edit::TextBox::new("1h 30"));
        let out = easel.draw(&st, ctx, size(&st, ctx), draw);
        let buttons: Vec<_> = out.spots.iter().filter(|s| s.label == tr("Set a timer") && s.role != Role::Field).map(|s| &s.act).collect();
        assert!(matches!(buttons[..], [Act::Submit(Field::Timer)]), "{} buttons", buttons.len());
    }
    #[test]
    fn the_list_grows_with_what_waits_in_it() {
        let mut st = state();
        let list = |st: &State, h: f32| parts(st, screen(h)).list.unwrap();
        let few = size(&st, screen(1080.0)).1;
        assert_eq!(list(&st, 1080.0), LIST);
        st.notes = notes(5);
        let five = 5.0 * row_height(Tab::Notes) + 34.0;
        assert_eq!((list(&st, 1080.0), size(&st, screen(1080.0)).1), (five, few + five - LIST));
        st.tab = Tab::Notes;
        assert_eq!(list(&st, 1080.0), five, "the tabs stay where they are, whichever is chosen");
        st.notes = notes(40);
        assert_eq!(list(&st, 1080.0), LIST_MOST);
        assert!(list(&st, 680.0) <= LIST_MOST, "low screen stays within room");
    }
    #[test]
    fn every_event_of_a_full_day_can_be_reached() {
        let easel = Easel::new();
        let mut st = state();
        st.month = true;
        st.own = (8..15).map(|h| smooth_core::store::OwnEvent { title: "Lunch".into(), start: st.day.at(h * 60) }).collect();
        let ctx = screen(1080.0);
        let (list, total) = easel.draw(&st, ctx, month_size(&st, ctx), month).day.unwrap();
        assert_eq!((list.h, total), (4.0 * EVENT, 7.0 * EVENT));
        let rows = easel.draw(&st, ctx, (list.w, total), day).spots;
        assert_eq!(rows.iter().filter(|s| matches!(s.act, Act::EventDelete(_))).count(), 7);
    }
    #[test]
    fn the_month_of_the_clock_keeps_its_height() {
        let easel = Easel::new();
        let mut st = state();
        st.month = true;
        for h in [1080.0, 617.0, 540.0] {
            let ctx = screen(h);
            // Four, five and six weeks.
            let tall: Vec<f32> = [(2027, 2), (2026, 9), (2026, 8)]
                .map(|(y, m)| {
                    st.day = smooth_core::date::Date::new(y, m, 1);
                    month_size(&st, ctx).1
                })
                .into();
            assert!(tall.iter().all(|t| *t == tall[0] && *t <= crate::layout::room(&st, ctx)), "{tall:?} on {h}");
            let out = easel.draw(&st, ctx, month_size(&st, ctx), month);
            assert_eq!(out.spots.iter().filter(|s| matches!(s.role, Role::Radio(_))).count(), 42);
            assert!(out.spots.iter().any(|s| matches!(s.act, Act::Field(Field::Agenda)) && s.r.bottom() <= tall[0]));
        }
        st.month = false;
        let ctx = screen(1080.0);
        let out = easel.draw(&st, ctx, month_size(&st, ctx), month);
        assert_eq!(out.spots.iter().filter(|s| matches!(s.role, Role::Radio(_))).count(), 7);
    }
    #[test]
    fn a_new_event_can_be_typed_on_a_low_screen() {
        let easel = Easel::new();
        let mut st = state();
        st.month = true;
        st.day = smooth_core::date::Date::new(2026, 8, 14);
        st.own = (8..14).map(|h| smooth_core::store::OwnEvent { title: "Lunch".into(), start: st.day.at(h * 60) }).collect();
        for h in [1080.0, 864.0, 768.0, 720.0, 617.0, 540.0] {
            let ctx = screen(h);
            let (w, tall) = month_size(&st, ctx);
            let field = easel.draw(&st, ctx, (w, tall), month).spots.into_iter().find(|s| matches!(s.act, Act::Field(Field::Agenda))).unwrap().r;
            let room = crate::layout::room(&st, ctx);
            assert!(field.h >= 36.0 && field.bottom() <= tall && tall <= room, "{field:?} in {tall} of {room} on {h}");
        }
    }
    #[test]
    fn clipboard_actions_stay_in_view_and_clear_only_unpinned_items() {
        let easel = Easel::new();
        let (ctx, mut st) = (screen(768.0), state());
        st.tab = Tab::Stash;
        let draw_home = |st: &State| easel.draw(st, ctx, size(st, ctx), draw);
        let clear = |out: &Out| out.spots.iter().find(|s| matches!(s.act, Act::StashClear)).map(|s| s.r);
        assert!(clear(&draw_home(&st)).is_none());
        for i in 0..15 {
            st.stash.push(StashKind::Text(i.to_string()), i, None);
        }
        st.stash.items[0].pinned = true;
        let out = draw_home(&st);
        let (list, total) = out.body.unwrap();
        assert!(total > list.h);
        assert!(clear(&out).unwrap().y >= list.bottom());
        assert!(out.spots.iter().any(|s| matches!(s.act, Act::Open(What::Clips)) && s.r.y >= list.bottom()));
        assert!(!out.spots.iter().any(|s| matches!(s.act, Act::NotesClear)));
        assert!(clear(&easel.draw(&st, ctx, (list.w, total), body)).is_none());
        st.stash.clear();
        assert_eq!(st.stash.items.len(), 1);
        assert!(clear(&draw_home(&st)).is_none());
        st.tab = Tab::Todo;
        assert!(!draw_home(&st).spots.iter().any(|s| matches!(s.act, Act::StashClear | Act::NotesClear)));
    }
}
