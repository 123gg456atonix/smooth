//! Quick settings: what the status island grows into, with live iOS-style drag, drop, and resize.
use super::bar::{battery_glyph, net_glyph, percent, volume_glyph};
use crate::state::*;
use crate::ui::*;
use smooth_core::color::Color;
use smooth_core::config::{QuickItem, QuickKind, QUICK_COLS};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::power::Mode;
use std::rc::Rc;

const W: f32 = 384.0;
const PAD: f32 = 16.0;
const TRAY_COLS: usize = 8;
const GRID_GAP: f32 = 8.0;
const CELL_W: f32 = (W - PAD * 2.0 - GRID_GAP * (QUICK_COLS as f32 - 1.0)) / QUICK_COLS as f32;
const CELL_H: f32 = 62.0;
const EDIT_BAR_H: f32 = 34.0;

fn grid_top(st: &State) -> f32 {
    if st.quick_edit {
        PAD + EDIT_BAR_H + 10.0
    } else {
        PAD
    }
}

fn item_radius(_r: Rect, w: u8, h: u8) -> f32 {
    match (w, h) {
        (1, 1) => 15.0,
        (2, 2) => 18.0,
        _ => 17.0,
    }
}

/// Convert grid coordinates into window-space pixel rect while editing.
pub fn cell_rect(surface: Rect, col: u8, row: u8, w: u8, h: u8) -> Rect {
    let x = surface.x + PAD + col as f32 * (CELL_W + GRID_GAP);
    let y = surface.y + PAD + EDIT_BAR_H + 10.0 + row as f32 * (CELL_H + GRID_GAP);
    let rw = w as f32 * CELL_W + (w.saturating_sub(1)) as f32 * GRID_GAP;
    let rh = h as f32 * CELL_H + (h.saturating_sub(1)) as f32 * GRID_GAP;
    rect(x, y, rw, rh)
}

/// Local grid rect inside `a` (starting at `(PAD, grid_top)`).
fn local_cell(origin_x: f32, origin_y: f32, col: u8, row: u8, w: u8, h: u8) -> Rect {
    let x = origin_x + col as f32 * (CELL_W + GRID_GAP);
    let y = origin_y + row as f32 * (CELL_H + GRID_GAP);
    let rw = w as f32 * CELL_W + (w.saturating_sub(1)) as f32 * GRID_GAP;
    let rh = h as f32 * CELL_H + (h.saturating_sub(1)) as f32 * GRID_GAP;
    rect(x, y, rw, rh)
}

/// Snap a window-space pointer position to a valid grid `(col, row)` with magnetic snap-to-edge.
pub fn snap_cell(surface: Rect, x: f32, y: f32, w: u8, max_rows: u8) -> (u8, u8) {
    let gx = x - (surface.x + PAD);
    let gy = y - (surface.y + PAD + EDIT_BAR_H + 10.0);
    let grid_w = QUICK_COLS as f32 * CELL_W + (QUICK_COLS.saturating_sub(1)) as f32 * GRID_GAP;
    let tile_w = w as f32 * CELL_W + (w.saturating_sub(1)) as f32 * GRID_GAP;
    let rows = max_rows.clamp(1, 12);
    let grid_h = rows as f32 * CELL_H + (rows.saturating_sub(1)) as f32 * GRID_GAP;
    let snap = 14.0;

    let col = if gx <= snap {
        0
    } else if gx + tile_w >= grid_w - snap {
        QUICK_COLS.saturating_sub(w)
    } else {
        (gx / (CELL_W + GRID_GAP)).round().clamp(0.0, QUICK_COLS.saturating_sub(w) as f32) as u8
    };
    let max_row = rows.saturating_sub(1);
    let row = if gy <= snap {
        0
    } else if gy + CELL_H >= grid_h - snap {
        max_row
    } else {
        (gy / (CELL_H + GRID_GAP)).round().clamp(0.0, max_row as f32) as u8
    };
    (col, row)
}

fn preview_items(st: &State) -> std::borrow::Cow<'_, [QuickItem]> {
    if let Some(d) = st.quick_drag {
        let mut cfg = st.cfg.quick.clone();
        if d.resize {
            cfg.resize_item(d.kind, d.w, d.h);
        } else {
            cfg.place_item(d.kind, d.col, d.row);
        }
        std::borrow::Cow::Owned(cfg.items)
    } else {
        std::borrow::Cow::Borrowed(&st.cfg.quick.items)
    }
}

/// Advance fluid spring/ease animation for Quick Settings tiles while arranging.
/// Returns `true` if another animation frame is needed.
pub fn step_anim(st: &mut State, dt: f32) -> bool {
    let oy = grid_top(st);
    let items = preview_items(st).into_owned();
    let k = 1.0 - (-dt * 20.0).exp();
    let mut moving = false;
    let alive: Vec<QuickKind> = items.iter().map(|i| i.kind).collect();
    st.quick_anim.retain(|kind, _| alive.contains(kind));
    for item in &items {
        let target = local_cell(PAD, oy, item.col, item.row, item.w, item.h);
        let t = [target.x, target.y, target.w, target.h];
        if st.quick_drag.is_some_and(|d| d.kind == item.kind) {
            st.quick_anim.insert(item.kind, t);
            continue;
        }
        let cur = st.quick_anim.entry(item.kind).or_insert(t);
        let mut dist = 0.0f32;
        for j in 0..4 {
            let delta = t[j] - cur[j];
            dist = dist.max(delta.abs());
            cur[j] += delta * k;
        }
        if dist > 0.35 {
            moving = true;
        } else {
            *cur = t;
        }
    }
    moving
}

/// Snap a dragged control resize to its nearest supported `(col, w, h)` with magnetic edge snapping.
pub fn snap_resize(kind: QuickKind, orig_col: u8, row: u8, max_rows: u8, w_px: f32, h_px: f32) -> (u8, u8, u8) {
    let sizes = QuickItem::sizes(kind);
    let grid_w = QUICK_COLS as f32 * CELL_W + (QUICK_COLS.saturating_sub(1)) as f32 * GRID_GAP;
    let rows = max_rows.clamp(1, 12);
    let grid_h = rows as f32 * CELL_H + (rows.saturating_sub(1)) as f32 * GRID_GAP;
    let start_x = orig_col as f32 * (CELL_W + GRID_GAP);
    let start_y = row as f32 * (CELL_H + GRID_GAP);
    let snap = 14.0;

    let mut cols = ((w_px + GRID_GAP) / (CELL_W + GRID_GAP)).round().clamp(1.0, QUICK_COLS as f32) as u8;
    let mut rh = ((h_px + GRID_GAP) / (CELL_H + GRID_GAP)).round().clamp(1.0, 2.0) as u8;
    if start_x + w_px >= grid_w - snap {
        cols = QUICK_COLS;
    }
    if start_y + h_px >= grid_h - snap && rows >= row.saturating_add(2) {
        rh = 2;
    }
    let &(w, h) = sizes.iter().min_by_key(|&&(sw, sh)| (sw as i32 - cols as i32).abs() * 2 + (sh as i32 - rh as i32).abs() * 2).unwrap_or(&QuickItem::default_size(kind));
    let col = orig_col.min(QUICK_COLS.saturating_sub(w));
    (col, w, h)
}

fn tray(st: &State) -> Vec<usize> {
    st.tray.iter().enumerate().filter(|(_, i)| i.available()).map(|(i, _)| i).collect()
}

fn tray_label(st: &State, i: usize) -> String {
    let tip = &st.tray[i].tip;
    if tip.is_empty() {
        tr("App in the background").to_string()
    } else {
        tip.replace(['\r', '\n'], " ")
    }
}

pub(super) fn toggle_pin(key: String) -> Act {
    Act::Set(Rc::new(move |cfg| cfg.bar.toggle_tray_pin(&key)))
}

pub(super) fn tray_icon(ui: &mut Ui, i: usize, q: Rect) {
    let tip = tray_label(ui.st, i);
    let s = ui.spot(q, &tip, 11.0, Act::Tray(i));
    s.alt = Act::TrayMenu(i);
    s.tip = Some(tip);
    ui.picture(&IconRef::File(format!("tray:{i}")), q.center(16.0, 16.0));
}

fn brightness(st: &State, ctx: Ctx) -> Option<&smooth_platform::power::Screen> {
    st.screens.iter().find(|s| s.monitor == ctx.monitor)
}

#[test]
fn brightness_never_controls_a_different_screen() {
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
    let mut st = State::new(Default::default(), look);
    let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    st.screens.push(smooth_platform::power::Screen { monitor: 2, level: 0.5 });
    assert!(brightness(&st, ctx).is_none());
    st.screens.push(smooth_platform::power::Screen { monitor: 1, level: 0.3 });
    assert_eq!(brightness(&st, ctx).unwrap().level, 0.3);
}

fn visible_rows(st: &State) -> u8 {
    if let Some(d) = st.quick_drag {
        return d.start_rows.max(1);
    }
    let rows = st.cfg.quick.grid_rows();
    if st.quick_edit {
        rows.saturating_add(1).min(12)
    } else {
        rows.max(1)
    }
}

pub fn size(st: &State, ctx: Ctx, q: Quick) -> (f32, f32) {
    let h = match q {
        Quick::Main => {
            if st.mixer {
                let n = if st.cfg.quick.tray { tray(st).len().div_ceil(TRAY_COLS) as f32 } else { 0.0 };
                return (W, (PAD * 2.0 + 48.0 + 180.0 + if n > 0.0 { 28.0 + n * 42.0 + 8.0 } else { 0.0 } + 36.0).min(ctx.h - 24.0));
            }
            let rows = visible_rows(st) as f32;
            let grid_h = rows * CELL_H + (rows - 1.0).max(0.0) * GRID_GAP;
            let top = if st.quick_edit { EDIT_BAR_H + 10.0 } else { 0.0 };
            let add_h = if st.quick_edit { 46.0 } else { 0.0 };
            let n = if st.cfg.quick.tray && !st.quick_edit { tray(st).len().div_ceil(TRAY_COLS) as f32 } else { 0.0 };
            let tray_h = if n > 0.0 { 10.0 + 28.0 + n * 42.0 + 8.0 } else { 0.0 };
            let foot_h = if st.quick_edit { 0.0 } else { 10.0 + 36.0 };
            PAD * 2.0 + top + grid_h + add_h + tray_h + foot_h
        }
        Quick::Add => {
            let n = QuickKind::ALL.iter().filter(|k| !st.cfg.quick.contains(**k)).count().max(1) as f32;
            (PAD * 2.0 + 48.0 + n * 48.0 + 8.0).min(560.0)
        }
        Quick::Wifi | Quick::Bluetooth => 440.0,
        Quick::Tray => (PAD * 2.0 + 48.0 + tray(st).len().max(1) as f32 * 46.0).min(500.0),
        Quick::Sound => (PAD * 2.0 + 48.0 + 28.0 + st.sound.devices.len() as f32 * 44.0 + 44.0 + session_height(st)).min(620.0),
        Quick::Power => PAD * 2.0 + 48.0 + if st.battery.is_some() { 76.0 } else { 0.0 } + if st.mode.is_some() { 28.0 + 40.0 + 12.0 } else { 0.0 } + 28.0 + st.plans.len() as f32 * 42.0 + 44.0,
    };
    (W, h.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui, q: Quick) {
    let a = ui.p.area().inset(PAD, PAD);
    match q {
        Quick::Main => main(ui, a),
        Quick::Add => {
            let mut a = a;
            head(ui, &mut a, "Add a Control", None);
            let n = QuickKind::ALL.iter().filter(|k| !ui.st.cfg.quick.contains(**k)).count();
            if n == 0 {
                ui.center("All controls added", a, 13.0, 400, ui.c.dim);
            } else {
                ui.out.body = Some((a, n as f32 * 48.0));
            }
        }
        Quick::Tray => {
            let mut a = a;
            head(ui, &mut a, tr("Show on the bar"), None);
            let n = tray(ui.st).len();
            if n == 0 {
                ui.center(tr("No tray icons"), a, 13.0, 400, ui.c.dim);
            } else {
                ui.out.body = Some((a, n as f32 * 46.0));
            }
        }
        Quick::Wifi => wifi(ui, a),
        Quick::Bluetooth => bluetooth(ui, a),
        Quick::Sound => {
            let mut a = a;
            head(ui, &mut a, tr("Sound"), None);
            let st = ui.st;
            ui.out.body = Some((a, 28.0 + st.sound.devices.len() as f32 * 44.0 + 44.0 + session_height(st)));
        }
        Quick::Power => power(ui, a),
    }
}

fn head(ui: &mut Ui, a: &mut Rect, title: &str, switch: Option<(bool, Act)>) {
    let mut h = a.cut_top(36.0);
    a.cut_top(12.0);
    ui.icon_button(h.cut_left(34.0).center(32.0, 32.0), g::BACK, tr("Back"), Act::Open(What::Quick(Quick::Main)));
    h.cut_left(8.0);
    if let Some((on, act)) = switch {
        ui.toggle(h.cut_right(46.0), 0.0, 12.0, on, title, act);
    }
    ui.text(title, h, 15.0, 600, ui.c.text);
}

/// A wide tile: the left part switches, the arrow leads further.
#[allow(clippy::too_many_arguments)]
fn wide(ui: &mut Ui, r: Rect, glyph: char, title: &str, sub: &str, on: bool, act: Act, more: Option<Act>, interactive: bool) {
    let c = ui.c;
    ui.p.fill(r, 17.0, if on { c.accent.alpha(0.24) } else { c.card });
    if interactive {
        let s = ui.spot(r, &format!("{title}: {sub}"), 17.0, act);
        s.role = Role::Toggle(on);
    }
    let mut a = r.inset(11.0, 0.0);
    let i = a.cut_left(36.0).center(36.0, 36.0);
    ui.p.circle(i.cx(), i.cy(), 18.0, if on { c.accent } else { c.track });
    ui.p.icon(glyph, i, 16.0, if on { c.on_accent } else { c.text });
    a.cut_left(10.0);
    if let Some(m) = more {
        let b = a.cut_right(22.0);
        ui.p.icon(g::RIGHT, b, 11.0, c.dim);
        if interactive {
            ui.spot(rect(b.x - 6.0, r.y, r.right() - b.x + 6.0, r.h), &format!("{title}: {}", tr("more")), 17.0, m);
        }
    }
    ui.text(title, rect(a.x, a.cy() - 18.0, a.w, 18.0), 13.0, 600, c.text);
    ui.text(sub, rect(a.x, a.cy() + 1.0, a.w, 16.0), 11.5, 400, c.dim);
}

fn small(ui: &mut Ui, r: Rect, glyph: char, label: &str, on: Option<bool>, act: Act, interactive: bool) {
    let c = ui.c;
    let lit = on == Some(true);
    ui.p.fill(r, 15.0, if lit { c.accent } else { c.card });
    ui.p.icon(glyph, rect(r.x, r.y + 9.0, r.w, 24.0), 17.0, if lit { c.on_accent } else { c.text });
    ui.center(label, rect(r.x + 3.0, r.bottom() - 25.0, r.w - 6.0, 16.0), 10.8, 400, if lit { c.on_accent } else { c.dim });
    if interactive {
        let s = ui.spot(r, label, 15.0, act);
        if let Some(v) = on {
            s.role = Role::Toggle(v);
        }
    }
}

fn large_card(ui: &mut Ui, r: Rect, glyph: char, title: &str, sub: &str, on: bool, act: Option<Act>) {
    let c = ui.c;
    ui.p.fill(r, 18.0, if on { c.accent.alpha(0.24) } else { c.card });
    if let Some(act) = act {
        let s = ui.spot(r, title, 18.0, act);
        s.role = Role::Toggle(on);
    }
    let ic = rect(r.x + 14.0, r.y + 14.0, 44.0, 44.0);
    ui.p.circle(ic.cx(), ic.cy(), 22.0, if on { c.accent } else { c.track });
    ui.p.icon(glyph, ic, 20.0, if on { c.on_accent } else { c.text });
    ui.text(title, rect(r.x + 14.0, r.bottom() - 48.0, r.w - 28.0, 20.0), 14.0, 600, c.text);
    if !sub.is_empty() {
        ui.text(sub, rect(r.x + 14.0, r.bottom() - 28.0, r.w - 28.0, 16.0), 11.5, 400, c.dim);
    }
}

pub fn mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Efficiency => tr("Efficiency"),
        Mode::Balanced => tr("Balanced"),
        Mode::Performance => tr("Performance"),
    }
}

fn main(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if st.mixer {
        let mut h = a.cut_top(36.0);
        a.cut_top(12.0);
        ui.icon_button(h.cut_left(34.0).center(32.0, 32.0), g::BACK, tr("Back"), Act::Mixer);
        h.cut_left(8.0);
        ui.text(tr("Volume mixer"), h, 15.0, 600, c.text);
        let mut tiles = a.cut_top(180.0);
        tiles.cut_bottom(8.0);
        ui.out.body = Some((tiles, session_height(st)));
        draw_tray_and_foot(ui, a);
        return;
    }

    if st.quick_edit {
        let mut bar = a.cut_top(EDIT_BAR_H);
        a.cut_top(10.0);
        let done_w = ui.p.measure("Done", 12.5, 600) + 26.0;
        ui.button(bar.cut_right(done_w), None, "Done", Kind::Primary, Act::QuickEdit(false));
        bar.cut_right(8.0);
        let reset_w = ui.p.measure("Reset", 12.5, 600) + 24.0;
        ui.button(bar.cut_right(reset_w), None, "Reset", Kind::Normal, Act::QuickReset);
        ui.text("Edit controls", bar, 14.5, 600, c.text);
    }

    let rows = visible_rows(st);
    let grid_h = rows as f32 * CELL_H + (rows.saturating_sub(1)) as f32 * GRID_GAP;
    let origin = a.cut_top(grid_h);
    let ox = origin.x;
    let oy = grid_top(st);

    // Subtle ghost slots behind the grid while editing (matches Smooth's tile shape).
    if st.quick_edit {
        for r in 0..rows {
            for col in 0..QUICK_COLS {
                let g = local_cell(ox, oy, col, r, 1, 1);
                ui.p.fill(g, 15.0, Color::WHITE.alpha(if c.dark { 0.06 } else { 0.22 }));
            }
        }
    }

    // Live reflow preview: neighbors slide smoothly out of the way while dragging or resizing.
    let items = preview_items(st);

    // Drop target preview highlight while dragging or resizing.
    if let Some(d) = st.quick_drag {
        let ghost = local_cell(ox, oy, d.col, d.row, d.w, d.h);
        let rad = item_radius(ghost, d.w, d.h);
        ui.p.fill(ghost, rad, c.accent.alpha(0.18));
        ui.p.stroke(ghost, rad, 1.8, c.accent.alpha(0.85));
    }

    // Draw all resting controls first (at their fluid animated coordinates while editing).
    for item in items.iter() {
        if st.quick_drag.is_some_and(|d| d.kind == item.kind) {
            continue;
        }
        let target = local_cell(ox, oy, item.col, item.row, item.w, item.h);
        let r = if st.quick_edit { st.quick_anim.get(&item.kind).map_or(target, |&[ax, ay, aw, ah]| rect(ax, ay, aw, ah)) } else { target };
        if st.quick_edit {
            draw_grid_control(ui, item.kind, r, item.w, item.h, false);
        } else {
            draw_item(ui, item.kind, r, item.w, item.h, true);
        }
    }

    // Draw the dragged or resized control last (floating on top, snapping softly to edges).
    if let Some(d) = st.quick_drag {
        let float_r = if d.resize {
            let anchor = local_cell(ox, oy, d.col, d.row, d.w, d.h);
            let max_w = (W - PAD - anchor.x).max(CELL_W);
            let max_h = (oy + grid_h - anchor.y).clamp(CELL_H, CELL_H * 2.0 + GRID_GAP);
            let mut rw = d.raw_w.clamp(CELL_W * 0.85, max_w);
            let mut rh = d.raw_h.clamp(CELL_H * 0.85, max_h);
            if max_w - rw < 10.0 {
                rw = max_w;
            }
            if max_h - rh < 10.0 {
                rh = max_h;
            }
            rect(anchor.x, anchor.y, rw, rh)
        } else {
            let base = local_cell(ox, oy, d.col, d.row, d.w, d.h);
            let min_x = PAD;
            let max_x = W - PAD - base.w;
            let min_y = oy;
            let max_y = oy + grid_h - base.h;
            let mut fx = (d.lx - d.dx).clamp(min_x, max_x);
            let mut fy = (d.ly - d.dy).clamp(min_y, max_y);
            if fx - min_x < 6.0 {
                fx = min_x;
            } else if max_x - fx < 6.0 {
                fx = max_x;
            }
            if fy - min_y < 6.0 {
                fy = min_y;
            } else if max_y - fy < 6.0 {
                fy = max_y;
            }
            rect(fx, fy, base.w, base.h)
        };
        let rad = item_radius(float_r, d.w, d.h);
        ui.p.fill(float_r.inset(-2.0, -2.0).offset(0.0, 4.0), rad + 2.0, Color::BLACK.alpha(0.24));
        draw_grid_control(ui, d.kind, float_r, d.w, d.h, true);
    }

    if st.quick_edit {
        a.cut_top(12.0);
        let btn = a.cut_top(34.0).center(172.0, 34.0);
        ui.button(btn, Some(g::ADD), "Add a Control", Kind::Normal, Act::Open(What::Quick(Quick::Add)));
        return;
    }

    draw_tray_and_foot(ui, a);
}

fn draw_grid_control(ui: &mut Ui, kind: QuickKind, r: Rect, dw: u8, dh: u8, active: bool) {
    let c = ui.c;
    let rad = item_radius(r, dw, dh);
    draw_item(ui, kind, r, dw, dh, false);

    // Soft outer edit border matching Smooth's tile corners.
    ui.p.stroke(r, rad, if active { 2.0 } else { 1.4 }, if active { c.accent } else { Color::WHITE.alpha(if c.dark { 0.36 } else { 0.55 }) });

    // Drag handle over the control body.
    ui.spot(r, kind_label(kind), rad, Act::QuickMove(kind));

    // Top-left circular minus (`−`) badge to remove.
    let (rm_x, rm_y) = (r.x + 5.0, r.y + 5.0);
    ui.p.circle(rm_x, rm_y + 1.0, 11.0, Color::BLACK.alpha(0.22));
    ui.p.circle(rm_x, rm_y, 10.2, if c.dark { smooth_core::color::rgb(0xe5e5ec) } else { Color::WHITE });
    ui.p.fill(rect(rm_x - 4.4, rm_y - 1.1, 8.8, 2.2), 1.1, smooth_core::color::rgb(0x2d2d37));
    ui.spot(rect(rm_x - 13.0, rm_y - 13.0, 26.0, 26.0), &format!("Remove {}", kind_label(kind)), 13.0, Act::QuickRemove(kind));

    // Bottom-right curved corner resize arc hugging the tile corner.
    if QuickItem::sizes(kind).len() > 1 {
        let cx = r.right() - rad;
        let cy = r.bottom() - rad;
        let arc_r = rad + 0.5;
        ui.p.arc(cx, cy, arc_r, 6.5, 0.28, 0.47, Color::BLACK.alpha(0.2));
        ui.p.arc(cx, cy, arc_r, 4.4, 0.28, 0.47, Color::WHITE.alpha(if active { 1.0 } else { 0.86 }));
        ui.spot(rect(r.right() - 26.0, r.bottom() - 26.0, 30.0, 30.0), &format!("Resize {}", kind_label(kind)), 12.0, Act::QuickResize(kind));
    }
}

fn draw_tray_and_foot(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let icons = if st.cfg.quick.tray { tray(st) } else { vec![] };
    if !icons.is_empty() {
        a.cut_top(10.0);
        let mut heading = a.cut_top(28.0).inset(4.0, 0.0);
        let label = tr("Pin icons");
        let width = ui.p.measure(label, 13.0, 600) + 40.0;
        ui.button(heading.cut_right(width), Some(g::PIN), label, Kind::Normal, Act::Open(What::Quick(Quick::Tray)));
        ui.text(tr("In the background"), heading, 12.5, 600, c.dim);
        for row in icons.chunks(TRAY_COLS) {
            for (i, r) in row.iter().zip(a.cut_top(42.0).columns(TRAY_COLS, 0.0)) {
                tray_icon(ui, *i, r.center(38.0, 38.0));
            }
        }
        a.cut_top(8.0);
    }
    a.cut_top(10.0);
    let mut foot = a.cut_top(36.0);
    ui.icon_button(foot.cut_right(36.0), g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power)));
    ui.icon_button(foot.cut_right(36.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    ui.icon_button(foot.cut_right(36.0), g::LOCK, tr("Lock"), Act::Session(Session::Lock));
    ui.icon_button(foot.cut_right(36.0), g::EDIT, "Edit controls", Act::QuickEdit(true)).tip = Some("Edit controls".into());
    if let Some(b) = &st.battery {
        ui.p.icon(battery_glyph(b), foot.cut_left(24.0), 18.0, c.text);
        foot.cut_left(6.0);
        let left = b.minutes.map(|m| format!(" · {}", smooth_core::i18n::span(m as i64 * 60))).unwrap_or_default();
        ui.text(&(smooth_core::i18n::percent(b.percent) + &left), foot, 12.5, 400, c.dim);
    } else if let Some(m) = st.in_use.microphone.first() {
        ui.p.icon(g::MIC, foot.cut_left(20.0), 14.0, c.warn);
        foot.cut_left(6.0);
        ui.text(&tr("{} is listening").replace("{}", &st.app_name(m)), foot, 12.5, 400, c.dim);
    }
}

fn draw_item(ui: &mut Ui, kind: QuickKind, r: Rect, w: u8, h: u8, interactive: bool) {
    let (st, c) = (ui.st, ui.c);
    match kind {
        QuickKind::Brightness => {
            let level = brightness(st, ui.ctx).map_or(0.5, |s| s.level);
            let mon = brightness(st, ui.ctx).map_or(ui.ctx.monitor, |s| s.monitor);
            if w == 1 && h == 2 {
                vertical_capsule(ui, r, level, g::SUN, tr("Brightness"), Slide::Brightness(mon), interactive);
            } else if interactive {
                ui.slider(r.center(r.w, 38.0), level, Some(g::SUN), tr("Brightness"), Slide::Brightness(mon));
            } else {
                ui.p.fill(r, 17.0, c.card);
                let fill_w = (r.w * level).max(38.0);
                ui.p.fill(rect(r.x, r.cy() - 19.0, fill_w, 38.0), 19.0, c.accent);
                ui.p.icon(g::SUN, rect(r.x, r.cy() - 19.0, 38.0, 38.0), 16.0, c.on_accent);
                ui.text(tr("Brightness"), rect(r.x + 44.0, r.y, r.w - 56.0, r.h), 12.5, 600, c.text);
            }
        }
        QuickKind::Volume => {
            let level = if st.sound.muted { 0.0 } else { st.sound.volume };
            if w == 1 && h == 2 {
                vertical_capsule(ui, r, level, volume_glyph(st), tr("Volume"), Slide::Volume, interactive);
            } else if interactive {
                let mut bar = r.center(r.w, 38.0);
                let btn = bar.cut_right(38.0);
                bar.cut_right(6.0);
                ui.slider(bar, level, Some(volume_glyph(st)), tr("Volume"), Slide::Volume);
                let label = tr("Volume mixer");
                let toggle = ui.icon_button(btn, if st.mixer { g::UP } else { g::DOWN }, label, Act::Mixer);
                toggle.role = Role::Toggle(st.mixer);
                toggle.tip = Some(label.into());
            } else {
                ui.p.fill(r, 17.0, c.card);
                let fill_w = (r.w * level).max(38.0);
                ui.p.fill(rect(r.x, r.cy() - 19.0, fill_w, 38.0), 19.0, c.accent);
                ui.p.icon(volume_glyph(st), rect(r.x, r.cy() - 19.0, 38.0, 38.0), 16.0, c.on_accent);
                ui.text(tr("Volume"), rect(r.x + 44.0, r.y, r.w - 56.0, r.h), 12.5, 600, c.text);
            }
        }
        QuickKind::Wifi => {
            let n = &st.net;
            let name = if n.name.is_empty() { tr("Not connected") } else { &n.name };
            let (glyph, title, sub, on, act, more) = match n.wifi {
                Some(on) if n.wireless || n.name.is_empty() => {
                    (if on { net_glyph(st) } else { g::WIFI[0] }, "Wi-Fi", if on { name } else { tr("Off") }, on, Act::Wifi(!on), Some(Act::Open(What::Quick(Quick::Wifi))))
                }
                w => (
                    net_glyph(st),
                    tr("Network"),
                    name,
                    n.online,
                    if w.is_some() { Act::Open(What::Quick(Quick::Wifi)) } else { Act::Url("ms-settings:network".into()) },
                    w.map(|_| Act::Open(What::Quick(Quick::Wifi))),
                ),
            };
            draw_styled_card(ui, r, w, h, glyph, title, sub, on, act, more, interactive);
        }
        QuickKind::Bluetooth => {
            let n = &st.net;
            let bt = n.bluetooth.unwrap_or(false);
            let sub = match n.devices.iter().find(|d| d.connected) {
                _ if n.bluetooth.is_none() => tr("Not available"),
                _ if !bt => tr("Off"),
                Some(d) => &d.name,
                None => tr("On"),
            };
            draw_styled_card(ui, r, w, h, g::BLUETOOTH, "Bluetooth", sub, bt, Act::Bluetooth(!bt), n.bluetooth.map(|_| Act::Open(What::Quick(Quick::Bluetooth))), interactive);
        }
        QuickKind::Sound => {
            let out = st.sound.devices.iter().find(|d| d.id == st.sound.device);
            let glyph = if out.is_some_and(|d| d.headphones) { g::HEADPHONES } else { g::SPEAKER };
            draw_styled_card(
                ui,
                r,
                w,
                h,
                glyph,
                tr("Sound"),
                out.map_or(tr("No output"), |d| &d.name),
                !st.sound.muted && out.is_some(),
                Act::Mute,
                Some(Act::Open(What::Quick(Quick::Sound))),
                interactive,
            );
        }
        QuickKind::Power => {
            let plan = st.mode.map(mode_name).or(st.plans.iter().find(|p| p.active).map(|p| p.name.as_str())).unwrap_or("");
            let saver = st.battery.is_some_and(|b| b.saver) || st.mode == Some(Mode::Efficiency);
            draw_styled_card(
                ui,
                r,
                w,
                h,
                if saver { g::LEAF } else { g::SPEED },
                tr("Power"),
                plan,
                saver,
                Act::Open(What::Quick(Quick::Power)),
                Some(Act::Open(What::Quick(Quick::Power))),
                interactive,
            );
        }
        other => {
            let (gl, label, on, act) = tile_meta(other, st, c.dark);
            if w == 2 && h == 2 {
                large_card(ui, r, gl, label, if on == Some(true) { tr("On") } else { "" }, on == Some(true), interactive.then_some(act));
            } else if w >= 2 {
                wide(ui, r, gl, label, if on == Some(true) { tr("On") } else { "" }, on == Some(true), act, None, interactive);
            } else {
                small(ui, r, gl, label, on, act, interactive);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_styled_card(ui: &mut Ui, r: Rect, w: u8, h: u8, glyph: char, title: &str, sub: &str, on: bool, act: Act, more: Option<Act>, interactive: bool) {
    if w == 1 && h == 1 {
        small(ui, r, glyph, title, Some(on), act, interactive);
    } else if w == 2 && h == 2 {
        large_card(ui, r, glyph, title, sub, on, interactive.then_some(act));
    } else {
        wide(ui, r, glyph, title, sub, on, act, more, interactive);
    }
}

/// Tall vertical capsule slider matching Smooth's theme for `1×2` Brightness / Volume.
fn vertical_capsule(ui: &mut Ui, r: Rect, value: f32, glyph: char, label: &str, slide: Slide, interactive: bool) {
    let c = ui.c;
    let v = value.clamp(0.0, 1.0);
    let rad = 17.0;
    ui.p.fill(r, rad, c.track);
    if v > 0.005 {
        let fill_h = r.h * v;
        ui.p.clip(rect(r.x, r.bottom() - fill_h, r.w, fill_h));
        ui.p.fill(r, rad, c.accent);
        ui.p.unclip();
    }
    let ic = rect(r.x, r.bottom() - 42.0, r.w, 28.0);
    ui.p.icon(glyph, ic, 18.0, if v > 0.22 { c.on_accent } else { c.text });
    if interactive {
        let s = ui.spot(r, label, rad, Act::Slide(slide));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
}

fn kind_label(k: QuickKind) -> &'static str {
    match k {
        QuickKind::Wifi => "Wi-Fi",
        QuickKind::Bluetooth => "Bluetooth",
        QuickKind::Sound => tr("Sound"),
        QuickKind::Power => tr("Power"),
        QuickKind::Brightness => tr("Brightness"),
        QuickKind::Volume => tr("Volume"),
        QuickKind::Quiet => tr("Quiet"),
        QuickKind::Focus => tr("Focus"),
        QuickKind::Theme => "Theme",
        QuickKind::Screenshot => tr("Screenshot"),
        QuickKind::ColorPicker => tr("Colour picker"),
        QuickKind::NightLight => tr("Night light"),
        QuickKind::Cast => tr("Cast"),
        QuickKind::Accessibility => tr("Accessibility"),
        QuickKind::AirplaneMode => "Airplane",
        QuickKind::Hotspot => "Hotspot",
        QuickKind::EnergySaver => "Energy saver",
        QuickKind::Project => "Project",
        QuickKind::NearbyShare => "Nearby",
        QuickKind::Vpn => "VPN",
        QuickKind::LiveCaptions => "Captions",
        QuickKind::RotationLock => "Rotation",
        QuickKind::TouchKeyboard => "Keyboard",
        QuickKind::Magnifier => "Magnifier",
        QuickKind::Camera => "Camera",
        QuickKind::Settings => tr("Settings"),
        QuickKind::TaskManager => "Task Manager",
        QuickKind::Clipboard => "Clipboard",
        QuickKind::Lock => tr("Lock"),
        QuickKind::Sleep => "Sleep",
        QuickKind::Explorer => "Files",
    }
}

fn kind_glyph(k: QuickKind, dark: bool) -> char {
    match k {
        QuickKind::Wifi => g::WIFI[4],
        QuickKind::Bluetooth => g::BLUETOOTH,
        QuickKind::Sound => g::SPEAKER,
        QuickKind::Power => g::SPEED,
        QuickKind::Brightness => g::SUN,
        QuickKind::Volume => g::SPEAKER,
        QuickKind::Quiet => g::BELL,
        QuickKind::Focus => g::FOCUS,
        QuickKind::Theme => {
            if dark {
                g::MOON
            } else {
                g::BRUSH
            }
        }
        QuickKind::Screenshot => g::PICTURE,
        QuickKind::ColorPicker => g::PICKER,
        QuickKind::NightLight => g::NIGHT,
        QuickKind::Cast => g::CAST,
        QuickKind::Accessibility => g::ACCESS,
        QuickKind::AirplaneMode => '\u{E709}',
        QuickKind::Hotspot => '\u{EC3F}',
        QuickKind::EnergySaver => g::LEAF,
        QuickKind::Project => g::SCREEN,
        QuickKind::NearbyShare => '\u{E72D}',
        QuickKind::Vpn => g::SHIELD,
        QuickKind::LiveCaptions => '\u{E7F0}',
        QuickKind::RotationLock => '\u{E755}',
        QuickKind::TouchKeyboard => g::KEYBOARD,
        QuickKind::Magnifier => g::SEARCH,
        QuickKind::Camera => g::CAMERA,
        QuickKind::Settings => g::SETTINGS,
        QuickKind::TaskManager => g::SPEED,
        QuickKind::Clipboard => g::STASH,
        QuickKind::Lock => g::LOCK,
        QuickKind::Sleep => g::MOON,
        QuickKind::Explorer => g::FOLDER,
    }
}

fn tile_meta(t: QuickKind, st: &State, dark: bool) -> (char, &'static str, Option<bool>, Act) {
    let focus = st.timer.as_ref().is_some_and(|x| x.focus);
    match t {
        QuickKind::Quiet => (g::BELL, tr("Quiet"), Some(st.cfg.alerts.do_not_disturb), Act::Set(Rc::new(|c| c.alerts.do_not_disturb ^= true))),
        QuickKind::Focus => (g::FOCUS, tr("Focus"), Some(focus), if focus { Act::TimerStop } else { Act::Focus }),
        QuickKind::Theme => (
            g::BRUSH,
            if dark { tr("Dark") } else { tr("Light") },
            Some(dark),
            Act::Set(Rc::new(move |c| c.look.theme = if dark { smooth_core::config::Theme::Light } else { smooth_core::config::Theme::Dark })),
        ),
        QuickKind::Screenshot => (g::PICTURE, tr("Screenshot"), None, Act::Url("ms-screenclip:".into())),
        QuickKind::ColorPicker => (g::PICKER, tr("Colour picker"), None, Act::ColorPicker),
        QuickKind::NightLight => (g::NIGHT, tr("Night light"), None, Act::Url("ms-settings:nightlight".into())),
        QuickKind::Cast => (g::CAST, tr("Cast"), None, Act::Url("ms-settings-connectabledevices:devicediscovery".into())),
        QuickKind::Accessibility => (g::ACCESS, tr("Accessibility"), None, Act::Url("ms-settings:easeofaccess".into())),
        QuickKind::AirplaneMode => {
            let has_radio = st.net.wifi.is_some() || st.net.bluetooth.is_some();
            let on = has_radio && st.net.wifi != Some(true) && st.net.bluetooth != Some(true);
            let act = if has_radio { Act::AirplaneMode(!on) } else { Act::Url("ms-settings:network-airplanemode".into()) };
            ('\u{E709}', "Airplane", has_radio.then_some(on), act)
        }
        QuickKind::Hotspot => ('\u{EC3F}', "Hotspot", None, Act::Url("ms-settings:network-mobilehotspot".into())),
        QuickKind::EnergySaver => {
            let saver = st.battery.is_some_and(|b| b.saver) || st.mode == Some(Mode::Efficiency);
            let act = if st.mode.is_some() { Act::Mode(if st.mode == Some(Mode::Efficiency) { Mode::Balanced } else { Mode::Efficiency }) } else { Act::Url("ms-settings:batterysaver".into()) };
            (g::LEAF, "Energy saver", Some(saver), act)
        }
        QuickKind::Project => (g::SCREEN, "Project", None, Act::Url("DisplaySwitch.exe".into())),
        QuickKind::NearbyShare => ('\u{E72D}', "Nearby", None, Act::Url("ms-settings:crossdevice".into())),
        QuickKind::Vpn => (g::SHIELD, "VPN", None, Act::Url("ms-settings:network-vpn".into())),
        QuickKind::LiveCaptions => ('\u{E7F0}', "Captions", None, Act::Url("ms-settings:easeofaccess-closedcaptioning".into())),
        QuickKind::RotationLock => ('\u{E755}', "Rotation", None, Act::Url("ms-settings:display".into())),
        QuickKind::TouchKeyboard => (g::KEYBOARD, "Keyboard", None, Act::Url("ms-settings:easeofaccess-keyboard".into())),
        QuickKind::Magnifier => (g::SEARCH, "Magnifier", None, Act::Url("magnify.exe".into())),
        QuickKind::Camera => (g::CAMERA, "Camera", None, Act::Url("ms-settings:privacy-webcam".into())),
        QuickKind::Settings => (g::SETTINGS, tr("Settings"), None, Act::Open(What::Settings(Page::General))),
        QuickKind::TaskManager => (g::SPEED, "Task Manager", None, Act::Url("taskmgr.exe".into())),
        QuickKind::Clipboard => (g::STASH, "Clipboard", None, Act::Open(What::Clips)),
        QuickKind::Lock => (g::LOCK, tr("Lock"), None, Act::Session(Session::Lock)),
        QuickKind::Sleep => (g::MOON, "Sleep", None, Act::Session(Session::Sleep)),
        QuickKind::Explorer => (g::FOLDER, "Files", None, Act::Url("explorer.exe".into())),
        other => (kind_glyph(other, dark), kind_label(other), None, Act::None),
    }
}

fn wifi(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.wifi.unwrap_or(false);
    head(ui, &mut a, "Wi-Fi", st.net.wifi.map(|on| (on, Act::Wifi(!on))));
    let mut foot = a.cut_bottom(36.0);
    if on {
        let refresh = foot.cut_left(132.0);
        foot.cut_left(8.0);
        if st.net.scanning {
            ui.button(refresh, None, tr("Refreshing…"), Kind::Quiet, Act::None).glow = None;
        } else {
            ui.button(refresh, Some(g::REFRESH), tr("Refresh"), Kind::Normal, Act::RefreshWifi);
        }
    }
    ui.button(foot, None, tr("Network settings"), Kind::Normal, Act::Url("ms-settings:network-wifi".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::WIFI[0], tr("Wi-Fi is off"), "");
    } else if st.net.blocked {
        ui.empty(rect(a.x, a.y, a.w, a.h - 40.0), g::PLACE, tr("Windows hides the network list"), tr("Allow location access for desktop apps"));
        ui.button(rect(a.cx() - 90.0, a.bottom() - 110.0, 180.0, 34.0), None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-location".into()));
    } else if st.net.networks.is_empty() {
        ui.empty(a, g::WIFI[4], tr("Looking for networks…"), "");
    } else {
        let ask = st.wifi_ask.is_some() as u8 as f32 * 46.0;
        ui.out.body = Some((a, st.net.networks.len() as f32 * 48.0 + ask));
    }
}

fn bluetooth(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.bluetooth.unwrap_or(false);
    head(ui, &mut a, "Bluetooth", st.net.bluetooth.map(|on| (on, Act::Bluetooth(!on))));
    let foot = a.cut_bottom(36.0);
    ui.button(foot, Some(g::ADD), tr("Devices"), Kind::Normal, Act::Url("ms-settings:bluetooth".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::BLUETOOTH, tr("Bluetooth is off"), "");
    } else if st.net.devices.is_empty() {
        ui.empty(a, g::BLUETOOTH, tr("No paired devices"), "");
    } else {
        ui.out.body = Some((a, st.net.devices.len() as f32 * 48.0));
    }
}

fn power(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, tr("Power"), None);
    if let Some(b) = &st.battery {
        let mut r = a.cut_top(64.0);
        a.cut_top(12.0);
        ui.card(r);
        r = r.inset(16.0, 0.0);
        let ring = r.cut_left(44.0);
        let col = if b.percent <= 15 && !b.plugged { c.bad } else { c.good };
        ui.p.ring(ring.cx(), ring.cy(), 18.0, 4.5, b.percent as f32 / 100.0, col, c.track);
        r.cut_left(12.0);
        ui.text(&smooth_core::i18n::percent(b.percent), rect(r.x, r.cy() - 21.0, r.w, 22.0), 17.0, 600, c.text);
        let sub = if b.charging {
            tr("Charging").to_string()
        } else if b.plugged {
            tr("Plugged in").to_string()
        } else {
            b.minutes.map_or(tr("On battery").to_string(), |m| tr("{} left").replace("{}", &smooth_core::i18n::span(m as i64 * 60)))
        };
        ui.text(&sub, rect(r.x, r.cy() + 2.0, r.w, 18.0), 12.5, 400, c.dim);
    }
    if let Some(m) = st.mode {
        ui.text(tr("Mode"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
        let items: Vec<_> = [Mode::Efficiency, Mode::Balanced, Mode::Performance].into_iter().map(|x| (mode_name(x).to_string(), x == m, Act::Mode(x))).collect();
        ui.segments(a.cut_top(40.0), &items);
        a.cut_top(12.0);
    }
    ui.text(tr("Plan"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
    for p in &st.plans {
        let r = a.cut_top(42.0).inset(0.0, 2.0);
        choice(ui, r, &p.name, p.active, Act::Plan(p.id));
    }
    a.cut_top(8.0);
    ui.button(a.cut_top(36.0), None, tr("Power settings"), Kind::Normal, Act::Url("ms-settings:powersleep".into()));
}

fn choice(ui: &mut Ui, r: Rect, label: &str, on: bool, act: Act) {
    let c = ui.c;
    ui.p.fill(r, 12.0, if on { c.accent.alpha(0.22) } else { c.card });
    let mut a = r.inset(14.0, 0.0);
    if on {
        ui.p.icon(g::CHECK, a.cut_right(20.0), 13.0, c.accent);
    }
    ui.text(label, a, 13.0, if on { 600 } else { 400 }, c.text);
    ui.spot(r, label, 12.0, act).role = Role::Radio(on);
}

pub fn body(ui: &mut Ui, q: Quick) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    match q {
        Quick::Add => {
            for &kind in QuickKind::ALL.iter().filter(|k| !st.cfg.quick.contains(**k)) {
                let r = a.cut_top(48.0).inset(0.0, 2.0);
                let label = kind_label(kind);
                ui.p.fill(r, 13.0, c.card);
                let mut row = r.inset(12.0, 0.0);
                ui.p.icon(kind_glyph(kind, c.dark), row.cut_left(24.0), 16.0, c.text);
                row.cut_left(10.0);
                let add = row.cut_right(26.0).center(22.0, 22.0);
                ui.p.circle(add.cx(), add.cy(), 10.5, c.good);
                ui.p.icon(g::ADD, add, 11.0, Color::WHITE);
                ui.text(label, row, 13.0, 500, c.text);
                ui.spot(r, &format!("Add {label}"), 13.0, Act::QuickAdd(kind));
            }
        }
        Quick::Tray => {
            for i in tray(st) {
                let r = a.cut_top(46.0).inset(0.0, 2.0);
                let key = st.tray[i].pin_key.clone();
                let label = tray_label(st, i);
                let on = st.cfg.bar.tray_pins.contains(&key);
                ui.p.fill(r, 13.0, c.card);
                ui.toggle(r, 12.0, 13.0, on, &label, toggle_pin(key));
                let mut row = r.inset(12.0, 0.0);
                ui.picture(&IconRef::File(format!("tray:{i}")), row.cut_left(22.0).center(16.0, 16.0));
                row.cut_left(10.0);
                row.cut_right(54.0);
                ui.text(&label, row, 13.0, 500, c.text);
            }
        }
        Quick::Wifi => {
            for w in &st.net.networks {
                let r = a.cut_top(48.0).inset(0.0, 2.0);
                let ask = w.secure && !w.known;
                ui.spot(r, &w.ssid, 12.0, if w.connected { Act::Disconnect } else { Act::Connect(w.ssid.clone(), ask) }).role = Role::Radio(w.connected);
                let mut r = r.inset(12.0, 0.0);
                ui.p.icon(g::WIFI[(w.signal as usize / 25).clamp(1, 4)], r.cut_left(20.0), 16.0, if w.connected { c.accent } else { c.text });
                r.cut_left(12.0);
                if w.secure {
                    ui.p.icon(g::LOCK, r.cut_right(18.0), 11.0, c.faint);
                }
                if w.connected {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                    ui.text(tr("Connected"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.dim);
                } else if st.net.failed.as_deref() == Some(&w.ssid) {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 400, c.text);
                    ui.text(tr("Could not connect"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.warn);
                } else {
                    ui.text(&w.ssid, r, 13.0, 400, c.text);
                }
                if st.wifi_ask.as_deref() == Some(&w.ssid) {
                    let mut f = a.cut_top(46.0).inset(0.0, 4.0);
                    ui.button(f.cut_right(90.0), None, tr("Connect"), Kind::Primary, Act::Submit(Field::WifiPassword));
                    f.cut_right(8.0);
                    ui.field(f, Field::WifiPassword, tr("Password"), Some(g::KEY), 13.0);
                }
            }
        }
        Quick::Bluetooth => {
            for d in &st.net.devices {
                let mut r = a.cut_top(48.0).inset(12.0, 2.0);
                ui.p.icon(g::BLUETOOTH, r.cut_left(20.0), 15.0, if d.connected { c.accent } else { c.dim });
                r.cut_left(12.0);
                if let Some(b) = d.battery {
                    ui.right(&smooth_core::i18n::percent(b), r.cut_right(44.0), 12.5, 600, c.dim);
                }
                ui.text(&d.name, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                ui.text(if d.connected { tr("Connected") } else { tr("Paired") }, rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.dim);
            }
        }
        Quick::Sound => {
            ui.text(tr("Play through"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            for d in &st.sound.devices {
                let r = a.cut_top(44.0).inset(0.0, 2.0);
                choice(ui, r, &d.name, d.id == st.sound.device, Act::Output(d.id.clone()));
            }
            a.cut_top(12.0);
            ui.text(tr("Apps"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            a.cut_top(4.0);
            sessions(ui, a);
        }
        Quick::Main if st.mixer => sessions(ui, a),
        _ => {}
    }
}

fn session_height(st: &State) -> f32 {
    st.sound.sessions.len().max(1) as f32 * 56.0
}

fn sessions(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if st.sound.sessions.is_empty() {
        ui.text(tr("Nothing is playing"), a.cut_top(40.0).inset(4.0, 0.0), 13.0, 400, c.faint);
    }
    for s in &st.sound.sessions {
        let mut r = a.cut_top(56.0).inset(4.0, 2.0);
        let name = if s.exe.is_empty() { tr("System sounds").to_string() } else { st.app_name(&s.exe) };
        let i = r.cut_left(32.0).center(30.0, 30.0);
        if s.exe.is_empty() {
            ui.p.icon(g::SPEAKER, i, 18.0, c.dim);
        } else {
            ui.picture(&IconRef::App(s.exe.clone()), i);
        }
        ui.spot(i, &format!("{} {name}", if s.muted { tr("Unmute") } else { tr("Mute") }), 9.0, Act::MuteApp(s.exe.clone(), !s.muted)).role = Role::Toggle(s.muted);
        r.cut_left(12.0);
        let mut top = r.cut_top(24.0);
        ui.right(&if s.muted { tr("Muted").to_string() } else { percent(s.volume) }, top.cut_right(64.0), 11.5, 400, c.dim);
        ui.text(&name, top, 12.5, 600, c.text);
        let line = r.cut_top(18.0);
        let v = if s.muted { 0.0 } else { s.volume };
        let b = rect(line.x, line.cy() - 3.0, line.w, 6.0);
        ui.p.fill(b, 3.0, c.track);
        ui.p.fill(rect(b.x, b.y, (b.w * v).max(6.0), 6.0), 3.0, c.accent);
        ui.p.circle(b.x + 6.0 + (b.w - 12.0) * v, b.cy(), 7.0, c.accent.mix(c.text, 0.35));
        let s = ui.spot(line, &name, 0.0, Act::Slide(Slide::App(s.exe.clone())));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixer_keeps_volume_and_tray_in_place() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let closed = size(&st, ctx, Quick::Main);
        assert!(closed.1 > 200.0);
        assert_eq!(session_height(&st), 56.0);
        st.mixer = true;
        let open = size(&st, ctx, Quick::Main);
        assert!(open.1 > 200.0);
        st.sound.sessions = vec![smooth_platform::audio::Session { exe: String::new(), volume: 0.5, muted: false, playing: true }; 10];
        assert_eq!(size(&st, ctx, Quick::Main), open);
        assert_eq!(session_height(&st), 560.0);
    }
}
