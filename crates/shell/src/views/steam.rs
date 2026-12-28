//! The Steam island and its panel: the games as covers, what is being downloaded, and the user's own status.
use super::bar::percent;
use crate::icons::COVER;
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, TextStyle};
use smooth_core::color::{Color, Palette};
use smooth_core::i18n::tr;
use smooth_core::steam::{self, Game, Load, Status, Step};
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
const HEAD: f32 = 32.0;
/// A cover is two thirds as wide as it is high, like those of Steam.
pub const TILE: (f32, f32) = (132.0, 198.0);
const GAP: f32 = 12.0;
const EDGE: f32 = 8.0;
const COLS: usize = 5;
pub const ROUND: f32 = 12.0;
/// The downloads, the library, the friends and the full screen of the program itself.
const DOWNLOADS: &str = "steam://open/downloads";
const LIBRARY: &str = "steam://open/games";
const FRIENDS: &str = "steam://open/friends";
const BIG_PICTURE: &str = "steam://open/bigpicture";

pub fn games(st: &State) -> Vec<&Game> {
    steam::arranged(&st.steam.games, &st.cfg.steam.order, st.cfg.steam.favourites_only)
}
/// The name an app of Steam has everywhere else in Smooth.
fn app(g: &Game) -> String {
    format!("steam://rungameid/{}", g.id)
}
fn columns(n: usize, ctx: Ctx) -> usize {
    let room = ((ctx.w - 24.0 - PAD * 2.0 + GAP) / (TILE.0 + GAP)) as usize;
    n.clamp(3, COLS).min(room.max(1))
}
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let n = games(st).len();
    let cols = columns(n, ctx);
    let list = if n == 0 { 150.0 } else { n.div_ceil(cols) as f32 * (TILE.1 + GAP) - GAP };
    (cols as f32 * (TILE.0 + GAP) - GAP + PAD * 2.0, (PAD * 2.0 + HEAD + 10.0 + list).min(ctx.h - 90.0).min(760.0))
}

/// The status, if it is known and wanted.
fn status(st: &State) -> Option<Status> {
    st.steam.status.filter(|_| st.cfg.steam.status)
}
fn status_name(s: Status) -> &'static str {
    match s {
        Status::Offline => tr("Offline"),
        Status::Online => tr("Online"),
        Status::Busy => tr("Busy"),
        Status::Away => tr("Away"),
        Status::Invisible => tr("Invisible"),
    }
}
fn status_color(c: &Palette, s: Status) -> Color {
    match s {
        Status::Online => c.good,
        Status::Away => c.warn,
        Status::Busy => c.bad,
        Status::Offline | Status::Invisible => c.faint,
    }
}
fn step_name(s: Step) -> &'static str {
    match s {
        Step::Download => tr("Downloading"),
        Step::Install => tr("Installing"),
        Step::Paused => tr("Paused"),
    }
}
fn progress(l: Load) -> String {
    format!("{} {}", step_name(l.step), percent(l.part))
}

/// What the island says, in words.
pub fn detail(st: &State) -> String {
    let load = steam::current(&st.steam.games).map(|(g, l)| format!("{}: {}", g.name, progress(l)));
    status(st).map(|s| status_name(s).to_string()).into_iter().chain(load).collect::<Vec<_>>().join(", ")
}
/// The program's own icon, with the status in its corner.
pub fn mark(ui: &mut Ui, r: Rect) {
    let q = r.center(20.0, 20.0);
    if ui.st.steam.exe.is_empty() {
        return ui.p.icon(g::GAME, r, 16.0, ui.c.dim);
    }
    ui.picture(&IconRef::File(ui.st.steam.exe.clone()), q);
    if let Some(s) = status(ui.st) {
        ui.p.circle(q.right() - 1.0, q.bottom() - 1.0, 3.5, status_color(&ui.c, s));
    }
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(HEAD);
    a.cut_top(10.0);
    if st.steam.exe.is_empty() {
        ui.text("Steam", head, 15.0, 600, c.text);
        return ui.empty(a, g::GAME, tr("Steam is not on this computer"), "");
    }
    for (glyph, label, to) in [(g::WINDOW, tr("Library"), LIBRARY), (g::GAME, "Big Picture", BIG_PICTURE), (g::DOWNLOAD, tr("Downloads"), DOWNLOADS)] {
        ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), glyph, label, Act::Url(to.into())).tip = Some(label.into());
    }
    let w = ui.p.measure("Steam", 15.0, 600).ceil() + 2.0;
    ui.text("Steam", head.cut_left(w), 15.0, 600, c.text);
    if let Some(s) = status(st) {
        head.cut_left(6.0);
        let name = status_name(s);
        let r = head.cut_left(ui.p.measure(name, 12.5, 400).ceil() + 36.0).inset(0.0, 3.0);
        ui.p.circle(r.x + 14.0, r.cy(), 4.0, status_color(&c, s));
        ui.text(name, rect(r.x + 24.0, r.y, r.w - 26.0, r.h), 12.5, 400, c.dim);
        ui.spot(r, name, 13.0, Act::Url(FRIENDS.into()));
    }
    let all = games(st);
    if all.is_empty() {
        return ui.empty(a, g::GAME, tr("Nothing here yet"), if st.cfg.steam.favourites_only { tr("Only the games you marked as favourites in Steam") } else { "" });
    }
    let rows = all.len().div_ceil(columns(all.len(), ui.ctx));
    // With room around the covers, as they grow under the pointer.
    ui.out.body = Some((a.inset(-EDGE, -EDGE), rows as f32 * (TILE.1 + GAP) - GAP + EDGE * 2.0));
    // The one in the hand is above the list, so that it can go anywhere.
    if let Some((id, x, y)) = &st.lifted {
        if let Some(g) = all.iter().find(|g| g.id == *id) {
            let r = rect(x - TILE.0 / 2.0, y - TILE.1 / 2.0, TILE.0, TILE.1);
            ui.out.sprites.push(Sprite { key: id.clone(), r, draw: Drawn::Cover(picture(st, g), g.name.clone()), magnify: false });
        }
    }
}
fn picture(st: &State, g: &Game) -> Option<std::rc::Rc<smooth_compose::Bitmap>> {
    st.icon(&format!("{COVER}{}", g.id))
}

pub fn body(ui: &mut Ui) {
    let st = ui.st;
    let all = games(st);
    let cols = columns(all.len(), ui.ctx);
    for (n, g) in all.into_iter().enumerate() {
        let r = rect(EDGE + (n % cols) as f32 * (TILE.0 + GAP), EDGE + (n / cols) as f32 * (TILE.1 + GAP), TILE.0, TILE.1);
        tile(ui, g, r);
    }
}
fn tile(ui: &mut Ui, g: &Game, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let id = app(g);
    // What is not here yet cannot be played, but its download can be looked at.
    let act = if g.installed { Act::Launch(id.clone()) } else { Act::Url(DOWNLOADS.into()) };
    let s = ui.spot(r, &g.name, ROUND, act);
    s.alt = Act::Open(What::Menu(Menu::StartApp(id)));
    s.detail = g.load.map(progress).unwrap_or_default();
    s.tip = Some(g.name.clone());
    s.drag = Some(g.id.clone());
    s.grows = true;
    if !ui.p.sees(r) {
        return;
    }
    if st.lifted.as_ref().is_some_and(|l| l.0 == g.id) {
        return ui.p.fill(r, ROUND, c.well);
    }
    cover(ui.p, &c, picture(st, g).as_deref(), &g.name, r, if g.installed { 1.0 } else { 0.55 });
    if let Some(l) = g.load {
        let foot = rect(r.x, r.bottom() - 74.0, r.w, 74.0);
        // Light letters need a dark ground, whatever the cover is like.
        ui.p.fill_gradient(foot, ROUND, &[(0.0, Color::BLACK.alpha(0.0)), (0.55, Color::BLACK.alpha(0.72)), (1.0, Color::BLACK.alpha(0.88))], false);
        let mut q = foot.inset(9.0, 10.0);
        let bar = q.cut_bottom(5.0);
        ui.p.fill(bar, 2.5, Color::WHITE.alpha(0.25));
        ui.p.fill(rect(bar.x, bar.y, (bar.w * l.part).max(5.0), bar.h), 2.5, if l.step == Step::Paused { Color::WHITE.alpha(0.6) } else { c.accent });
        q.cut_bottom(5.0);
        let mut line = q.cut_bottom(16.0);
        let p = percent(l.part);
        let w = ui.p.measure(&p, 11.0, 600).ceil() + 2.0;
        ui.right(&p, line.cut_right(w), 11.0, 600, Color::WHITE);
        ui.text(step_name(l.step), line, 11.0, 400, Color::WHITE.alpha(0.85));
    }
}
/// A cover, or the name of the game where there is none.
pub fn cover(p: &smooth_compose::Painter, c: &Palette, b: Option<&smooth_compose::Bitmap>, name: &str, r: Rect, opacity: f32) {
    match b {
        Some(b) => p.image(b, r, ROUND, opacity),
        None => {
            p.fill(r, ROUND, c.track);
            let w = r.w - 20.0;
            let h = p.height(name, 13.0, 600, w).min(r.h - 90.0);
            p.text(name, r.center(w, h + 2.0), TextStyle { size: 13.0, weight: 600, align: Align::Center, color: c.dim, wrap: true });
        }
    }
    p.stroke(r, ROUND, 1.0, c.line);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state(n: usize) -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.steam.exe = "steam.exe".into();
        st.steam.games = (0..n).map(|i| Game { id: i.to_string(), name: format!("Game {i}"), installed: true, ..Default::default() }).collect();
        st
    }
    #[test]
    fn the_panel_fits_the_games_and_the_screen() {
        let ctx = |w, h| Ctx { apps: 0, monitor: 0, w, h };
        let big = ctx(1920.0, 1400.0);
        assert_eq!(size(&state(1), big).0, size(&state(3), big).0, "room for the heading");
        assert!(size(&state(4), big).0 < size(&state(5), big).0);
        assert_eq!(size(&state(5), big), (size(&state(80), big).0, size(&state(2), big).1));
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (540.0, 960.0), (300.0, 400.0)] {
            let s = size(&state(80), ctx(w, h));
            assert!(s.0 <= w && s.1 <= h, "{s:?} on {w}x{h}");
        }
    }
    #[test]
    fn the_status_is_told_only_if_wanted() {
        let mut st = state(2);
        st.steam.status = Some(Status::Away);
        st.steam.games[1].load = Some(Load { part: 0.5, step: Step::Download });
        assert!(detail(&st).starts_with(tr("Away")) && detail(&st).contains("Game 1"));
        st.cfg.steam.status = false;
        assert!(detail(&st).starts_with("Game 1"));
    }
}
