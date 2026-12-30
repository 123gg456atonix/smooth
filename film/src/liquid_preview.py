"""Looping Liquid Glass live preview (animated WebP) showing real menu open/close spring animations."""
import json, math, os, subprocess, sys, tomllib
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from stage import *

ROOT = Path(__file__).resolve().parent.parent
LAY = ROOT / 'layers'
OUT = ROOT / 'out'


def load_liquid_cfg():
    cfg_path = Path(os.environ.get('LOCALAPPDATA', '')) / 'Smooth' / 'config.toml'
    look = tomllib.loads(cfg_path.read_text(encoding='utf8')).get('look', {}) if cfg_path.exists() else {}
    return dict(
        refraction=look.get('glass_refraction', 100.0),
        depth=look.get('glass_depth', 33.0),
        dispersion=look.get('glass_dispersion', 21.0),
        frost=look.get('glass_frost', 0.0),
        light_angle=look.get('glass_light_angle', -45.0),
        light_intensity=look.get('glass_light_intensity', 54.0),
        splay=look.get('glass_splay', 76.0),
        border=look.get('glass_border', 0.0),
        tint=look.get('tint', 0.54),
        shadow=look.get('shadow', True),
        shadow_radius=look.get('shadow_radius', 10.0),
        shadow_opacity=look.get('shadow_opacity', 0.10),
    )


LIQ = load_liquid_cfg()


def draw_pointer(s, mv, x, y, k=1.18, press=0.0, alpha=1.0):
    f = 'pointer'
    if f not in s.tx:
        q = 16
        P = [(0, 0), (0, 17.2), (4.2, 13.4), (7.0, 19.9), (10.0, 18.6), (7.3, 12.3), (12.6, 12.0)]
        W = 30 * q
        im = Image.new('L', (W, W))
        d = ImageDraw.Draw(im)
        d.polygon([((a + 4) * q, (c + 4) * q) for a, c in P], fill=255)
        im = im.filter(ImageFilter.GaussianBlur(q * 0.75)).point(lambda v: clamp((v - 108) * 9, 0, 255))
        big = im.filter(ImageFilter.MaxFilter(17)).filter(ImageFilter.GaussianBlur(3))
        sh = im.filter(ImageFilter.GaussianBlur(q * 1.5))
        a = np.zeros((W, W, 4), 'f4')
        sh = np.roll(np.asarray(sh) / 255.0, (int(1.6 * q), int(0.5 * q)), (0, 1))
        B = np.asarray(big) / 255.0
        I = np.asarray(im) / 255.0
        a[..., 3] = 1 - (1 - sh * 0.45) * (1 - B)
        a[..., :3] = np.where(a[..., 3:] > 0, (I[..., None] + (1 - I[..., None]) * 0.10 * np.minimum(B[..., None], 1)), 0)
        s.load(f, Image.fromarray((np.clip(a, 0, 1) * 255).astype('u1')).resize((W // 2, W // 2), Image.LANCZOS))
    z = k * (1 - 0.16 * press)
    s.pic(mv, f, (x - 4 * z, y - 4 * z, 30 * z, 30 * z), alpha)


def bar_layout(meta, bar_y=1030.0):
    islands = sorted([(k, v) for k, v in meta.items() if k.startswith('bar/')], key=lambda kv: kv[1]['at'][0])
    total_w = sum(v['at'][2] for _, v in islands) + 8 * (len(islands) - 1)
    x = 960.0 - total_w / 2.0
    placed = {}
    for k, v in islands:
        _, _, w, h = v['at']
        placed[k] = (x, bar_y - h / 2.0, w, h, float(v['radius']), v['file'])
        x += w + 8.0
    return placed


def panel_tracks(t_open, t_close):
    """Exact Smooth pop_in/pop_out animation from crates/compose/src/glass.rs (no overshoot, no slide)."""
    scale_p = Track(0.93).tween(t_open, 0.14, 1.0, ease_out).tween(t_close, 0.112, 0.96, ease_in)
    alpha_p = Track(0.0).tween(t_open, 0.14, 1.0, ease_out).tween(t_close, 0.112, 0.0, ease_in)
    return scale_p, alpha_p


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    meta = json.loads((LAY / 'hero-dark' / 'layers.json').read_text(encoding='utf8'))
    placed = bar_layout(meta, bar_y=1030.0)

    pill_x, pill_y, pill_w, pill_h, _, _ = placed['bar/pill']
    pill_cx, pill_cy = pill_x + pill_w * 0.5, pill_y + pill_h * 0.5

    apps_x, apps_y, apps_w, apps_h, _, _ = placed['bar/apps']
    start_cx, start_cy = apps_x + 24.0, apps_y + apps_h * 0.5

    # 6.4s seamless loop:
    # 0.00-0.55  bar idle, pointer glides to pill
    # 0.55       click pill -> Home springs open upward
    # 0.55-2.55  Home open (sheen sweep across curved glass)
    # 2.55       click pill -> Home springs closed back into pill
    # 2.85-3.45  pointer glides to Start button on apps island
    # 3.45       click Start -> Start menu springs open upward
    # 3.45-5.35  Start open (sheen sweep across curved glass)
    # 5.35       click Start -> Start menu springs closed
    # 5.75-6.40  pointer drifts softly away back toward start position
    fps = 24
    dur = 6.4
    nframes = int(round(fps * dur))

    home_k, home_a = panel_tracks(0.55, 2.55)
    start_k, start_a = panel_tracks(3.45, 5.35)

    # Pointer choreography (loops seamlessly at (1140, 860))
    px = (
        Track(1140)
        .tween(0.08, 0.42, pill_cx, inout)
        .tween(2.85, 0.50, start_cx, inout)
        .tween(5.65, 0.60, 1140, inout)
    )
    py = (
        Track(860)
        .tween(0.08, 0.42, pill_cy + 2, inout)
        .tween(2.85, 0.50, start_cy + 2, inout)
        .tween(5.65, 0.60, 860, inout)
    )

    click_times = [0.55, 2.55, 3.45, 5.35]

    def click_pulse(t, times):
        return max((pulse(t, c, 0.04, 0.09) for c in times), default=0.0)

    def draw_panel(s, key, cx, anchor_x, bottom_y, scale_v, alpha_v):
        if alpha_v <= 0.004:
            return
        v = meta[key]
        _, _, w, h = v['at']
        r = float(v['radius'])
        x = cx - w * 0.5
        y = bottom_y - h
        # Exact pop_in/pop_out: scale around (owner_cx, panel_bottom) with zero vertical slide and zero shine sweep.
        mv = FLAT @ around(anchor_x, bottom_y, S(scale_v))
        s.liquid(mv, (x, y, w, h), r, LIQ, dark=True, alpha=clamp(alpha_v), shade=clamp(alpha_v), sweep=-1e5)
        s.pic(mv, str(LAY / 'hero-dark' / v['file']), (x, y, w, h), alpha=clamp(alpha_v), bias=-0.35)

    def draw_frame(s, t):
        phase = 2.0 * math.pi * t / dur
        wt = 3.4 + 0.85 * math.sin(phase)
        ox = -160.0 + 48.0 * math.sin(phase)
        oy = 260.0 + 22.0 * math.cos(phase)
        acc = rgb('#8b7bff')

        s.begin(s.A)
        s.wall(FLAT, (0, 0, 1920, 1080), 'violet', wt, light=0.0, dim=0.92, org=(ox, oy, 1300, 0))
        s.light(FLAT, 960 + 120 * math.sin(phase), 520, 740, acc, 0.24, 1.8)
        s.frost(0.8)

        pill_press = click_pulse(t, [0.55, 2.55])
        apps_press = click_pulse(t, [3.45, 5.35])

        # Bottom floating bar islands
        for k, (x, y, w, h, r, fname) in placed.items():
            pr = pill_press if k == 'bar/pill' else (apps_press * 0.65 if k == 'bar/apps' else 0.0)
            mv = FLAT if pr <= 0.001 else FLAT @ around(x + w * 0.5, y + h * 0.5, S(1.0 - 0.035 * pr))
            s.liquid(mv, (x, y, w, h), r, LIQ, dark=True, alpha=1.0, shade=1.0)
            s.pic(mv, str(LAY / 'hero-dark' / fname), (x, y, w, h), bias=-0.35)

        # Home menu open/close (exact pop_in/pop_out anchored at pill center on panel bottom edge)
        hs, ha = home_k(t), home_a(t)
        draw_panel(s, 'home', pill_cx, pill_cx, 1030.0 - 44.0, hs, ha)

        # Start menu open/close (exact pop_in/pop_out anchored at Start button center on panel bottom edge)
        ss, sa = start_k(t), start_a(t)
        start_cx_panel = 1365.0
        draw_panel(s, 'start', start_cx_panel, start_cx, 1030.0 - 44.0, ss, sa)

        # Subtle click press feedback only (no glow/shine)
        draw_pointer(s, FLAT, px(t), py(t), k=1.25, press=click_pulse(t, click_times), alpha=1.0)

        s.expose(s.A, 1, True)
        return s.develop(int(t * 24) % 977, bloom=0.20, vig=0.14, nv12=False, grain=0.004)

    s = Stage(1280, 720)
    out_mp4 = OUT / 'liquid-glass-preview.mp4'
    out_webp = OUT / 'liquid-glass-preview.webp'
    p = subprocess.Popen(
        [
            'ffmpeg', '-y', '-v', 'error', '-f', 'rawvideo', '-pix_fmt', 'rgb24',
            '-s', '1280x720', '-r', str(fps), '-i', '-',
            '-c:v', 'libx264', '-preset', 'medium', '-crf', '16', '-pix_fmt', 'yuv420p', str(out_mp4),
        ],
        stdin=subprocess.PIPE,
    )

    sample_times = [0.25, 0.72, 1.55, 2.68, 3.65, 4.45]
    samples = []
    for i in range(nframes):
        t = i / fps
        rgb_frame = draw_frame(s, t)
        p.stdin.write(rgb_frame.tobytes())
        if any(abs(t - st) < 0.5 / fps for st in sample_times):
            samples.append((t, Image.fromarray(rgb_frame)))
    p.stdin.close()
    if p.wait() != 0:
        raise RuntimeError('ffmpeg mp4 encode failed')

    subprocess.run(
        [
            'ffmpeg', '-y', '-v', 'error', '-i', str(out_mp4),
            '-vf', 'fps=24,scale=960:540:flags=lanczos',
            '-c:v', 'libwebp_anim', '-quality', '88', '-compression_level', '5',
            '-preset', 'picture', '-loop', '0', str(out_webp),
        ],
        check=True,
    )

    # Save a 3x2 contact sheet of key open/close frames for quick visual QA
    sheet = Image.new('RGB', (3 * 640 + 12, 2 * 360 + 6), (20, 18, 28))
    for idx, (_, im) in enumerate(samples[:6]):
        sheet.paste(im.resize((640, 360), Image.LANCZOS), ((idx % 3) * 646, (idx // 3) * 366))
    sheet.save(OUT / 'liquid-glass-preview-sheet.png')
    print(f'LIVE [{out_webp}] {out_webp.stat().st_size} B ({nframes} frames, {dur:.1f}s)')


if __name__ == '__main__':
    main()
