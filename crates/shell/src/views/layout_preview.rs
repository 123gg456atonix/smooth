//! Visual mini-screen layout preset picker for Settings -> Bar.
//!
//! All geometry derives from named constants and every colour comes from `Palette` (`ui.c`).
use crate::state::Act;
use crate::ui::{g, Ui};
use smooth_core::config::{Backing, Edge, Layout};
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use std::rc::Rc;

const CARD_HEIGHT: f32 = 122.0;
const CARD_GAP: f32 = 12.0;
const CARD_RADIUS: f32 = 14.0;
const CARD_PAD_X: f32 = 14.0;
const CARD_PAD_Y: f32 = 12.0;
const LABEL_ROW_H: f32 = 22.0;
const LABEL_TOP_GAP: f32 = 8.0;

const FRAME_RADIUS: f32 = 8.0;
const FRAME_BORDER: f32 = 1.0;
const SELECTED_BORDER: f32 = 1.8;
const SCREEN_PAD: f32 = 6.0;
const STRIP_THICKNESS: f32 = 12.0;
const STRIP_RADIUS: f32 = 5.0;
const PILL_LEN_H: f32 = 34.0;
const APPS_LEN_H: f32 = 44.0;
const STATUS_LEN_H: f32 = 28.0;
const UNIT_RADIUS: f32 = 3.5;
const UNIT_INSET: f32 = 2.5;
const UNIT_GAP: f32 = 4.0;
const UPRIGHT_APPS_RATIO: f32 = 0.34;
const UPRIGHT_PILL_RATIO: f32 = 0.24;
const UPRIGHT_STATUS_RATIO: f32 = 0.20;
const UPRIGHT_GAP: f32 = 2.5;
const CHECK_BADGE_SIZE: f32 = 18.0;
const CHECK_ICON_SIZE: f32 = 11.0;

const SELECTED_WASH_ALPHA: f32 = 0.12;
const UNSELECTED_SCREEN_ALPHA: f32 = 0.45;
const STRIP_BACKING_ALPHA: f32 = 0.28;
const ISLAND_ALPHA: f32 = 0.18;
const DOT_ALPHA: f32 = 0.72;
const FRAME_STROKE_ALPHA: f32 = 0.65;

/// Total vertical height consumed by the side-by-side picker row.
pub const HEIGHT: f32 = CARD_HEIGHT;

struct Preset<'a> {
    layout: Layout,
    title: &'a str,
    subtitle: &'a str,
    selected: bool,
    edge: Edge,
    backing: Backing,
}

/// Draws the interactive side-by-side `Layout::Middle` vs `Layout::Windows` card picker.
pub fn draw(ui: &mut Ui, row: Rect, current: Option<Layout>, edge: Edge, backing: Backing) {
    let presets: [(Layout, &str, &str); 2] = [(Layout::Middle, tr("Middle"), tr("Islands grouped together")), (Layout::Windows, tr("As in Windows"), tr("Apps left, status right"))];
    let card_w = ((row.w - CARD_GAP) * 0.5).floor();
    for (idx, (layout, title, subtitle)) in presets.iter().enumerate() {
        let card = rect(row.x + idx as f32 * (card_w + CARD_GAP), row.y, card_w, row.h);
        draw_card(ui, card, Preset { layout: *layout, title, subtitle, selected: current == Some(*layout), edge, backing });
    }
}

fn draw_card(ui: &mut Ui, card: Rect, p: Preset<'_>) {
    let Preset { layout, title, subtitle, selected, edge, backing } = p;
    let c = ui.c;
    let fill = if selected { c.card.mix(c.accent, SELECTED_WASH_ALPHA) } else { c.card };
    ui.p.fill(card, CARD_RADIUS, fill);
    let border_col = if selected { c.accent } else { c.line };
    let border_w = if selected { SELECTED_BORDER } else { FRAME_BORDER };
    ui.p.stroke(card, CARD_RADIUS, border_w, border_col);

    let inner = card.inset(CARD_PAD_X, CARD_PAD_Y);
    let preview_h = (inner.h - LABEL_ROW_H - LABEL_TOP_GAP - 14.0).max(40.0);
    let screen = rect(inner.x, inner.y, inner.w, preview_h);
    draw_mini_screen(ui, screen, layout, edge, backing, selected);

    let text_y = screen.bottom() + LABEL_TOP_GAP;
    let title_w = inner.w - if selected { CHECK_BADGE_SIZE + UNIT_GAP } else { 0.0 };
    ui.text(title, rect(inner.x, text_y, title_w, LABEL_ROW_H), 13.0, 600, c.text);
    ui.text(subtitle, rect(inner.x, text_y + LABEL_ROW_H - 4.0, inner.w, 16.0), 11.5, 400, c.dim);

    if selected {
        let badge = rect(inner.right() - CHECK_BADGE_SIZE, text_y + 2.0, CHECK_BADGE_SIZE, CHECK_BADGE_SIZE);
        ui.p.circle(badge.cx(), badge.cy(), CHECK_BADGE_SIZE * 0.5, c.accent);
        ui.p.icon(g::CHECK, badge, CHECK_ICON_SIZE, c.on_accent);
    }

    let to = layout;
    ui.spot(card, title, CARD_RADIUS, Act::Set(Rc::new(move |cfg| cfg.bar.arrange(to))));
}

fn draw_mini_screen(ui: &Ui, screen: Rect, layout: Layout, edge: Edge, backing: Backing, selected: bool) {
    let c = ui.c;
    let bg = if selected { c.track } else { c.track.alpha(UNSELECTED_SCREEN_ALPHA) };
    ui.p.fill(screen, FRAME_RADIUS, bg);
    ui.p.stroke(screen, FRAME_RADIUS, FRAME_BORDER, c.line.alpha(FRAME_STROKE_ALPHA));

    let upright = edge.upright();
    let strip = match edge {
        Edge::Bottom => rect(screen.x + SCREEN_PAD, screen.bottom() - SCREEN_PAD - STRIP_THICKNESS, screen.w - SCREEN_PAD * 2.0, STRIP_THICKNESS),
        Edge::Top => rect(screen.x + SCREEN_PAD, screen.y + SCREEN_PAD, screen.w - SCREEN_PAD * 2.0, STRIP_THICKNESS),
        Edge::Left => rect(screen.x + SCREEN_PAD, screen.y + SCREEN_PAD, STRIP_THICKNESS, screen.h - SCREEN_PAD * 2.0),
        Edge::Right => rect(screen.right() - SCREEN_PAD - STRIP_THICKNESS, screen.y + SCREEN_PAD, STRIP_THICKNESS, screen.h - SCREEN_PAD * 2.0),
    };

    if backing != Backing::Off {
        ui.p.fill(strip, STRIP_RADIUS, c.text.alpha(STRIP_BACKING_ALPHA));
    }

    let span = if upright { strip.h } else { strip.w };
    let gap = if upright { UPRIGHT_GAP } else { UNIT_GAP };
    let (pill_len, apps_len, status_len) =
        if upright { ((span * UPRIGHT_PILL_RATIO).max(6.0), (span * UPRIGHT_APPS_RATIO).max(8.0), (span * UPRIGHT_STATUS_RATIO).max(6.0)) } else { (PILL_LEN_H, APPS_LEN_H, STATUS_LEN_H) };
    let unit = |along: f32, len: f32| -> Rect {
        if upright {
            rect(strip.x + UNIT_INSET, strip.y + along, strip.w - UNIT_INSET * 2.0, len)
        } else {
            rect(strip.x + along, strip.y + UNIT_INSET, len, strip.h - UNIT_INSET * 2.0)
        }
    };

    let (apps, pill, status) = match layout {
        Layout::Middle => {
            let total = apps_len + gap + pill_len + gap + status_len;
            let start = (span - total) * 0.5;
            (unit(start, apps_len), unit(start + apps_len + gap, pill_len), unit(start + apps_len + pill_len + gap * 2.0, status_len))
        }
        Layout::Windows => {
            let pill_start = (span - pill_len) * 0.5;
            (unit(0.0, apps_len), unit(pill_start, pill_len), unit(span - status_len, status_len))
        }
    };

    let island_col = c.text.alpha(ISLAND_ALPHA);
    let dot_col = c.dim.alpha(DOT_ALPHA);
    ui.p.fill(apps, UNIT_RADIUS, island_col);
    ui.p.fill(status, UNIT_RADIUS, island_col);
    ui.p.fill(pill, UNIT_RADIUS, c.accent);

    // Subtle app and status dots inside the mini islands so users recognize each group at a glance.
    let dot_size = (STRIP_THICKNESS - UNIT_INSET * 2.0) * 0.5;
    for i in 0..3 {
        let off = (i as f32 + 1.0) / 4.0;
        let cx = if upright { apps.cx() } else { apps.x + apps.w * off };
        let cy = if upright { apps.y + apps.h * off } else { apps.cy() };
        ui.p.circle(cx, cy, dot_size * 0.5, dot_col);
    }
    for i in 0..2 {
        let off = (i as f32 + 1.0) / 3.0;
        let cx = if upright { status.cx() } else { status.x + status.w * off };
        let cy = if upright { status.y + status.h * off } else { status.cy() };
        ui.p.circle(cx, cy, dot_size * 0.45, dot_col);
    }
}
