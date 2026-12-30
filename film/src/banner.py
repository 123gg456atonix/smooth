"""Render docs/images/banner.webp (1920x540 seamless loop) using real Smooth v0.7.1.4 layers and ModernGL Liquid Glass."""
import json, math, os, subprocess, sys, tomllib
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from stage import *

ROOT = Path(__file__).resolve().parent.parent
LAY = ROOT / 'layers'
OUT = ROOT / 'out'
TILE = [rgb('#7c9cff'), rgb('#92b0ff'), rgb('#6687f2'), rgb('#86a5ff')]
WHITE = (1.0, 1.0, 1.0)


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
THEMES = [
    ('violet', 'hero-dark', 3.4, (-160, 260, 1300, 0), '#8b7bff'),
    ('coral', 'cards-coral', 9.2, (-160, 260, 1300, 0), '#ff7d5c'),
    ('mint', 'cards-mint', 14.2, (-160, 260, 1300, 0), '#2fd0b0'),
]


def load_bar(group):
    meta_path = LAY / group / 'layers.json'
    if not meta_path.exists():
        meta_path = LAY / 'hero-dark' / 'layers.json'
        group = 'hero-dark'
    meta = json.loads(meta_path.read_text(encoding='utf8'))
    islands = sorted([(k, v) for k, v in meta.items() if k.startswith('bar/')], key=lambda kv: kv[1]['at'][0])
    total_w = sum(v['at'][2] for _, v in islands) + 8 * (len(islands) - 1)
    x = 960.0 - total_w / 2.0
    placed = []
    for k, v in islands:
        _, _, w, h = v['at']
        placed.append((x, 420.0 - h / 2.0, w, h, float(v['radius']), str(LAY / group / v['file'])))
        x += w + 8.0
    return placed


def draw_brand(s, u):
    f = font(106, 600)
    w_ = f.getlength('Smooth')
    q = 112.0
    x = 960.0 - (q + 28.0 + w_) / 2.0
    g = 9.0
    a = (q - g) / 2.0
    y = 218.0 - q / 2.0
    s.shade(FLAT, 960, 218, 580, 190, 0.30)
    for i, (ix, iy) in enumerate(((0, 0), (1, 0), (0, 1), (1, 1))):
        bx, by = x + ix * (a + g), y + iy * (a + g)
        sc = 1.0 + 0.04 * pulse(u, 0.04 + i * 0.05, 0.06, 0.14)
        mv = FLAT @ around(bx + a / 2, by + a / 2, S(sc))
        s.glass(
            mv,
            [(bx, by, a, a)],
            [a * 0.34],
            dict(top=(0, 0, 0, 0), bottom=(0, 0, 0, 0), rim=(1, 1, 1, 0.38)),
            lens=0,
            bez=10,
            shade=0.55,
            fill=(*TILE[i], 0.96),
        )
    s.say(FLAT, 'Smooth', x + q + 28.0, 218.0 + 36.0, 106, WHITE, shadow=0.28)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    bars = [load_bar(g) for _, g, _, _, _ in THEMES]
    step = 2.4
    dur = step * len(THEMES)
    fps = 24
    nframes = int(round(dur * fps))

    def draw_theme(s, target, k, t):
        pal, _, wt, (ox, oy, rad, ang), acc_hex = THEMES[k]
        u = t % step
        phase = 2.0 * math.pi * t / dur
        s.begin(target)
        s.wall(FLAT, (0, 0, 1920, 1080), pal, wt + 0.65 * math.sin(phase + k), light=0.0, dim=0.90, org=(ox + 42.0 * math.sin(phase), oy, rad, ang))
        s.light(FLAT, 960 + 90 * math.cos(phase), 340, 720, rgb(acc_hex), 0.24, 1.8)
        s.frost(0.6)
        for bx, by, bw, bh, br, fpath in bars[k]:
            s.liquid(FLAT, (bx, by, bw, bh), br, LIQ, dark=True, alpha=1.0, shade=1.0)
            s.pic(FLAT, fpath, (bx, by, bw, bh), bias=-0.35)
        draw_brand(s, u)

    s = Stage(1920, 540)
    out_mp4 = OUT / 'banner.mp4'
    out_webp = OUT / 'banner.webp'
    p = subprocess.Popen(
        [
            'ffmpeg', '-y', '-v', 'error', '-f', 'rawvideo', '-pix_fmt', 'rgb24',
            '-s', '1920x540', '-r', str(fps), '-i', '-',
            '-c:v', 'libx264', '-preset', 'medium', '-crf', '16', '-pix_fmt', 'yuv420p', str(out_mp4),
        ],
        stdin=subprocess.PIPE,
    )
    fade_d = 0.55
    for i in range(nframes):
        t = i / fps
        k = int(t / step) % len(THEMES)
        u = t % step
        if u < fade_d:
            draw_theme(s, s.A, (k - 1) % len(THEMES), t)
            draw_theme(s, s.B, k, t)
            v = smooth(u / fade_d)
            s.wipe(s.A, s.B, s.C, 960, 420, 2100 * v, 1.0 - v, rgb(THEMES[k][4]), 0.55 * (1.0 - v))
            s.expose(s.C, 1, True)
        else:
            draw_theme(s, s.A, k, t)
            s.expose(s.A, 1, True)
        rgb_frame = s.develop(i, bloom=0.18, vig=0.16, nv12=False, grain=0.004)
        p.stdin.write(rgb_frame.tobytes())
    p.stdin.close()
    if p.wait() != 0:
        raise RuntimeError('ffmpeg banner mp4 failed')

    subprocess.run(
        [
            'ffmpeg', '-y', '-v', 'error', '-i', str(out_mp4),
            '-vf', 'fps=24,scale=1280:360:flags=lanczos',
            '-c:v', 'libwebp_anim', '-quality', '86', '-compression_level', '5',
            '-preset', 'picture', '-loop', '0', str(out_webp),
        ],
        check=True,
    )
    print(f'BANNER [{out_webp}] {out_webp.stat().st_size} B ({nframes} frames, {dur:.1f}s)')


if __name__ == '__main__':
    main()
