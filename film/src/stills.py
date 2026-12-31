"""Render all README hero scenes and feature cards using real Smooth UI layers + ModernGL Liquid Glass over silk."""
import json, math, os, subprocess, sys, tomllib
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from stage import *

ROOT = Path(__file__).resolve().parent.parent
REPO = ROOT.parent
EXE = REPO / 'target' / 'release' / 'smooth.exe'
LAY = ROOT / 'layers'
OUT = ROOT / 'out' / 'stills'
ART = ROOT / 'art'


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

PAL_CFG = {
    'violet': dict(pal='violet', time=3.4, dim=0.90, org=(-160, 260, 1300, 0), accent='#8b7bff', light=0.0),
    'coral': dict(pal='coral', time=9.2, dim=0.88, org=(-160, 260, 1300, 0), accent='#ff7d5c', light=0.0),
    'mint': dict(pal='mint', time=14.2, dim=0.88, org=(-160, 260, 1300, 0), accent='#2fd0b0', light=0.0),
    'sea': dict(pal='sea', time=44.0, dim=0.90, org=(-140, 240, 1320, 0), accent='#2a9bea', light=0.0),
    'dusk': dict(pal='dusk', time=30.0, dim=0.90, org=(-160, 240, 1320, 0), accent='#e0588a', light=0.0),
    'rose': dict(pal='rose', time=37.0, dim=0.88, org=(-160, 250, 1300, 0), accent='#ee5c93', light=0.0),
    'light': dict(pal='light', time=21.0, dim=0.96, org=(-120, 220, 1320, 0), accent='#d9486f', light=1.0),
}

# (group_name, extra_args, list_of_views)
LAYER_GROUPS = [
    ('hero-dark', ['accent=#8b7bff', 'scale=3'], ['bar', 'home', 'start', 'quick']),
    ('hero-light', ['light', 'accent=#d9486f', 'scale=3'], ['bar', 'home', 'start', 'weather']),
    ('hero-clips', ['accent=#2a9bea', 'scale=3'], ['bar', 'clips']),
    ('cards-sea', ['accent=#2a9bea', 'scale=3', 'set=alerts.downloads=true', 'set=alerts.chromium_downloads=true', 'set=alerts.firefox_downloads=true'], [
        'widget-network', 'home-download', 'pill-download', 'settings-bar@320', 'settings-downloads@0',
    ]),
    ('cards-violet', ['accent=#8b7bff', 'scale=3'], [
        'widget-memory', 'menu-bar', 'pill-music-keys', 'welcome2', 'settings-look@0', 'settings-accent@940',
    ]),
    ('cards-mint', ['accent=#2fd0b0', 'scale=3'], ['widget-batteries']),
    ('cards-islands', [f'wall={ART / "w_mint.png"}', 'scale=3', 'set=bar.wallpaper_engine=true'], ['settings-islands@520']),
    ('cards-dusk', ['accent=#e0588a', 'scale=3'], ['widget-ai', 'settings-look@520', 'settings-ai@0']),
    ('cards-coral', ['accent=#ff7d5c', 'scale=3', 'set=alerts.sound=true'], ['home', 'settings-alerts@0']),
    ('cards-rose', ['accent=#ee5c93', 'scale=3'], ['widget-wallpaper-engine']),
    ('cards-hyperv', ['accent=#2a9bea', 'scale=3'], ['widget-hyperv']),
]

CARDS = [
    # (out_name, group, view_key, pal_name, pad_x, pad_y)
    ('network-apps', 'cards-sea', 'widget-network', 'sea', 96, 84),
    ('clean-memory', 'cards-violet', 'widget-memory', 'violet', 96, 84),
    ('pill-menu-clean-mem', 'cards-violet', 'menu-bar', 'violet', 88, 72),
    ('device-batteries', 'cards-mint', 'widget-batteries', 'mint', 88, 78),
    ('ai-limits', 'cards-dusk', 'widget-ai', 'dusk', 96, 84),
    ('wallpaper-engine', 'cards-rose', 'widget-wallpaper-engine', 'rose', 96, 84),
    ('hyperv', 'cards-hyperv', 'widget-hyperv', 'sea', 96, 84),
    ('home-download', 'cards-sea', 'home-download', 'sea', 96, 76),
    ('pill-download', 'cards-sea', 'pill-download', 'sea', 84, 62),
    ('music-controls', 'cards-violet', 'pill-music-keys', 'violet', 84, 62),
    ('welcome-material', 'cards-violet', 'welcome2', 'violet', 96, 84),
    ('home-sky', 'cards-coral', 'home', 'coral', 96, 76),
    ('liquid-glass-settings', 'cards-violet', 'settings-look@0', 'violet', 88, 72),
    ('appearance-controls', 'cards-dusk', 'settings-look@520', 'dusk', 88, 72),
    ('accent-wheel', 'cards-violet', 'settings-accent@940', 'violet', 88, 72),
    ('bar-layout', 'cards-sea', 'settings-bar@320', 'sea', 88, 72),
    ('islands-extras', 'cards-islands', 'settings-islands@520', 'mint', 88, 72),
    ('notification-sound', 'cards-coral', 'settings-alerts@0', 'coral', 88, 72),
    ('downloads-settings', 'cards-sea', 'settings-downloads@0', 'sea', 88, 72),
    ('ai-limits-settings', 'cards-dusk', 'settings-ai@0', 'dusk', 88, 72),
]


def export_layers():
    LAY.mkdir(parents=True, exist_ok=True)
    for group, extra, views in LAYER_GROUPS:
        d = LAY / group
        d.mkdir(parents=True, exist_ok=True)
        cmd = [
            str(EXE), '--render', 'layers', str(d), 'bake',
            f'cover={ART / "cover.png"}',
            f'face={ART / "face.png"}',
            f'icon={ART / "notes.png"}',
            *extra, *views,
        ]
        r = subprocess.run(cmd, capture_output=True, text=True)
        jpath = d / 'layers.json'
        if not jpath.exists():
            raise RuntimeError(f'layers export failed for {group}: exit={r.returncode}\n{r.stderr}')
        print(f'LAY  [{group}] {len(json.loads(jpath.read_text(encoding="utf8"))) - 1} entries')


def draw_panel(s, group, meta, view_key, x, y, th, lens=18.0, bez=18.0, sweep=900.0):
    v = meta[view_key]
    _, _, w, h = v['at']
    r = float(v['radius'])
    s.liquid(FLAT, (x, y, w, h), r, LIQ, dark=(th != 'light'), alpha=1.0, shade=0.85 if th == 'light' else 1.0, sweep=sweep)
    img = LAY / group / v['file']
    s.pic(FLAT, str(img), (x, y, w, h), alpha=1.0, bias=-0.35)


def draw_bar(s, group, meta, th, bar_y=1036.0):
    islands = sorted(
        [(k, v) for k, v in meta.items() if k.startswith('bar/')],
        key=lambda kv: kv[1]['at'][0],
    )
    total_w = sum(v['at'][2] for _, v in islands) + 8 * (len(islands) - 1)
    x = 960.0 - total_w / 2.0
    for k, v in islands:
        _, _, w, h = v['at']
        r = float(v['radius'])
        y = bar_y - h / 2.0
        s.liquid(FLAT, (x, y, w, h), r, LIQ, dark=(th != 'light'), alpha=1.0, shade=0.75 if th == 'light' else 1.0, sweep=980.0)
        s.pic(FLAT, str(LAY / group / v['file']), (x, y, w, h), alpha=1.0, bias=-0.35)
        x += w + 8.0


def render_hero(s, out_name, group, th, panels):
    meta = json.loads((LAY / group / 'layers.json').read_text(encoding='utf8'))
    pc = PAL_CFG[th]
    acc = rgb(pc['accent'])
    s.begin(s.A)
    s.wall(FLAT, (0, 0, 1920, 1080), pc['pal'], pc['time'], light=pc['light'], dim=pc['dim'], org=pc['org'])
    s.light(FLAT, 960, 560, 760, acc, 0.16 if th == 'light' else 0.24, 1.8)
    s.frost(0.8)

    bar_y = 1034.0
    draw_bar(s, group, meta, th, bar_y=bar_y)
    # Bottom-align open panels cleanly above the bar
    for idx, (view_key, cx) in enumerate(panels):
        v = meta[view_key]
        _, _, w, h = v['at']
        x = cx - w / 2.0
        y = bar_y - 36.0 - h
        draw_panel(s, group, meta, view_key, x, y, th, lens=18.0, bez=18.0, sweep=780.0 + idx * 320.0)

    s.expose(s.A, 1, True)
    im = Image.fromarray(s.develop(7, bloom=0.14 if th == 'light' else 0.20, vig=0.06 if th == 'light' else 0.18, nv12=False, grain=0.004))
    im = im.resize((1920, 1080), Image.LANCZOS)
    im.save(OUT / f'{out_name}.png')
    print(f'HERO [{out_name}] {im.size}')


def render_card(s, out_name, group, view_key, th, pad_x, pad_y):
    meta = json.loads((LAY / group / 'layers.json').read_text(encoding='utf8'))
    v = meta[view_key]
    _, _, w, h = v['at']
    pc = PAL_CFG[th]
    acc = rgb(pc['accent'])

    # Frame the card comfortably inside 1920x1080, keeping generous silk bevel margin around it
    cw, ch = w + 2 * pad_x, h + 2 * pad_y
    x0, y0 = 960.0 - w / 2.0, 540.0 - h / 2.0
    s.begin(s.A)
    s.wall(FLAT, (0, 0, 1920, 1080), pc['pal'], pc['time'], light=pc['light'], dim=pc['dim'], org=pc['org'])
    s.light(FLAT, 960, 540, max(w, h) * 0.9, acc, 0.24, 1.9)
    s.frost(0.8)
    draw_panel(s, group, meta, view_key, x0, y0, th, lens=18.0 if min(w, h) > 90 else 14.0, bez=18.0 if min(w, h) > 90 else 14.0, sweep=980.0)
    s.expose(s.A, 1, True)
    full = Image.fromarray(s.develop(3, bloom=0.18, vig=0.0, nv12=False, grain=0.004))
    # Crop from 3840x2160 at 2x resolution -> resize cleanly to exact 1.5x–2x card sharpness
    sx, sy = full.width / 1920.0, full.height / 1080.0
    crop_box = (
        int(round((960.0 - cw / 2.0) * sx)),
        int(round((540.0 - ch / 2.0) * sy)),
        int(round((960.0 + cw / 2.0) * sx)),
        int(round((540.0 + ch / 2.0) * sy)),
    )
    im = full.crop(crop_box)
    target_scale = 1.5
    im = im.resize((int(round(cw * target_scale)), int(round(ch * target_scale))), Image.LANCZOS)
    im.save(OUT / f'{out_name}.png')
    print(f'CARD [{out_name}] {im.size}')


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    only = set(sys.argv[1:])
    if 'skip-export' not in only:
        export_layers()
    only.discard('skip-export')

    # Render at 2x supersampled (3840x2160) on RTX 5060 for razor-sharp glass rims and typography
    print(f'Using live Liquid Glass settings: {LIQ}')
    s = Stage(3840, 2160)

    heroes = [
        ('dark', 'hero-dark', 'violet', [('quick', 278), ('home', 920), ('start', 1595)]),
        ('light', 'hero-light', 'light', [('weather', 298), ('home', 920), ('start', 1595)]),
        ('clipboard', 'hero-clips', 'sea', [('clips', 960)]),
    ]
    for name, grp, th, panels in heroes:
        if not only or name in only:
            render_hero(s, name, grp, th, panels)

    for out_name, grp, view_key, th, px, py in CARDS:
        if not only or out_name in only:
            render_card(s, out_name, grp, view_key, th, px, py)

    print(f'DONE -> {OUT}')


if __name__ == '__main__':
    main()
