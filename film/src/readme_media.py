"""Generates all README hero images and animated WebP previews using Smooth's exact Liquid Glass stack.

Outputs:
  - docs/images/dark.jpg       (1920x1040)
  - docs/images/light.jpg      (1920x1040)
  - docs/images/clipboard.jpg  (1500x694)
  - docs/images/banner.webp    (1280x360 animated loop showing your bar cycling pill states)
  - docs/images/liquid-glass-preview.webp   (1280x720 animated loop of Home -> Start -> Quick in-place morphs)
"""

from __future__ import annotations

import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
FILM = os.path.dirname(HERE)
REPO = os.path.dirname(FILM)
OUT_DIR = os.path.join(REPO, "docs", "images")
sys.path.insert(0, HERE)

import numpy as np
from PIL import Image

from liquid_film import (
    Animated,
    LiquidParams,
    LiquidStage,
    Motion,
    clamp,
    eval_fade,
    grow_row,
    translate,
)

DARK_DIR = os.path.join(FILM, "layers", "custom")
LIGHT_DIR = os.path.join(FILM, "layers", "custom-light")
MOTION = Motion(style="springy", speed="normal")

# Exact Liquid Glass parameters from C:\Users\X123g\AppData\Local\Smooth\config.toml
DARK_LIQ = LiquidParams(
    refraction=100.0,
    depth=33.0,
    dispersion=21.0,
    frost=0.0,
    light_angle=-45.0,
    light_intensity=54.0,
    splay=76.0,
    border=0.0,
    dark=True,
    shadow_strength=0.09615385,
    shadow_radius=10.0,
    pal_tint_a=0.5428947,
)

LIGHT_LIQ = LiquidParams(
    refraction=100.0,
    depth=33.0,
    dispersion=21.0,
    frost=0.0,
    light_angle=-45.0,
    light_intensity=54.0,
    splay=76.0,
    border=0.0,
    dark=False,
    shadow_strength=0.14,
    shadow_radius=14.0,
    pal_tint_a=0.45,
)


def load_set(folder: str) -> tuple[dict, dict[str, dict]]:
    with open(os.path.join(folder, "layers.json"), encoding="utf8") as f:
        meta = json.load(f)
    return meta, {k: v for k, v in meta.items() if isinstance(v, dict) and "file" in v}


def lp(folder: str, entry: dict) -> str:
    return os.path.join(folder, entry["file"])


def draw_bar_row(stage: LiquidStage, folder: str, views: dict[str, dict], liq: LiquidParams, pill_override: str | None = None, y_offset: float = 0.0):
    ordered = sorted([(k.split("/", 1)[1], v) for k, v in views.items() if k.startswith("bar/")], key=lambda kv: kv[1]["at"][0])
    base_row = [(n, v["at"][0], v["at"][2]) for n, v in ordered]
    base_map = {n: tuple(v["at"]) for n, v in ordered}
    placed = base_map
    if pill_override and pill_override in views:
        pw = views[pill_override]["at"][2]
        grown = grow_row(base_row, "pill", pw, 0.5)
        placed = {k: (grown[k][0], base_map[k][1], grown[k][1], base_map[k][3]) for k in grown}

    for n, v in ordered:
        if n not in placed:
            continue
        rx, ry, rw, rh = placed[n]
        ry += y_offset
        entry = views[pill_override] if (n == "pill" and pill_override and pill_override in views) else v
        if n == "pill" and pill_override and pill_override in views:
            ph = entry["at"][3]
            ry = (placed[n][1] + placed[n][3] + y_offset) - ph
            rh = ph
        rr = float(entry.get("radius", rh * 0.5))
        stage.draw_glass((rx, ry, rw, rh), rr, liq)
        bw, bh = entry["at"][2], entry["at"][3]
        ix = rx + (rw - bw) * 0.5
        iy = ry + (rh - bh) * 0.5
        stage.draw_layer(lp(folder, entry), (ix, iy, bw, bh), clip_rect=(rx, ry, rw, rh), clip_r=rr)
        if not (n == "pill" and pill_override):
            for sp in entry.get("sprites", []):
                sx, sy, sw_s, sh_s = sp["at"]
                stage.draw_layer(os.path.join(folder, sp["file"]), (ix + sx, iy + sy, sw_s, sh_s), clip_rect=(rx, ry, rw, rh), clip_r=rr)


def render_dark():
    _, views = load_set(DARK_DIR)
    stage = LiquidStage(1920, 1040, 1920.0, 1040.0)
    stage.begin()
    stage.draw_silk("violet", 3.4, light=0.0, dim=0.72)
    stage.capture_backdrop(DARK_LIQ.frost)

    # Bar shifted cleanly into 1040px height
    draw_bar_row(stage, DARK_DIR, views, DARK_LIQ, pill_override="pill-music", y_offset=-40.0)

    panels = [
        ("quick", (92, 412)),
        ("home", (594, 72)),
        ("start", (1166, 260)),
    ]
    for name, (px, py) in panels:
        v = views[name]
        pw, ph = v["at"][2], v["at"][3]
        pr = float(v.get("radius", 28.0))
        stage.draw_glass((px, py, pw, ph), pr, DARK_LIQ)
        stage.draw_layer(lp(DARK_DIR, v), (px, py, pw, ph), clip_rect=(px, py, pw, ph), clip_r=pr)

    out = os.path.join(OUT_DIR, "dark.jpg")
    Image.fromarray(stage.read_rgb()).save(out, quality=93, optimize=True)
    print(f"Saved {out}")


def render_light():
    _, views = load_set(LIGHT_DIR)
    stage = LiquidStage(1920, 1040, 1920.0, 1040.0)
    stage.begin()
    stage.draw_silk("light", 21.0, light=1.0, dim=0.96)
    stage.capture_backdrop(LIGHT_LIQ.frost)

    draw_bar_row(stage, LIGHT_DIR, views, LIGHT_LIQ, pill_override="pill-music", y_offset=-40.0)

    panels = [
        ("weather", (84, 480)),
        ("home", (594, 72)),
        ("start", (1166, 260)),
    ]
    for name, (px, py) in panels:
        v = views[name]
        pw, ph = v["at"][2], v["at"][3]
        pr = float(v.get("radius", 28.0))
        stage.draw_glass((px, py, pw, ph), pr, LIGHT_LIQ)
        stage.draw_layer(lp(LIGHT_DIR, v), (px, py, pw, ph), clip_rect=(px, py, pw, ph), clip_r=pr)

    out = os.path.join(OUT_DIR, "light.jpg")
    Image.fromarray(stage.read_rgb()).save(out, quality=93, optimize=True)
    print(f"Saved {out}")


def render_clipboard():
    _, views = load_set(DARK_DIR)
    stage = LiquidStage(1500, 694, 1500.0, 694.0)
    stage.begin()
    stage.draw_silk("dusk", 29.0, light=0.0, dim=0.68)
    stage.capture_backdrop(DARK_LIQ.frost)

    # Clipboard panel on left
    cv = views["clips"]
    cw, ch = cv["at"][2], cv["at"][3]
    cr = float(cv.get("radius", 28.0))
    cx, cy = 62.0, (694.0 - ch) * 0.5
    stage.draw_glass((cx, cy, cw, ch), cr, DARK_LIQ)
    stage.draw_layer(lp(DARK_DIR, cv), (cx, cy, cw, ch), clip_rect=(cx, cy, cw, ch), clip_r=cr)

    # Screenshot waiting in pill (top right) + shot preview card (bottom right)
    pv = views["pill-shot"]
    pw, ph = pv["at"][2], pv["at"][3]
    pr = float(pv.get("radius", ph * 0.5))
    px, py = 1196.0 - pw * 0.5, 130.0
    stage.draw_glass((px, py, pw, ph), pr, DARK_LIQ)
    stage.draw_layer(lp(DARK_DIR, pv), (px, py, pw, ph), clip_rect=(px, py, pw, ph), clip_r=pr)

    sv = views["shot"]
    sw, sh = sv["at"][2], sv["at"][3]
    sr = float(sv.get("radius", 24.0))
    sx, sy = 1196.0 - sw * 0.5, 272.0
    stage.draw_glass((sx, sy, sw, sh), sr, DARK_LIQ)
    stage.draw_layer(lp(DARK_DIR, sv), (sx, sy, sw, sh), clip_rect=(sx, sy, sw, sh), clip_r=sr)

    out = os.path.join(OUT_DIR, "clipboard.jpg")
    Image.fromarray(stage.read_rgb()).save(out, quality=93, optimize=True)
    print(f"Saved {out}")


def render_banner():
    """Animated 1280x360 banner cycling your bar across violet/coral/mint silk & pill states."""
    _, views = load_set(DARK_DIR)
    ordered = sorted([(k.split("/", 1)[1], v) for k, v in views.items() if k.startswith("bar/")], key=lambda kv: kv[1]["at"][0])
    names = [n for n, _ in ordered]
    base_row = [(n, v["at"][0], v["at"][2]) for n, v in ordered]
    base_map = {n: tuple(v["at"]) for n, v in ordered}

    # Crop around the full floating bar with generous breathing room even when pill-discord widens
    lw, lh = 1720.0, 483.75
    ox = (1920.0 - lw) * 0.5
    bar_bottom_y = 282.0
    dy_bar = bar_bottom_y - 1072.0

    states = [
        (0.0, "pill-greeting", "violet"),
        (1.6, "pill-music", "violet"),
        (3.2, "pill-discord", "coral"),
        (5.0, "pill-volume:0.65", "mint"),
        (6.4, "pill-code", "violet"),
    ]
    dur = 8.0
    fps = 24

    anims = {}
    init_p = views[states[0][1]]
    init_placed = grow_row(base_row, "pill", init_p["at"][2], 0.5)
    for n in names:
        bx, by, bw, bh = base_map[n]
        ix, iw = init_placed.get(n, (bx, bw))
        ih = init_p["at"][3] if n == "pill" else bh
        anims[n] = {
            "x": Animated(ix - ox),
            "w": Animated(iw),
            "h": Animated(ih),
            "r": Animated(float(init_p.get("radius", bh * 0.5)) if n == "pill" else float(views[f"bar/{n}"].get("radius", bh * 0.5))),
        }
    vis = {n: Animated(1.0 if n in init_placed else 0.0) for n in names}

    for ts, pvn, _ in states[1:]:
        pv = views[pvn]
        placed = grow_row(base_row, "pill", pv["at"][2], 0.5)
        sp = MOTION.follow()
        for n in names:
            _, _, bw, bh = base_map[n]
            if n in placed:
                nx, nw = placed[n]
                th = pv["at"][3] if n == "pill" else bh
                tr = float(pv.get("radius", th * 0.5)) if n == "pill" else float(views[f"bar/{n}"].get("radius", th * 0.5))
                anims[n]["x"].go(ts, nx - ox, sp)
                anims[n]["w"].go(ts, nw, sp)
                anims[n]["h"].go(ts, th, sp)
                anims[n]["r"].go(ts, tr, sp)
                vis[n].go(ts, 1.0, sp)
            else:
                vis[n].go(ts, 0.0, MOTION.retreat())
    # Loop cleanly back to state 0
    pv0 = views[states[0][1]]
    placed0 = grow_row(base_row, "pill", pv0["at"][2], 0.5)
    for n in names:
        _, _, bw, bh = base_map[n]
        if n in placed0:
            nx, nw = placed0[n]
            th = pv0["at"][3] if n == "pill" else bh
            tr = float(pv0.get("radius", th * 0.5)) if n == "pill" else float(views[f"bar/{n}"].get("radius", th * 0.5))
            anims[n]["x"].go(dur - 0.55, nx - ox, MOTION.follow())
            anims[n]["w"].go(dur - 0.55, nw, MOTION.follow())
            anims[n]["h"].go(dur - 0.55, th, MOTION.follow())
            anims[n]["r"].go(dur - 0.55, tr, MOTION.follow())
            vis[n].go(dur - 0.55, 1.0, MOTION.follow())

    stage = LiquidStage(1280, 360, lw, lh)
    frames = []
    total = int(dur * fps)
    all_ev = [(t, p) for t, p, _ in states] + [(dur - 0.55, states[0][1])]
    for i in range(total):
        t = i / fps
        # Determine silk palette cleanly
        pal = "violet"
        if 3.2 <= t < 5.0:
            pal = "coral"
        elif 5.0 <= t < 6.4:
            pal = "mint"
        stage.begin()
        stage.draw_silk(pal, 3.0 + t * 0.32, light=0.0, dim=0.72)
        stage.capture_backdrop(DARK_LIQ.frost)

        # Active pill crossfade
        cur_t, cur_v = all_ev[0]
        prev_t, prev_v = -10.0, None
        for te, vn in all_ev[1:]:
            if te > t:
                break
            prev_t, prev_v = te, cur_v
            cur_t, cur_v = te, vn
        pill_layers = []
        if prev_v and prev_v != cur_v:
            ao = eval_fade(t, prev_t, MOTION.content_out(), 1.0, 0.0)
            if ao > 0.002:
                pill_layers.append((prev_v, ao))
        ai = 1.0 if cur_t == 0.0 else eval_fade(t, cur_t, MOTION.content_in(), 0.0, 1.0, delay=MOTION.content_out() * 0.4)
        if ai > 0.002:
            pill_layers.append((cur_v, ai))

        for n in names:
            rx = anims[n]["x"].value(t)
            rw = anims[n]["w"].value(t)
            rh = anims[n]["h"].value(t)
            rr = max(2.0, anims[n]["r"].value(t))
            bx, by, bw, bh = base_map[n]
            ry = (by + bh + dy_bar) - rh
            al = clamp(vis[n].value(t))
            if al <= 0.002:
                continue
            stage.draw_glass((rx, ry, rw, rh), rr, DARK_LIQ, alpha=al)
            if n == "pill":
                for pvn, pa in pill_layers:
                    pv = views[pvn]
                    pw, ph = pv["at"][2], pv["at"][3]
                    px = rx + (rw - pw) * 0.5
                    py = ry + (rh - ph) * 0.5
                    stage.draw_layer(lp(DARK_DIR, pv), (px, py, pw, ph), alpha=al * pa, clip_rect=(rx, ry, rw, rh), clip_r=rr)
            else:
                info = views[f"bar/{n}"]
                ix = rx + (rw - bw) * 0.5
                iy = ry + (rh - bh) * 0.5
                stage.draw_layer(lp(DARK_DIR, info), (ix, iy, bw, bh), alpha=al, clip_rect=(rx, ry, rw, rh), clip_r=rr)
                for sp in info.get("sprites", []):
                    sx, sy, sw_s, sh_s = sp["at"]
                    stage.draw_layer(os.path.join(DARK_DIR, sp["file"]), (ix + sx, iy + sy, sw_s, sh_s), alpha=al, clip_rect=(rx, ry, rw, rh), clip_r=rr)

        frames.append(Image.fromarray(stage.read_rgb()))

    out = os.path.join(OUT_DIR, "banner.webp")
    frames[0].save(
        out,
        save_all=True,
        append_images=frames[1:],
        duration=int(round(1000 / fps)),
        loop=0,
        quality=84,
        method=4,
    )
    print(f"Saved {out} ({len(frames)} frames, {os.path.getsize(out) // 1024} KB)")


def render_preview_webp():
    """Convert film/out/smooth-accurate.mp4 into an inline-playable GitHub README animated WebP."""
    mp4 = os.path.join(FILM, "out", "smooth-accurate.mp4")
    out = os.path.join(OUT_DIR, "liquid-glass-preview.webp")
    cmd = [
        "ffmpeg",
        "-y",
        "-v",
        "error",
        "-i",
        mp4,
        "-vf",
        "fps=20,scale=1120:630:flags=lanczos",
        "-c:v",
        "libwebp_anim",
        "-quality",
        "78",
        "-compression_level",
        "4",
        "-preset",
        "picture",
        "-loop",
        "0",
        out,
    ]
    subprocess.run(cmd, check=True)
    print(f"Saved {out} ({os.path.getsize(out) // 1024} KB)")


def main():
    os.makedirs(OUT_DIR, exist_ok=True)
    render_dark()
    render_light()
    render_clipboard()
    render_banner()
    render_preview_webp()


if __name__ == "__main__":
    main()
