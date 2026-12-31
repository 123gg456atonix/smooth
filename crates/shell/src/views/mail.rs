//! Mail inbox, multi-provider onboarding, guided Gmail App Password setup, and message reader.
//! Designed after the Refract Mail flow: clean dark rounded cards, fanned provider tiles,
//! 3-step guided Gmail setup with a 16-slot green meter, and Windows Vault credential storage.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::{Align, TextStyle};
use smooth_compose::Bitmap;
use smooth_core::color::{rgb, Color};
use smooth_core::i18n::tr;
use smooth_core::mail::{
    app_password_progress, avatar_color, format_time, group_label, Draft, MailBlock, MailFilter, MailItem, Provider,
    GOOGLE_TWO_STEP_URL,
};
use smooth_core::{rect, Rect};
use std::rc::Rc;
use std::sync::OnceLock;

pub const W: f32 = 400.0;
const PAD: f32 = 16.0;
const MSG_ROW: f32 = 58.0;
const GROUP_H: f32 = 26.0;

// Official multicolor provider accents.
const G_BLUE: u32 = 0x4285F4;
const G_RED: u32 = 0xEA4335;
const G_DARK_RED: u32 = 0xC5221F;
const G_YELLOW: u32 = 0xFBBC05;
const G_GREEN: u32 = 0x34A853;
const TILE_BLUE: u32 = 0x2079FF;
const TILE_BLUE_LIGHT: u32 = 0x3E95FF;
const TILE_PURPLE: u32 = 0x7A47E2;
const TILE_PURPLE_LIGHT: u32 = 0x9969F8;
const SKY_CONNECT: u32 = 0x4EB8F5;
const HERO_GLOW: u32 = 0x1D3660;

const OPEN_OUT: char = '\u{E8A7}';
const REPLY_ICON: char = '\u{E97A}';
const SEND_ICON: char = '\u{E724}';
const SAVE_ICON: char = '\u{E74E}';
const STEP_BLUE: u32 = 0x3D98CE;
const STEP_HALO: u32 = 0x4EB8F5;
const BODY_PAD_X: f32 = 12.0;
const BODY_PAD_Y: f32 = 10.0;

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let max_h = (ctx.h - 90.0).max(320.0);
    let h = match &st.mail.screen {
        MailScreen::Inbox if st.mail.accounts.is_empty() => 214.0,
        MailScreen::Inbox => {
            let content = inbox_rows_height(st).clamp(160.0, 420.0);
            PAD * 2.0 + 42.0 + 38.0 + content
        }
        MailScreen::Accounts => {
            let mut h = PAD * 2.0 + 36.0; // header
            if !st.mail.accounts.is_empty() {
                h += 24.0 + st.mail.accounts.len().min(3) as f32 * 56.0 + 12.0;
            }
            let email = st.draft(Field::MailEmail);
            let provider = Provider::detect(&email);
            let is_gmail_mode = email.trim().is_empty() || provider.is_google();
            let extra_server = !is_gmail_mode && st.mail.custom_server;
            let extra_outlook = provider == Provider::Outlook;
            h += if is_gmail_mode {
                320.0
            } else {
                372.0 + if extra_outlook { 28.0 } else { 0.0 } + if extra_server { 46.0 } else { 0.0 }
            };
            if st.mail.error.is_some() {
                h += 38.0;
            }
            h
        }
        MailScreen::GmailSteps(_) => {
            let mut h = PAD * 2.0 + 38.0 + 344.0 + 10.0 + 54.0;
            if st.mail.error.is_some() {
                h += 36.0;
            }
            h
        }
        MailScreen::Message(_) => 540.0,
        MailScreen::Compose { .. } => {
            let mut h = 472.0;
            if st.mail.error.is_some() {
                h += 30.0;
            }
            h
        }
    };
    (W, h.min(max_h))
}

fn inbox_rows_height(st: &State) -> f32 {
    if st.mail.filter == MailFilter::Drafts {
        if st.mail.drafts.is_empty() {
            return 160.0;
        }
        return st.mail.drafts.len() as f32 * MSG_ROW + 8.0;
    }
    let visible = st.mail.visible();
    if visible.is_empty() {
        return 160.0;
    }
    let mut h = 0.0;
    let mut last_group = "";
    for m in visible {
        let g = group_label(m.timestamp, st.now);
        if g != last_group {
            h += GROUP_H;
            last_group = g;
        }
        h += MSG_ROW;
    }
    h + 8.0
}

fn blend_px(buf: &mut [u8], w: usize, h: usize, x: usize, y: usize, col: u32, a: f32) {
    if x >= w || y >= h || a <= 0.0 {
        return;
    }
    let a = a.clamp(0.0, 1.0);
    let i = (y * w + x) * 4;
    let dst_a = buf[i + 3] as f32 / 255.0;
    let out_a = a + dst_a * (1.0 - a);
    if out_a <= 0.0001 {
        return;
    }
    let sr = ((col >> 16) & 0xFF) as f32 / 255.0;
    let sg = ((col >> 8) & 0xFF) as f32 / 255.0;
    let sb = (col & 0xFF) as f32 / 255.0;
    let dr = buf[i + 2] as f32 / 255.0;
    let dg = buf[i + 1] as f32 / 255.0;
    let db = buf[i] as f32 / 255.0;
    let mix = |sc: f32, dc: f32| ((sc * a + dc * dst_a * (1.0 - a)) / out_a * 255.0).round() as u8;
    buf[i] = mix(sb, db);
    buf[i + 1] = mix(sg, dg);
    buf[i + 2] = mix(sr, dr);
    buf[i + 3] = (out_a * 255.0).round() as u8;
}

fn lerp_rgb(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |shift: u32| {
        let ca = ((a >> shift) & 0xFF) as f32;
        let cb = ((b >> shift) & 0xFF) as f32;
        (ca + (cb - ca) * t).round() as u32
    };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

fn sd_rounded_box(px: f32, py: f32, half_w: f32, half_h: f32, r: f32) -> f32 {
    let qx = px.abs() - half_w + r;
    let qy = py.abs() - half_h + r;
    let out = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    out + qx.max(qy).min(0.0) - r
}

fn sd_segment(px: f32, py: f32, x0: f32, y0: f32, x1: f32, y1: f32) -> f32 {
    let (dx, dy) = (x1 - x0, y1 - y0);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { ((px - x0) * dx + (py - y0) * dy) / len2 } else { 0.0 }.clamp(0.0, 1.0);
    ((px - (x0 + dx * t)).powi(2) + (py - (y0 + dy * t)).powi(2)).sqrt()
}

/// Evaluates the exact official Gmail folded-ribbon "M" inside normalized coordinates [-0.5..0.5].
fn gmail_m_sample(nx: f32, ny: f32) -> Option<(u32, f32)> {
    // Aspect ratio matches Google's crisp wide M mark.
    let half_w = 0.36;
    let top_y = -0.22;
    let bot_y = 0.255;
    let arm_w = 0.145;
    let v_mid_y = 0.055;
    let top_r = 0.055;
    let aa = 0.012;

    // Slight soft edge for anti-aliasing.
    let cov = |d: f32| (0.5 - d / aa).clamp(0.0, 1.0);

    // Check left/right vertical pillars (blue left, green right, flat bottom edge).
    let pillar_y_ok = ny >= top_y && ny <= bot_y + aa;
    let lp_d = sd_rounded_box(nx - (-half_w + arm_w * 0.5), ny - ((top_y + bot_y) * 0.5), arm_w * 0.5, (bot_y - top_y) * 0.5, 0.018);
    let rp_d = sd_rounded_box(nx - (half_w - arm_w * 0.5), ny - ((top_y + bot_y) * 0.5), arm_w * 0.5, (bot_y - top_y) * 0.5, 0.018);

    // Center V strokes (thick crisp mitered ribbon).
    let stroke_r = arm_w * 0.49;
    let ld = sd_segment(nx, ny, -half_w + top_r * 1.15, top_y + top_r * 1.25, 0.0, v_mid_y) - stroke_r;
    let rd = sd_segment(nx, ny, half_w - top_r * 1.15, top_y + top_r * 1.25, 0.0, v_mid_y) - stroke_r;

    // Clip diagonals cleanly against outer M box & flat bottom.
    let outer_d = sd_rounded_box(nx, ny - ((top_y + bot_y) * 0.5), half_w, (bot_y - top_y) * 0.5, top_r);
    if outer_d > aa {
        return None;
    }

    let mut out: Option<(u32, f32)> = None;
    let over = |cur: &mut Option<(u32, f32)>, col: u32, a: f32| {
        if a <= 0.0 {
            return;
        }
        match cur {
            None => *cur = Some((col, a)),
            Some((dc, da)) => {
                let oa = a + *da * (1.0 - a);
                let ch = |sh: u32| {
                    let s = ((col >> sh) & 0xFF) as f32;
                    let d = ((*dc >> sh) & 0xFF) as f32;
                    ((s * a + d * *da * (1.0 - a)) / oa).round() as u32
                };
                *cur = Some(((ch(16) << 16) | (ch(8) << 8) | ch(0), oa));
            }
        }
    };

    if pillar_y_ok {
        over(&mut out, G_BLUE, cov(lp_d.max(outer_d)));
        over(&mut out, G_GREEN, cov(rp_d.max(outer_d)));
    }
    let diag_l = cov(ld.max(outer_d));
    let diag_r = cov(rd.max(outer_d));
    // Clean symmetric top corners: dark red left ear, golden yellow right ear.
    let top_l_mask = cov(sd_rounded_box(nx - (-half_w + arm_w * 0.5), ny - (top_y + 0.088), arm_w * 0.52, 0.098, 0.048).max(outer_d));
    let top_r_mask = cov(sd_rounded_box(nx - (half_w - arm_w * 0.5), ny - (top_y + 0.088), arm_w * 0.52, 0.098, 0.048).max(outer_d));
    over(&mut out, G_DARK_RED, top_l_mask);
    over(&mut out, G_YELLOW, top_r_mask);

    // Bright red center V cleanly between the two ears.
    let inner_zone = cov((nx.abs() - (half_w - arm_w * 0.88)).max(outer_d));
    over(&mut out, G_RED, diag_l.max(diag_r) * inner_zone);
    let apex_d = sd_segment(nx, ny, -0.205, -0.095, 0.0, v_mid_y).min(sd_segment(nx, ny, 0.205, -0.095, 0.0, v_mid_y)) - stroke_r;
    over(&mut out, G_RED, cov(apex_d.max(outer_d)));

    out.map(|(c, a)| (c, a * cov(outer_d)))
}

/// Crisp vector-rasterized Gmail "M" emblem on a transparent canvas (cached once).
fn gmail_bitmap() -> &'static Vec<u8> {
    static BYTES: OnceLock<Vec<u8>> = OnceLock::new();
    BYTES.get_or_init(|| {
        const S: usize = 96;
        let mut bgra = vec![0u8; S * S * 4];
        for y in 0..S {
            for x in 0..S {
                let nx = (x as f32 + 0.5) / S as f32 - 0.5;
                let ny = (y as f32 + 0.5) / S as f32 - 0.5;
                if let Some((col, a)) = gmail_m_sample(nx, ny) {
                    blend_px(&mut bgra, S, S, x, y, col, a);
                }
            }
        }
        bgra
    })
}

/// High-res fanned 3-tile provider cluster matching Refract's screenshot:
/// tilted blue envelope tile (-11°), tilted purple "@" tile (+11°), centered white Gmail tile (0°).
fn fan_bitmap() -> &'static Vec<u8> {
    static BYTES: OnceLock<Vec<u8>> = OnceLock::new();
    BYTES.get_or_init(|| {
        const W_PX: usize = 420;
        const H_PX: usize = 180;
        let mut bgra = vec![0u8; W_PX * H_PX * 4];

        let draw_shadow = |buf: &mut [u8], cx: f32, cy: f32, half: f32, r: f32, angle: f32, strength: f32| {
            let (sin_a, cos_a) = angle.sin_cos();
            let pad = 26.0;
            let x0 = (cx - half - pad).max(0.0) as usize;
            let x1 = (cx + half + pad).min(W_PX as f32) as usize;
            let y0 = (cy - half - pad + 8.0).max(0.0) as usize;
            let y1 = (cy + half + pad + 12.0).min(H_PX as f32) as usize;
            for y in y0..y1 {
                for x in x0..x1 {
                    let dx = x as f32 + 0.5 - cx;
                    let dy = y as f32 + 0.5 - (cy + 9.0);
                    let lx = dx * cos_a + dy * sin_a;
                    let ly = -dx * sin_a + dy * cos_a;
                    let d = sd_rounded_box(lx, ly, half, half, r);
                    if d < 22.0 {
                        let t = 1.0 - (d.max(0.0) / 22.0);
                        blend_px(buf, W_PX, H_PX, x, y, 0x000000, t * t * strength);
                    }
                }
            }
        };

        let draw_tile = |buf: &mut [u8], cx: f32, cy: f32, half: f32, r: f32, angle: f32, c_top: u32, c_bot: u32, border_a: f32, glyph: &dyn Fn(f32, f32) -> Option<(u32, f32)>| {
            let (sin_a, cos_a) = angle.sin_cos();
            let pad = 6.0;
            let x0 = (cx - half - pad - 12.0).max(0.0) as usize;
            let x1 = (cx + half + pad + 12.0).min(W_PX as f32) as usize;
            let y0 = (cy - half - pad - 12.0).max(0.0) as usize;
            let y1 = (cy + half + pad + 12.0).min(H_PX as f32) as usize;
            for y in y0..y1 {
                for x in x0..x1 {
                    let dx = x as f32 + 0.5 - cx;
                    let dy = y as f32 + 0.5 - cy;
                    let lx = dx * cos_a + dy * sin_a;
                    let ly = -dx * sin_a + dy * cos_a;
                    let d = sd_rounded_box(lx, ly, half, half, r);
                    let a = (0.8 - d).clamp(0.0, 1.0);
                    if a <= 0.0 {
                        continue;
                    }
                    let gt = ((ly + half) / (half * 2.0)).clamp(0.0, 1.0);
                    let col = lerp_rgb(c_top, c_bot, gt);
                    blend_px(buf, W_PX, H_PX, x, y, col, a);
                    if border_a > 0.0 && d > -2.0 && d < 0.8 {
                        blend_px(buf, W_PX, H_PX, x, y, 0xFFFFFF, border_a * a);
                    }
                    let nx = lx / (half * 2.0);
                    let ny = ly / (half * 2.0);
                    if let Some((gc, ga)) = glyph(nx, ny) {
                        blend_px(buf, W_PX, H_PX, x, y, gc, ga * a);
                    }
                }
            }
        };

        // 1. Left tilted blue mail envelope tile (-11 deg).
        let env_glyph = |nx: f32, ny: f32| -> Option<(u32, f32)> {
            let hw = 0.255;
            let hh = 0.185;
            let stroke = 0.032;
            let box_d = sd_rounded_box(nx, ny, hw, hh, 0.048).abs() - stroke;
            let flap_l = sd_segment(nx, ny, -hw + 0.025, -hh + 0.03, 0.0, 0.04) - stroke * 0.92;
            let flap_r = sd_segment(nx, ny, hw - 0.025, -hh + 0.03, 0.0, 0.04) - stroke * 0.92;
            let d = box_d.min(flap_l).min(flap_r);
            let a = (0.5 - d / 0.018).clamp(0.0, 1.0);
            (a > 0.0).then_some((0xFFFFFF, a))
        };

        // 2. Right tilted purple "@" tile (+11 deg).
        let at_glyph = |nx: f32, ny: f32| -> Option<(u32, f32)> {
            let stroke = 0.034;
            // Inner circle of "@"
            let inner = ((nx + 0.01).powi(2) + (ny + 0.01).powi(2)).sqrt();
            let d_inner = (inner - 0.105).abs() - stroke;
            // Right stem of inner "a"
            let d_stem = sd_segment(nx, ny, 0.095, -0.105, 0.095, 0.08) - stroke;
            // Outer sweeping ring (open at lower right)
            let outer = (nx * nx + ny * ny).sqrt();
            let ang = ny.atan2(nx); // -PI..PI
            let open_gap = ang > 0.12 && ang < 1.05;
            let d_outer = if open_gap { 1.0 } else { (outer - 0.245).abs() - stroke };
            // Bottom-right curl connecting stem to outer ring bottom.
            let d_curl = sd_segment(nx, ny, 0.095, 0.075, 0.195, 0.085) - stroke * 0.95;
            let d_join = sd_segment(nx, ny, 0.195, 0.085, 0.245, -0.02) - stroke * 0.95;
            let d = d_inner.min(d_stem).min(d_outer).min(d_curl).min(d_join);
            let a = (0.5 - d / 0.018).clamp(0.0, 1.0);
            (a > 0.0).then_some((0xFFFFFF, a))
        };

        // 3. Center white Gmail M tile (0 deg, largest).
        let gmail_glyph = |nx: f32, ny: f32| -> Option<(u32, f32)> {
            gmail_m_sample(nx * 1.12, ny * 1.12)
        };

        let mid_x = W_PX as f32 * 0.5;
        let mid_y = H_PX as f32 * 0.5;
        let l_ang = -11.5f32.to_radians();
        let r_ang = 11.5f32.to_radians();

        draw_shadow(&mut bgra, mid_x - 102.0, mid_y + 6.0, 48.0, 18.0, l_ang, 0.42);
        draw_tile(&mut bgra, mid_x - 102.0, mid_y + 6.0, 48.0, 18.0, l_ang, TILE_BLUE_LIGHT, TILE_BLUE, 0.22, &env_glyph);

        draw_shadow(&mut bgra, mid_x + 102.0, mid_y + 6.0, 48.0, 18.0, r_ang, 0.42);
        draw_tile(&mut bgra, mid_x + 102.0, mid_y + 6.0, 48.0, 18.0, r_ang, TILE_PURPLE_LIGHT, TILE_PURPLE, 0.20, &at_glyph);

        draw_shadow(&mut bgra, mid_x, mid_y - 2.0, 62.0, 22.0, 0.0, 0.55);
        draw_tile(&mut bgra, mid_x, mid_y - 2.0, 62.0, 22.0, 0.0, 0xFFFFFF, 0xF5F7FA, 0.0, &gmail_glyph);

        bgra
    })
}

fn draw_gmail_tile(ui: &Ui, r: Rect) {
    ui.p.fill(r, r.w * 0.26, Color::WHITE);
    ui.p.stroke(r, r.w * 0.26, 1.0, Color::BLACK.alpha(0.08));
    let bmp: Rc<Bitmap> = Bitmap::new(96, 96, gmail_bitmap().clone());
    ui.p.image_fit(&bmp, r.inset(r.w * 0.12, r.h * 0.12), 1.0);
}

/// Supersampled 4-color official Google "G" emblem on a transparent canvas (cached once).
fn google_g_bitmap() -> &'static Vec<u8> {
    static BYTES: OnceLock<Vec<u8>> = OnceLock::new();
    BYTES.get_or_init(|| {
        const S: usize = 96;
        let mut bgra = vec![0u8; S * S * 4];
        let r_out = 0.43;
        let r_in = 0.255;
        let bar_half = 0.088;
        let aa = 0.018;
        for y in 0..S {
            for x in 0..S {
                let nx = (x as f32 + 0.5) / S as f32 - 0.5;
                let ny = (y as f32 + 0.5) / S as f32 - 0.5;
                let dist = (nx * nx + ny * ny).sqrt();
                let ring_d = (dist - (r_out + r_in) * 0.5).abs() - (r_out - r_in) * 0.5;
                // Angle in degrees: 0 = right (+x), +90 = down (+y), -90 = up (-y).
                let deg = ny.atan2(nx).to_degrees();
                // Clean upper-right opening between -40° and -1°.
                let in_gap = deg > -42.0 && deg < -1.0;
                let ring_a = if in_gap { 0.0 } else { (0.5 - ring_d / aa).clamp(0.0, 1.0) };

                // Horizontal blue crossbar from center (x = -0.02) to right outer edge (x <= r_out).
                let bar_d = sd_rounded_box(nx - 0.20, ny, 0.22, bar_half, 0.018).max(dist - r_out);
                let bar_a = (0.5 - bar_d / aa).clamp(0.0, 1.0);

                if bar_a > ring_a && bar_a > 0.0 {
                    blend_px(&mut bgra, S, S, x, y, G_BLUE, bar_a);
                } else if ring_a > 0.0 {
                    let col = if deg >= -1.0 && deg < 44.0 {
                        G_BLUE
                    } else if deg >= 44.0 && deg < 142.0 {
                        G_GREEN
                    } else if deg >= 142.0 || deg < -142.0 {
                        G_YELLOW
                    } else {
                        G_RED
                    };
                    blend_px(&mut bgra, S, S, x, y, col, ring_a);
                }
            }
        }
        bgra
    })
}

fn draw_google_g(ui: &Ui, r: Rect) {
    let bmp: Rc<Bitmap> = Bitmap::new(96, 96, google_g_bitmap().clone());
    ui.p.image_fit(&bmp, r, 1.0);
}

fn draw_provider_fan(ui: &Ui, area: Rect) {
    let bmp: Rc<Bitmap> = Bitmap::new(420, 180, fan_bitmap().clone());
    let draw_r = area.center(210.0, 90.0);
    ui.p.image_fit(&bmp, draw_r, 1.0);
}

fn draw_provider_small(ui: &Ui, r: Rect, provider: Provider) {
    match provider {
        Provider::Gmail => draw_gmail_tile(ui, r),
        Provider::Icloud => {
            ui.p.fill(r, r.w * 0.26, rgb(TILE_BLUE));
            ui.p.icon('\u{E715}', r, r.h * 0.52, Color::WHITE);
        }
        Provider::Yahoo | Provider::Orange | Provider::Proton => {
            ui.p.fill(r, r.w * 0.26, rgb(TILE_PURPLE));
            ui.center("@", r, r.h * 0.56, 700, Color::WHITE);
        }
        _ => {
            ui.p.fill(r, r.w * 0.26, ui.c.track);
            ui.p.icon('\u{E715}', r, r.h * 0.5, ui.c.text);
        }
    }
}

fn back_header(ui: &mut Ui, a: &mut Rect, heading: &str, subtitle: &str) -> Rect {
    let mut head = a.cut_top(30.0);
    a.cut_top(8.0);
    ui.icon_button(head.cut_left(28.0).center(28.0, 28.0), g::LEFT, tr("Back"), Act::MailBack);
    head.cut_left(6.0);
    let mut title_box = head;
    if subtitle.is_empty() {
        ui.text(heading, title_box, 15.5, 600, ui.c.text);
    } else {
        ui.text(heading, title_box.cut_top(18.0), 15.0, 600, ui.c.text);
        ui.text(subtitle, title_box.cut_top(14.0), 11.5, 400, ui.c.dim);
    }
    head
}

fn capsule_pill<'a>(ui: &'a mut Ui<'_, '_>, r: Rect, label: &str, bg: Color, fg: Color, act: Act) -> &'a mut Spot {
    let q = r.h / 2.0;
    ui.p.fill(r, q, bg);
    ui.center(label, r.inset(10.0, 0.0), 12.5, 600, fg);
    ui.spot(r, label, q, act)
}

pub fn draw(ui: &mut Ui) {
    let a = ui.p.area().inset(PAD, PAD);
    match ui.st.mail.screen.clone() {
        MailScreen::Inbox if ui.st.mail.accounts.is_empty() => draw_empty(ui, a),
        MailScreen::Inbox => draw_inbox(ui, a),
        MailScreen::Accounts => draw_accounts(ui, a),
        MailScreen::GmailSteps(email) => draw_gmail_steps(ui, a, &email),
        MailScreen::Message(id) => draw_message(ui, a, &id),
        MailScreen::Compose { draft_id, reply_to_id } => draw_compose(ui, a, draft_id.as_deref(), reply_to_id.as_deref()),
    }
}

fn draw_empty(ui: &mut Ui, mut a: Rect) {
    let c = ui.c;
    back_header(ui, &mut a, tr("Mail"), "");
    let empty = a.cut_top(86.0);
    a.cut_top(10.0);
    ui.card(empty);
    let mid = empty.center(empty.w - 24.0, 48.0);
    ui.p.icon('\u{E715}', rect(mid.x, mid.y, mid.w, 22.0), 20.0, c.faint);
    ui.center(tr("No mailbox connected"), rect(mid.x, mid.y + 26.0, mid.w, 18.0), 12.5, 400, c.dim);

    let cta = a.cut_top(54.0);
    ui.card(cta);
    let mut inner = cta.inset(14.0, 10.0);
    ui.p.icon(g::ADD, inner.cut_left(22.0), 15.0, c.text);
    inner.cut_left(8.0);
    ui.p.icon(g::RIGHT, inner.cut_right(16.0), 12.0, c.faint);
    ui.text(tr("Connect a mailbox"), inner.cut_top(18.0), 13.0, 600, c.text);
    ui.text(tr("Gmail, iCloud, Yahoo, Fastmail, IMAP..."), inner.cut_top(16.0), 11.5, 400, c.dim);
    ui.spot(cta, tr("Connect a mailbox"), 14.0, Act::MailOpenAccounts);
}

fn draw_accounts(ui: &mut Ui, mut a: Rect) {
    let c = ui.c;
    let accounts = ui.st.mail.accounts.clone();
    let email = ui.st.draft(Field::MailEmail).to_string();
    let provider = Provider::detect(&email);
    let is_gmail_mode = email.trim().is_empty() || provider.is_google();
    let syncing = ui.st.mail.syncing;
    let connecting = ui.st.mail.connecting;
    let google_opened = ui.st.mail.google_opened;
    let custom_server = ui.st.mail.custom_server;
    let err = ui.st.mail.error.clone();

    back_header(ui, &mut a, tr("Mailboxes"), "");

    if !accounts.is_empty() {
        ui.text(tr("Your addresses"), a.cut_top(20.0), 11.5, 600, c.dim);
        a.cut_top(4.0);
        for acct in accounts.iter().take(3) {
            let row = a.cut_top(50.0);
            a.cut_top(6.0);
            ui.card(row);
            let mut inner = row.inset(12.0, 9.0);
            draw_provider_small(ui, inner.cut_left(28.0).center(28.0, 28.0), acct.provider);
            inner.cut_left(10.0);
            ui.icon_button(inner.cut_right(28.0), g::DELETE, tr("Remove mailbox"), Act::MailRemove(acct.id.clone()));
            ui.text(&acct.email, inner.cut_top(17.0), 12.5, 600, c.text);
            let status = if syncing { tr("Syncing...") } else { tr("Up to date") };
            ui.text(status, inner.cut_top(15.0), 11.0, 400, c.faint);
        }
        a.cut_top(6.0);
    }

    let extra_outlook = provider == Provider::Outlook;
    let hero_h = if is_gmail_mode {
        316.0
    } else {
        368.0 + if extra_outlook { 28.0 } else { 0.0 } + if custom_server { 46.0 } else { 0.0 }
    } + if err.is_some() { 38.0 } else { 0.0 };
    let hero = a.cut_top(hero_h);
    ui.p.fill(hero, 20.0, c.card);
    // Smooth atmospheric deep-blue top wash matching Refract's onboarding card.
    ui.p.fill_gradient(
        rect(hero.x, hero.y, hero.w, 168.0),
        20.0,
        &[(0.0, rgb(HERO_GLOW).alpha(0.72)), (0.65, rgb(HERO_GLOW).alpha(0.22)), (1.0, Color::BLACK.alpha(0.0))],
        false,
    );
    ui.p.stroke(hero, 20.0, 1.0, Color::WHITE.alpha(0.06));

    let mut f = hero.inset(18.0, 16.0);
    draw_provider_fan(ui, f.cut_top(92.0));
    f.cut_top(6.0);
    ui.center(tr("All your email in one place"), f.cut_top(26.0), 17.5, 700, Color::WHITE);
    f.cut_top(2.0);
    ui.center(tr("Gmail, iCloud, Yahoo, Orange, Free... as many as you like"), f.cut_top(18.0), 11.5, 400, c.dim);
    f.cut_top(16.0);

    ui.field(f.cut_top(44.0), Field::MailEmail, tr("your.address@gmail.com"), Some('\u{E715}'), 13.5);
    f.cut_top(10.0);

    if is_gmail_mode {
        let btn = f.cut_top(42.0);
        let q = btn.h / 2.0;
        let (bg, fg, label) = if google_opened {
            (c.track, c.text, tr("Open the Google page again"))
        } else {
            (Color::WHITE, rgb(0x181A1F), tr("Continue with Google"))
        };
        ui.p.fill(btn, q, bg);
        let tw = ui.p.measure(label, 13.5, 600).ceil();
        let total = 18.0 + 8.0 + tw + 4.0;
        let mut row = btn.center(total.min(btn.w - 16.0), btn.h);
        let g_box = row.cut_left(18.0).center(18.0, 18.0);
        draw_google_g(ui, g_box);
        row.cut_left(8.0);
        ui.text(label, row, 13.5, 600, fg);
        ui.spot(btn, label, q, Act::MailGoogleStart);
        f.cut_top(10.0);
        let hint = if google_opened {
            tr("Pick your account on the page that just opened.")
        } else {
            tr("It goes into the Windows vault, on this PC only.")
        };
        ui.text(hint, f.cut_top(18.0), 11.5, 400, c.faint);
    } else {
        ui.field(f.cut_top(44.0), Field::MailPassword, tr("App password"), Some(g::LOCK), 13.5);
        f.cut_top(12.0);

        if custom_server {
            let mut split = f.cut_top(38.0);
            let port_r = split.cut_right(86.0);
            split.cut_right(8.0);
            ui.field(split, Field::MailHost, tr("IMAP host"), None, 12.5);
            ui.field(port_r, Field::MailPort, "993", None, 12.5);
            f.cut_top(8.0);
        }

        let btn = f.cut_top(42.0);
        let lbl = if connecting { tr("Connecting...") } else { tr("Connect") };
        capsule_pill(ui, btn, lbl, rgb(SKY_CONNECT), rgb(0x0B1118), if connecting { Act::None } else { Act::MailConnect });
        f.cut_top(10.0);
        let mut cap_row = f.cut_top(22.0);
        if provider == Provider::Custom && email.contains('@') {
            let s_lbl = if custom_server { tr("Hide server") } else { tr("Server") };
            let sw = ui.p.measure(s_lbl, 11.0, 600).ceil() + 16.0;
            let sr = cap_row.cut_right(sw).center(sw, 22.0);
            ui.center(s_lbl, sr, 11.0, 600, c.dim);
            ui.spot(sr, tr("Server settings"), 11.0, Act::MailToggleCustom);
            cap_row.cut_right(4.0);
        }
        ui.text(tr("It goes into the Windows vault, on this PC only."), cap_row, 11.5, 400, c.faint);

        if extra_outlook {
            f.cut_top(4.0);
            ui.text(provider.preset().note, f.cut_top(26.0), 10.5, 400, c.warn);
        }
    }

    if let Some(e) = &err {
        f.cut_top(6.0);
        ui.text(e, f.cut_top(30.0), 11.0, 400, c.bad);
    }
}

fn draw_gmail_steps(ui: &mut Ui, mut a: Rect, email: &str) {
    let c = ui.c;
    let typed = ui.st.draft(Field::MailPassword).to_string();
    let chars = ui.st.mail.app_pw_chars.max(app_password_progress(&typed));
    let done = chars >= 16;
    let connecting = ui.st.mail.connecting;
    let err = ui.st.mail.error.clone();

    back_header(ui, &mut a, tr("Mailboxes"), "");

    let card_h = 342.0 + if err.is_some() { 34.0 } else { 0.0 };
    let card = a.cut_top(card_h);
    a.cut_top(10.0);
    ui.p.fill(card, 18.0, c.card);
    ui.p.stroke(card, 18.0, 1.0, Color::WHITE.alpha(0.06));
    let mut f = card.inset(16.0, 16.0);

    // Top identity bar: [42x42 white Gmail tile] email / "Three steps to go"   [↗ Reopen]
    let mut top = f.cut_top(42.0);
    f.cut_top(16.0);
    let reopen = top.cut_right(86.0).center(86.0, 30.0);
    ui.p.fill(reopen, 15.0, c.track);
    ui.p.stroke(reopen, 15.0, 1.0, Color::WHITE.alpha(0.06));
    let mut rr = reopen.inset(10.0, 0.0);
    ui.p.icon(OPEN_OUT, rr.cut_left(14.0), 12.0, c.text);
    rr.cut_left(5.0);
    ui.text(tr("Reopen"), rr, 12.0, 600, c.text);
    ui.spot(reopen, tr("Reopen"), 15.0, Act::MailGoogleReopen);
    top.cut_right(8.0);
    draw_gmail_tile(ui, top.cut_left(42.0).center(42.0, 42.0));
    top.cut_left(12.0);
    ui.text(email, top.cut_top(22.0), 13.5, 700, Color::WHITE);
    let sub_col = if done { c.good } else { c.dim };
    let sub = if connecting || done {
        tr("Connected. Your email is on its way...")
    } else {
        tr("Three steps to go")
    };
    ui.text(sub, top.cut_top(18.0), 12.0, 400, sub_col);

    // Connected vertical 3-step checklist with soft sky-blue halo around step 1.
    let steps = [
        (tr("Sign in with this address"), tr("On the page that just opened")),
        (tr("Type \"Smooth\", then Create"), tr("Google makes a password just for Smooth")),
        (tr("Copy it, and you're done"), tr("Smooth picks it up by itself")),
    ];
    let step_h = 46.0;
    let line_x = f.x + 12.0;
    let line_col = if done { c.good } else { Color::WHITE.alpha(0.12) };
    ui.p.fill(rect(line_x - 0.75, f.y + 18.0, 1.5, step_h * 2.0), 0.75, line_col);

    for (idx, (title, detail)) in steps.iter().enumerate() {
        let mut row = f.cut_top(step_h);
        let badge = row.cut_left(24.0).center(24.0, 24.0);
        if done {
            ui.p.circle(badge.cx(), badge.cy(), 11.0, c.good);
            ui.p.icon(g::CHECK, badge, 12.0, Color::WHITE);
        } else if idx == 0 {
            ui.p.circle(badge.cx(), badge.cy(), 17.5, rgb(STEP_HALO).alpha(0.16));
            ui.p.circle(badge.cx(), badge.cy(), 11.0, rgb(STEP_BLUE));
            ui.center("1", badge, 12.0, 700, Color::WHITE);
        } else {
            ui.p.circle(badge.cx(), badge.cy(), 11.0, c.track);
            ui.center(&(idx + 1).to_string(), badge, 11.5, 600, c.dim);
        }
        row.cut_left(14.0);
        ui.text(title, row.cut_top(19.0), 13.5, 600, if done || idx == 0 { Color::WHITE } else { c.text.alpha(0.92) });
        ui.text(detail, row.cut_top(17.0), 11.5, 400, c.dim);
    }

    // 16-slot meter (4 groups of 4 tall rounded dark slots lighting up emerald green).
    f.cut_top(8.0);
    let meter = f.cut_top(30.0);
    let group_gap = 8.0;
    let slot_gap = 3.0;
    let total_gaps = 3.0 * group_gap + 12.0 * slot_gap;
    let slot_w = ((meter.w - total_gaps) / 16.0).max(8.0);
    let mut x = meter.x;
    for i in 0..16 {
        if i > 0 {
            x += if i % 4 == 0 { group_gap } else { slot_gap };
        }
        let col = if i < chars { c.good } else { c.track };
        ui.p.fill(rect(x, meter.y, slot_w, meter.h), 4.5, col);
        x += slot_w;
    }

    f.cut_top(10.0);
    ui.field(f.cut_top(30.0), Field::MailPassword, tr("Or paste the 16-letter password here"), Some(g::LOCK), 11.5);
    f.cut_top(8.0);
    ui.text(tr("It goes into the Windows vault, on this PC only."), f.cut_top(16.0), 11.5, 400, c.faint);

    if let Some(e) = &err {
        f.cut_top(6.0);
        ui.text(e, f.cut_top(28.0), 11.0, 400, c.bad);
    }

    // Separate bottom helper card matching the screenshot.
    let help = a.cut_top(54.0);
    ui.p.fill(help, 16.0, c.card);
    ui.p.stroke(help, 16.0, 1.0, Color::WHITE.alpha(0.06));
    let mut hi = help.inset(14.0, 10.0);
    ui.p.icon(OPEN_OUT, hi.cut_left(22.0), 15.0, c.text);
    hi.cut_left(10.0);
    ui.p.icon(g::RIGHT, hi.cut_right(16.0), 12.0, c.faint);
    ui.text(tr("Google says it isn't available?"), hi.cut_top(18.0), 13.0, 600, c.text);
    ui.text(tr("Turn on 2-step verification first"), hi.cut_top(16.0), 11.5, 400, c.dim);
    ui.spot(help, tr("Turn on 2-step verification first"), 16.0, Act::Url(GOOGLE_TWO_STEP_URL.into()));
}

fn draw_inbox(ui: &mut Ui, mut a: Rect) {
    let c = ui.c;
    let unread = ui.st.mail.unread_count();
    let draft_count = ui.st.mail.drafts.len();
    let syncing = ui.st.mail.syncing;
    let filter = ui.st.mail.filter;
    let err = ui.st.mail.error.clone();

    let sub = if syncing {
        tr("Syncing...").to_string()
    } else if unread == 0 {
        tr("All caught up").to_string()
    } else if unread == 1 {
        tr("1 unread").to_string()
    } else {
        tr("{} unread").replace("{}", &unread.to_string())
    };

    let mut head = a.cut_top(34.0);
    a.cut_top(8.0);
    ui.icon_button(head.cut_right(28.0).center(28.0, 28.0), g::ADD, tr("Manage mailboxes"), Act::MailOpenAccounts);
    head.cut_right(2.0);
    ui.icon_button(head.cut_right(28.0).center(28.0, 28.0), g::REFRESH, tr("Refresh mail"), Act::MailRefresh);
    head.cut_right(2.0);
    ui.icon_button(head.cut_right(28.0).center(28.0, 28.0), g::EDIT, tr("Compose"), Act::MailCompose);
    head.cut_right(4.0);
    ui.icon_button(head.cut_left(28.0).center(28.0, 28.0), g::LEFT, tr("Back"), Act::MailBack);
    head.cut_left(6.0);
    ui.text(tr("Mail"), head.cut_top(19.0), 15.5, 600, c.text);
    ui.text(&sub, head.cut_top(14.0), 11.5, 400, c.dim);

    // Filter pills: [All] [Unread N] [Drafts N]
    let mut pills = a.cut_top(28.0);
    a.cut_top(8.0);
    let all_r = pills.cut_left(46.0);
    let all_on = filter == MailFilter::All;
    capsule_pill(
        ui,
        all_r,
        tr("All"),
        if all_on { Color::WHITE } else { c.well },
        if all_on { rgb(0x18181B) } else { c.dim },
        Act::MailFilter(MailFilter::All),
    );
    pills.cut_left(6.0);
    let un_label = if unread > 0 { format!("{} {unread}", tr("Unread")) } else { tr("Unread").to_string() };
    let un_w = (ui.p.measure(&un_label, 12.0, 600) + 22.0).max(66.0);
    let un_r = pills.cut_left(un_w);
    let un_on = filter == MailFilter::Unread;
    capsule_pill(
        ui,
        un_r,
        &un_label,
        if un_on { Color::WHITE } else { c.well },
        if un_on { rgb(0x18181B) } else { c.dim },
        Act::MailFilter(MailFilter::Unread),
    );
    if draft_count > 0 || filter == MailFilter::Drafts {
        pills.cut_left(6.0);
        let dr_label = if draft_count > 0 {
            format!("{} {draft_count}", tr("Drafts"))
        } else {
            tr("Drafts").to_string()
        };
        let dr_w = (ui.p.measure(&dr_label, 12.0, 600) + 22.0).max(68.0);
        let dr_r = pills.cut_left(dr_w);
        let dr_on = filter == MailFilter::Drafts;
        capsule_pill(
            ui,
            dr_r,
            &dr_label,
            if dr_on { Color::WHITE } else { c.well },
            if dr_on { rgb(0x18181B) } else { c.dim },
            Act::MailFilter(MailFilter::Drafts),
        );
    }

    if let Some(e) = &err {
        ui.text(e, a.cut_top(22.0), 11.0, 400, c.bad);
        a.cut_top(4.0);
    }

    let total_h = inbox_rows_height(ui.st);
    let is_empty = if filter == MailFilter::Drafts {
        ui.st.mail.drafts.is_empty()
    } else {
        ui.st.mail.visible().is_empty()
    };
    if is_empty {
        let title = match filter {
            MailFilter::Drafts => tr("No saved drafts"),
            MailFilter::Unread => tr("No unread emails"),
            MailFilter::All if syncing => tr("Checking your inbox..."),
            MailFilter::All => tr("Inbox is empty"),
        };
        ui.empty(a, '\u{E715}', title, "");
    } else {
        ui.out.body = Some((a, total_h));
    }
}

fn block_metrics(ui_sh: &smooth_compose::painter::Shared, block: &MailBlock, inner_w: f32) -> f32 {
    match block {
        MailBlock::Heading(t) => ui_sh.measure(t, 14.5, 600, Some(inner_w)).1.max(19.0) + 6.0,
        MailBlock::Paragraph(t) => ui_sh.measure(t, 13.0, 400, Some(inner_w)).1.max(18.0) + 8.0,
        MailBlock::Bullet(t) => ui_sh.measure(t, 13.0, 400, Some((inner_w - 16.0).max(40.0))).1.max(18.0) + 5.0,
        MailBlock::Quote(t) => ui_sh.measure(t, 12.0, 400, Some((inner_w - 14.0).max(40.0))).1.max(17.0) + 8.0,
        MailBlock::Link { .. } => 38.0,
        MailBlock::Divider => 15.0,
    }
}

fn blocks_total_height(ui_sh: &smooth_compose::painter::Shared, blocks: &[MailBlock], card_w: f32) -> f32 {
    let inner_w = (card_w - BODY_PAD_X * 2.0).max(80.0);
    let mut h = BODY_PAD_Y * 2.0;
    for b in blocks {
        h += block_metrics(ui_sh, b, inner_w);
    }
    h.max(64.0)
}

pub fn body(ui: &mut Ui) {
    let st = ui.st;
    let c = ui.c;
    match &st.mail.screen {
        MailScreen::Inbox if st.mail.filter == MailFilter::Drafts => {
            let mut a = ui.p.area();
            let drafts: Vec<Draft> = st.mail.drafts.clone();
            for d in drafts {
                let r = a.cut_top(MSG_ROW);
                let hit = rect(r.x, r.y + 1.0, r.w - 34.0, MSG_ROW - 2.0);
                ui.spot(hit, if d.subject.is_empty() { tr("Draft") } else { &d.subject }, 12.0, Act::MailOpenDraft(d.id.clone()));

                let mut inner = r.inset(6.0, 8.0);
                ui.icon_button(inner.cut_right(28.0).center(28.0, 28.0), g::DELETE, tr("Delete draft"), Act::MailDeleteDraft(d.id.clone()));
                inner.cut_right(4.0);
                let av = inner.cut_left(36.0).center(34.0, 34.0);
                ui.p.circle(av.cx(), av.cy(), 17.0, c.track);
                ui.p.icon(g::EDIT, av, 14.0, c.dim);
                inner.cut_left(10.0);
                let ts = format_time(d.updated_at, st.now);
                let tw = (ui.p.measure(&ts, 11.0, 400) + 6.0).max(36.0);
                ui.right(&ts, inner.cut_right(tw).cut_top(18.0), 11.0, 400, c.faint);
                let title = if d.to.is_empty() { tr("Draft").to_string() } else { format!("{}: {}", tr("To"), d.to) };
                ui.text(&title, inner.cut_top(20.0), 13.0, 600, c.text);
                let sub = if d.subject.trim().is_empty() {
                    tr("(No subject)").to_string()
                } else {
                    d.subject.clone()
                };
                ui.text(&sub, inner.cut_top(18.0), 12.0, 400, c.dim);
            }
        }
        MailScreen::Inbox => {
            let mut a = ui.p.area();
            let visible: Vec<MailItem> = st.mail.visible().into_iter().cloned().collect();
            let mut last_group = "";
            for m in visible {
                let g = group_label(m.timestamp, st.now);
                if g != last_group {
                    let gr = a.cut_top(GROUP_H);
                    ui.text(g, rect(gr.x + 10.0, gr.y + 6.0, gr.w - 16.0, 18.0), 11.5, 600, c.dim);
                    last_group = g;
                }
                let r = a.cut_top(MSG_ROW);
                let hit = rect(r.x, r.y + 1.0, r.w, MSG_ROW - 2.0);
                ui.spot(hit, m.sender_display(), 12.0, Act::MailOpenMsg(m.id.clone()));

                let mut inner = r.inset(6.0, 8.0);
                let dot_box = inner.cut_left(10.0);
                if m.unread {
                    ui.p.circle(dot_box.cx(), dot_box.cy(), 3.0, rgb(TILE_BLUE));
                }
                inner.cut_left(4.0);

                let av = inner.cut_left(36.0).center(34.0, 34.0);
                ui.p.circle(av.cx(), av.cy(), 17.0, rgb(avatar_color(m.sender_display())));
                ui.center(&m.initial().to_string(), av, 14.0, 700, Color::WHITE);
                inner.cut_left(10.0);

                let ts = format_time(m.timestamp, st.now);
                let tw = (ui.p.measure(&ts, 11.5, 600) + 6.0).max(40.0);
                let ts_col = if m.unread { rgb(TILE_BLUE) } else { c.faint };
                ui.right(&ts, inner.cut_right(tw).cut_top(19.0), 11.5, if m.unread { 600 } else { 400 }, ts_col);
                inner.cut_right(6.0);

                ui.text(m.sender_display(), inner.cut_top(20.0), 13.0, if m.unread { 600 } else { 500 }, if m.unread { c.text } else { c.dim });
                ui.text(&m.subject, inner.cut_top(18.0), 12.0, 400, c.dim);
            }
        }
        MailScreen::Message(_) => {
            let area = ui.p.area();
            let blocks: Vec<MailBlock> = match &st.mail.body {
                Some((_, Ok(detail))) => detail.blocks.clone(),
                Some((_, Err(e))) => vec![MailBlock::Paragraph(e.clone())],
                None => vec![MailBlock::Paragraph(tr("Loading message...").to_string())],
            };
            let full_h = blocks_total_height(ui.p.shared(), &blocks, area.w);
            let card = rect(area.x, area.y, area.w, full_h.max(area.h));
            ui.p.fill(card, 14.0, c.card);
            ui.p.stroke(card, 14.0, 1.0, Color::WHITE.alpha(0.05));

            let mut a = rect(area.x + BODY_PAD_X, area.y + BODY_PAD_Y, (area.w - BODY_PAD_X * 2.0).max(40.0), full_h);
            for block in &blocks {
                match block {
                    MailBlock::Heading(t) => {
                        let h = ui.p.height(t, 14.5, 600, a.w).max(19.0);
                        let r = a.cut_top(h + 1.0);
                        ui.p.text(t, r, TextStyle { size: 14.5, weight: 600, align: Align::Left, color: Color::WHITE, wrap: true });
                        a.cut_top(5.0);
                    }
                    MailBlock::Paragraph(t) => {
                        let h = ui.p.height(t, 13.0, 400, a.w).max(18.0);
                        let r = a.cut_top(h + 1.0);
                        ui.p.text(t, r, TextStyle { size: 13.0, weight: 400, align: Align::Left, color: c.text.alpha(0.92), wrap: true });
                        a.cut_top(7.0);
                    }
                    MailBlock::Bullet(t) => {
                        let text_w = (a.w - 16.0).max(40.0);
                        let h = ui.p.height(t, 13.0, 400, text_w).max(18.0);
                        let mut r = a.cut_top(h + 1.0);
                        let dot_col = r.cut_left(14.0);
                        ui.p.circle(dot_col.x + 5.0, dot_col.y + 9.0, 2.2, c.dim);
                        r.cut_left(2.0);
                        ui.p.text(t, r, TextStyle { size: 13.0, weight: 400, align: Align::Left, color: c.text.alpha(0.92), wrap: true });
                        a.cut_top(4.0);
                    }
                    MailBlock::Quote(t) => {
                        let text_w = (a.w - 14.0).max(40.0);
                        let h = ui.p.height(t, 12.0, 400, text_w).max(17.0);
                        let mut r = a.cut_top(h + 2.0);
                        let bar = r.cut_left(3.0);
                        ui.p.fill(rect(bar.x + 1.0, bar.y + 2.0, 2.0, (bar.h - 4.0).max(8.0)), 1.0, Color::WHITE.alpha(0.22));
                        r.cut_left(11.0);
                        ui.p.text(t, r, TextStyle { size: 12.0, weight: 400, align: Align::Left, color: c.dim, wrap: true });
                        a.cut_top(6.0);
                    }
                    MailBlock::Link { label, url } => {
                        let row = a.cut_top(30.0);
                        let lw = (ui.p.measure(label, 12.5, 600).ceil() + 50.0).clamp(110.0, a.w);
                        let pill = rect(row.x, row.y, lw, 30.0);
                        ui.p.fill(pill, 15.0, rgb(SKY_CONNECT).alpha(0.16));
                        ui.p.stroke(pill, 15.0, 1.0, rgb(SKY_CONNECT).alpha(0.32));
                        let mut pi = pill.inset(11.0, 0.0);
                        ui.p.icon(OPEN_OUT, pi.cut_left(14.0), 12.0, rgb(SKY_CONNECT));
                        pi.cut_left(6.0);
                        ui.text(label, pi, 12.5, 600, rgb(SKY_CONNECT));
                        ui.spot(pill, label, 15.0, Act::Url(url.clone()));
                        a.cut_top(8.0);
                    }
                    MailBlock::Divider => {
                        let r = a.cut_top(15.0);
                        ui.p.fill(rect(r.x, r.y + 7.0, r.w, 1.0), 0.5, Color::WHITE.alpha(0.08));
                    }
                }
            }
        }
        _ => {}
    }
}

fn draw_message(ui: &mut Ui, mut a: Rect, msg_id: &str) {
    let c = ui.c;
    let Some(m) = ui.st.mail.message(msg_id).cloned() else {
        back_header(ui, &mut a, tr("Mail"), "");
        ui.empty(a, '\u{E715}', tr("Message not found"), "");
        return;
    };
    let webmail = ui
        .st
        .mail
        .account(&m.account_id)
        .map(|ac| ac.provider.webmail_url())
        .unwrap_or("");
    let to_line = match &ui.st.mail.body {
        Some((bid, Ok(detail))) if bid == msg_id && !detail.to.trim().is_empty() => Some(detail.to.clone()),
        _ => None,
    };
    let body_h = match &ui.st.mail.body {
        Some((_, Ok(detail))) => blocks_total_height(ui.p.shared(), &detail.blocks, a.w),
        _ => 72.0,
    };

    let mut head = a.cut_top(30.0);
    a.cut_top(8.0);
    ui.icon_button(head.cut_right(28.0), g::DELETE, tr("Delete message"), Act::MailDeleteMsg(m.id.clone()));
    if !webmail.is_empty() {
        ui.icon_button(head.cut_right(28.0), OPEN_OUT, tr("Open webmail"), Act::Url(webmail.into()));
    }
    ui.icon_button(head.cut_right(28.0), REPLY_ICON, tr("Reply"), Act::MailReply(m.id.clone()));
    ui.icon_button(head.cut_left(28.0), g::LEFT, tr("Back"), Act::MailBack);
    head.cut_left(6.0);
    ui.text(tr("Mail"), head, 15.0, 600, c.text);

    // Sender header card.
    let card_h = if to_line.is_some() { 68.0 } else { 56.0 };
    let s_card = a.cut_top(card_h);
    a.cut_top(10.0);
    ui.card(s_card);
    let mut si = s_card.inset(12.0, 9.0);
    let av = si.cut_left(36.0).center(34.0, 34.0);
    ui.p.circle(av.cx(), av.cy(), 17.0, rgb(avatar_color(m.sender_display())));
    ui.center(&m.initial().to_string(), av, 14.0, 700, Color::WHITE);
    si.cut_left(10.0);
    let ts = format_time(m.timestamp, ui.st.now);
    let tw = ui.p.measure(&ts, 11.0, 400) + 6.0;
    ui.right(&ts, si.cut_right(tw).cut_top(18.0), 11.0, 400, c.faint);
    ui.text(m.sender_display(), si.cut_top(19.0), 13.0, 600, Color::WHITE);
    if !m.from_addr.is_empty() {
        ui.text(&m.from_addr, si.cut_top(15.0), 11.0, 400, c.dim);
    }
    if let Some(to) = to_line {
        ui.text(&format!("{} {to}", tr("to")), si.cut_top(15.0), 10.5, 400, c.faint);
    }

    // Wrapped subject line so long subjects never clip.
    let subj_h = ui.p.height(&m.subject, 14.5, 600, a.w).clamp(20.0, 58.0);
    let subj_r = a.cut_top(subj_h + 2.0);
    ui.p.text(&m.subject, subj_r, TextStyle { size: 14.5, weight: 600, align: Align::Left, color: Color::WHITE, wrap: true });
    a.cut_top(8.0);

    // Footer action pills.
    let foot = a.cut_bottom(34.0);
    a.cut_bottom(8.0);
    let mut cols = foot;
    let reply_w = 88.0;
    let reply_r = cols.cut_left(reply_w);
    capsule_pill(ui, reply_r, tr("Reply"), rgb(SKY_CONNECT), rgb(0x0B1118), Act::MailReply(m.id.clone()));
    cols.cut_left(6.0);
    let rest_cols = cols.columns(if webmail.is_empty() { 2 } else { 3 }, 6.0);
    let toggle_lbl = if m.unread { tr("Read") } else { tr("Unread") };
    capsule_pill(ui, rest_cols[0], toggle_lbl, c.track, c.text, Act::MailMarkSeen(m.id.clone(), m.unread));
    if !webmail.is_empty() {
        capsule_pill(ui, rest_cols[1], tr("Webmail"), c.track, c.text, Act::Url(webmail.into()));
        capsule_pill(ui, rest_cols[2], tr("Delete"), c.bad.alpha(0.2), c.bad, Act::MailDeleteMsg(m.id.clone()));
    } else {
        capsule_pill(ui, rest_cols[1], tr("Delete"), c.bad.alpha(0.2), c.bad, Act::MailDeleteMsg(m.id.clone()));
    }

    // Scrollable Gmail-style message body.
    ui.out.body = Some((a, body_h));
}

fn draw_compose(ui: &mut Ui, mut a: Rect, draft_id: Option<&str>, reply_to_id: Option<&str>) {
    let c = ui.c;
    let sending = ui.st.mail.sending;
    let err = ui.st.mail.error.clone();
    let heading = if reply_to_id.is_some() { tr("Reply") } else { tr("New message") };

    let mut head = a.cut_top(30.0);
    a.cut_top(8.0);
    if let Some(did) = draft_id {
        ui.icon_button(head.cut_right(28.0), g::DELETE, tr("Delete draft"), Act::MailDeleteDraft(did.to_string()));
        head.cut_right(2.0);
    }
    ui.icon_button(head.cut_right(28.0), SAVE_ICON, tr("Save draft"), Act::MailSaveDraft);
    head.cut_right(4.0);
    ui.icon_button(head.cut_left(28.0), g::LEFT, tr("Back"), Act::MailBack);
    head.cut_left(6.0);
    ui.text(heading, head, 15.0, 600, Color::WHITE);

    // Sender hint pill.
    let from_acct = reply_to_id
        .and_then(|rid| ui.st.mail.message(rid))
        .and_then(|m| ui.st.mail.account(&m.account_id))
        .or_else(|| {
            draft_id
                .and_then(|did| ui.st.mail.draft_item(did))
                .and_then(|d| ui.st.mail.account(&d.account_id))
        })
        .or_else(|| ui.st.mail.accounts.first());
    if let Some(acct) = from_acct {
        let fr = a.cut_top(22.0);
        ui.text(&format!("{} {}", tr("From:"), acct.email), fr, 11.5, 400, c.dim);
        a.cut_top(6.0);
    }

    ui.field(a.cut_top(40.0), Field::MailTo, tr("recipient@example.com"), Some('\u{E715}'), 13.0);
    a.cut_top(8.0);
    ui.field(a.cut_top(40.0), Field::MailSubject, tr("Subject"), None, 13.0);
    a.cut_top(10.0);

    // Footer buttons.
    let foot = a.cut_bottom(38.0);
    a.cut_bottom(8.0);
    let mut fc = foot;
    let send_w = 112.0;
    let send_r = fc.cut_right(send_w);
    let send_lbl = if sending { tr("Sending...") } else { tr("Send") };
    ui.p.fill(send_r, 19.0, rgb(SKY_CONNECT));
    let sr = send_r.inset(14.0, 0.0);
    let tw = ui.p.measure(send_lbl, 13.0, 600);
    let mut row = sr.center((16.0 + 6.0 + tw).min(sr.w), sr.h);
    ui.p.icon(SEND_ICON, row.cut_left(16.0), 13.0, rgb(0x0B1118));
    row.cut_left(6.0);
    ui.text(send_lbl, row, 13.0, 600, rgb(0x0B1118));
    ui.spot(send_r, send_lbl, 19.0, if sending { Act::None } else { Act::MailSend });
    fc.cut_right(8.0);
    let save_r = fc.cut_left(104.0);
    capsule_pill(ui, save_r, tr("Save draft"), c.track, c.text, Act::MailSaveDraft);

    if let Some(e) = &err {
        let er = a.cut_bottom(22.0);
        ui.text(e, er, 11.0, 400, c.bad);
        a.cut_bottom(6.0);
    }

    // Multiline wrapped compose body editor.
    let body_r = a;
    let focused = ui.st.field == Some(Field::MailBody);
    ui.plate(body_r, 14.0, if focused { c.raised } else { c.well });
    if focused {
        ui.p.stroke(body_r, 14.0, 1.0, rgb(SKY_CONNECT).alpha(0.55));
    }
    let s = ui.spot(body_r, tr("Message body"), 14.0, Act::Field(Field::MailBody));
    s.role = Role::Field;
    s.glow = None;

    let inner = body_r.inset(14.0, 12.0);
    let empty = Default::default();
    let tb = ui.st.drafts.get(&Field::MailBody).unwrap_or(&empty);
    let shown = if focused { tb.display_text() } else { tb.text.clone() };
    if shown.is_empty() {
        ui.text(tr("Write your message...  (Ctrl+Enter to send)"), rect(inner.x, inner.y, inner.w, 20.0), 12.5, 400, c.faint);
    } else {
        ui.p.text(
            &shown,
            inner,
            TextStyle { size: 13.0, weight: 400, align: Align::Left, color: c.text, wrap: true },
        );
    }
    if focused {
        // Place caret softly at the bottom-left of the active wrapped text tail when empty or single-line tail.
        let before = tb.before(tb.display_caret());
        let last_line = before.split('\n').next_back().unwrap_or("");
        let prev_lines = before.split('\n').count().saturating_sub(1);
        let cx = inner.x + ui.p.measure(last_line, 13.0, 400).min(inner.w - 2.0);
        let cy = (inner.y + prev_lines as f32 * 17.5).min(inner.bottom() - 18.0);
        let caret_r = rect(cx, cy, 1.5, 16.0);
        ui.p.fill(caret_r, 0.75, rgb(SKY_CONNECT));
        ui.out.caret = Some(caret_r);
    }
}
