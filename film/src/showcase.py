"""Clean 1:1 Smooth showcase renderer matching your exact config.toml.

Reads your live Smooth settings directly:
  - Liquid Glass: refraction=100, depth=33, dispersion=21, frost=0, light_angle=-45,
                  light_intensity=54, splay=76, border=0, tint=0.5429,
                  shadow_radius=10, shadow_opacity=0.0962
  - Layout: [memory, cpu, batteries, apps, pill, status, ai, wallpaper] (right = [])
  - Motion: Springy, Normal, floating_panels = false, start_at = Pill
  - Dynamic middle Pill: greeting -> music -> Discord notification -> OTP -> Home -> Start -> Quick
  - Pure silk wallpaper backdrop (no floating cards, no top caption text)
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)

import numpy as np
from PIL import Image

from liquid_film import (
    Animated,
    LiquidParams,
    LiquidStage,
    Motion,
    bar_island_wave,
    clamp,
    ease,
    eval_fade,
    grow_row,
    lerp,
    scale_around,
    translate,
)

LAYERS_DIR = os.path.join(ROOT, "layers", "custom")
FPS = 60
DURATION = 13.0
MOTION = Motion(style="springy", speed="normal")

# Exact Liquid Glass + shadow + tint values from C:\Users\X123g\AppData\Local\Smooth\config.toml
USER_LIQUID = LiquidParams(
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

# Timeline of states: (time_s, owner_island_or_None, view_name_or_None, pill_rest_view)
# When owner_island is None, `pill_rest_view` displays inside the resting Pill island
# and smoothly resizes the Pill via follow(22, 0.82) while pushing neighbors with layout::grow()!
STATES: list[tuple[float, str | None, str | None, str]] = [
    (0.00, None, None, "pill-greeting"),
    (1.45, None, None, "pill-music"),
    (3.15, None, None, "pill-discord"),
    (4.95, None, None, "pill-code"),
    (6.20, "pill", "home", "pill-music"),
    (7.90, "pill", "start", "pill-music"),
    (9.55, None, None, "pill-music"),
    (10.15, "status", "quick", "pill-music"),
    (11.95, None, None, "pill-music"),
]

T_BAR_IN = 0.18


def load_layers() -> tuple[dict, dict[str, dict]]:
    with open(os.path.join(LAYERS_DIR, "layers.json"), encoding="utf8") as f:
        meta = json.load(f)
    return meta, {k: v for k, v in meta.items() if isinstance(v, dict) and "file" in v}


def layer_path(entry: dict) -> str:
    return os.path.join(LAYERS_DIR, entry["file"])


def pill_entry(views: dict[str, dict], name: str) -> dict:
    if name in views:
        return views[name]
    return views["bar/pill"]


def build_timelines(views: dict[str, dict]) -> dict:
    ordered = sorted([(k.split("/", 1)[1], v) for k, v in views.items() if k.startswith("bar/")], key=lambda kv: kv[1]["at"][0])
    names = [n for n, _ in ordered]
    base_row = [(n, v["at"][0], v["at"][2]) for n, v in ordered]
    base_map = {n: tuple(v["at"]) for n, v in ordered}
    base_r = {n: float(v.get("radius", v["at"][3] * 0.5)) for n, v in ordered}
    idx_of = {n: i for i, n in enumerate(names)}
    pill_idx = idx_of["pill"]

    # Match initial pill width to first pill state (`pill-greeting`)
    init_pill = pill_entry(views, STATES[0][3])
    init_pw, init_ph = init_pill["at"][2], init_pill["at"][3]
    init_placed = grow_row(base_row, "pill", init_pw, 0.5)

    anims = {}
    for n in names:
        bx, by, bw, bh = base_map[n]
        ix, iw = init_placed.get(n, (bx, bw))
        ih = init_ph if n == "pill" else bh
        iy = (by + bh) - ih
        ir = float(init_pill.get("radius", base_r[n])) if n == "pill" else base_r[n]
        anims[n] = {
            "x": Animated(ix),
            "y": Animated(iy),
            "w": Animated(iw),
            "h": Animated(ih),
            "r": Animated(ir),
        }

    vis_alpha = {n: Animated(1.0 if n in init_placed else 0.0) for n in names}
    rest_alpha = {n: Animated(1.0) for n in names}

    panel_events: list[tuple[float, str | None, str | None]] = []
    pill_events: list[tuple[float, str]] = [(0.0, STATES[0][3])]
    cur_pill_view = STATES[0][3]

    for ts, owner, view_name, pview in STATES[1:]:
        if owner is not None and view_name is not None and view_name in views:
            vw, vh = views[view_name]["at"][2], views[view_name]["at"][3]
            vr = float(views[view_name].get("radius", 28.0))
            if idx_of[owner] < pill_idx:
                hold = 1.0
            elif idx_of[owner] > pill_idx:
                hold = 0.0
            else:
                hold = 0.5
            placed = grow_row(base_row, owner, vw, hold)
            sp = MOTION.panel()
            for n in names:
                if n in placed:
                    nx, nw = placed[n]
                    _, ry, _, rh = base_map[n]
                    if n == owner:
                        bottom = ry + rh
                        anims[n]["x"].go(ts, nx, sp)
                        anims[n]["w"].go(ts, nw, sp)
                        anims[n]["y"].go(ts, bottom - vh, sp)
                        anims[n]["h"].go(ts, vh, sp)
                        anims[n]["r"].go(ts, vr, sp)
                        rest_alpha[n].go(ts, 0.0, MOTION.follow())
                    else:
                        # Non-owner pill keeps the active resting pill size if status opens
                        anims[n]["x"].go(ts, nx, sp)
                        anims[n]["w"].go(ts, nw, sp)
                        anims[n]["y"].go(ts, ry, sp)
                        anims[n]["h"].go(ts, rh, sp)
                        anims[n]["r"].go(ts, base_r[n], sp)
                        rest_alpha[n].go(ts, 1.0, MOTION.follow())
                    vis_alpha[n].go(ts, 1.0, MOTION.follow())
                else:
                    vis_alpha[n].go(ts, 0.0, MOTION.retreat())
        else:
            pe = pill_entry(views, pview)
            pw, ph = pe["at"][2], pe["at"][3]
            pr = float(pe.get("radius", 23.0))
            placed = grow_row(base_row, "pill", pw, 0.5)
            sp = MOTION.retreat() if panel_events and panel_events[-1][1] is not None else MOTION.follow()
            for n in names:
                _, ry, _, rh = base_map[n]
                if n in placed:
                    nx, nw = placed[n]
                    th = ph if n == "pill" else rh
                    tr = pr if n == "pill" else base_r[n]
                    anims[n]["x"].go(ts, nx, sp)
                    anims[n]["w"].go(ts, nw, sp)
                    anims[n]["y"].go(ts, (ry + rh) - th, sp)
                    anims[n]["h"].go(ts, th, sp)
                    anims[n]["r"].go(ts, tr, sp)
                    vis_alpha[n].go(ts, 1.0, MOTION.follow())
                    rest_alpha[n].go(ts, 1.0, MOTION.follow())
                else:
                    vis_alpha[n].go(ts, 0.0, MOTION.retreat())

        if pview != cur_pill_view:
            pill_events.append((ts, pview))
            cur_pill_view = pview
        panel_events.append((ts, owner, view_name))

    return {
        "names": names,
        "base_map": base_map,
        "anims": anims,
        "vis_alpha": vis_alpha,
        "rest_alpha": rest_alpha,
        "panel_events": panel_events,
        "pill_events": pill_events,
    }


def eval_pill_layers(t: float, pill_events: list[tuple[float, str]]) -> list[tuple[str, float]]:
    """Cross-fade resting pill content (greeting -> music -> Discord -> OTP)."""
    cur_t, cur_v = pill_events[0]
    prev_t, prev_v = -10.0, None
    for te, vn in pill_events[1:]:
        if te > t:
            break
        prev_t, prev_v = te, cur_v
        cur_t, cur_v = te, vn

    d_in = MOTION.content_in()
    d_out = MOTION.content_out()
    out: list[tuple[str, float]] = []
    if prev_v is not None and prev_v != cur_v:
        ao = eval_fade(t, prev_t, d_out, 1.0, 0.0)
        if ao > 0.002:
            out.append((prev_v, ao))
    ai = 1.0 if cur_t == 0.0 else eval_fade(t, cur_t, d_in, 0.0, 1.0, delay=d_out * 0.4)
    if ai > 0.002:
        out.append((cur_v, ai))
    return out


def eval_panel_layers(t: float, panel_events: list[tuple[float, str | None, str | None]]) -> list[tuple[str, str, float, float]]:
    active: list[tuple[str, str, float, float]] = []
    cur_owner = cur_view = None
    cur_t = 0.0
    prev_owner = prev_view = None
    prev_close_t = -10.0

    for te, owner, view_name in panel_events:
        if te > t:
            break
        if (owner, view_name) != (cur_owner, cur_view):
            if cur_view is not None and cur_owner is not None:
                prev_owner, prev_view, prev_close_t = cur_owner, cur_view, te
            cur_owner, cur_view, cur_t = owner, view_name, te

    d_in = MOTION.content_in()
    d_out = MOTION.content_out()
    if prev_view is not None and prev_owner is not None:
        a_out = eval_fade(t, prev_close_t, d_out, 1.0, 0.0)
        if a_out > 0.002:
            active.append((prev_owner, prev_view, a_out, 1.0))
    if cur_view is not None and cur_owner is not None:
        a_in = eval_fade(t, cur_t, d_in, 0.0, 1.0, delay=d_out * 0.5)
        sc = lerp(0.95, 1.0, ease((t - cur_t) / max(d_in * 3.0, 1e-4)))
        if a_in > 0.002:
            active.append((cur_owner, cur_view, a_in, sc))
    return active


def render_frame(s: LiquidStage, views: dict[str, dict], tl: dict, t: float, wallpaper: str | None = None) -> np.ndarray:
    s.begin()
    if wallpaper and os.path.exists(wallpaper):
        s.draw_wallpaper(wallpaper)
    else:
        # Clean flowing silk wallpaper only — no random floating cards, no top text
        s.draw_silk("violet", 3.0 + t * 0.25, light=0.0, dim=0.72)

    s.capture_backdrop(frost_val=USER_LIQUID.frost)

    names = tl["names"]
    anims = tl["anims"]
    base_map = tl["base_map"]
    last_x = base_map[names[-1]][0] + base_map[names[-1]][2] * 0.5
    pointer_x = base_map["pill"][0] + base_map["pill"][2] * 0.5

    active_panels = eval_panel_layers(t, tl["panel_events"])
    panels_by_owner: dict[str, list[tuple[str, float, float]]] = {}
    for owner, vn, ca, cs in active_panels:
        panels_by_owner.setdefault(owner, []).append((vn, ca, cs))

    pill_layers = eval_pill_layers(t, tl["pill_events"])

    for n in names:
        rx = anims[n]["x"].value(t)
        ry = anims[n]["y"].value(t)
        rw = anims[n]["w"].value(t)
        rh = anims[n]["h"].value(t)
        rr = max(2.0, anims[n]["r"].value(t))
        bx, by, bw, bh = base_map[n]
        bcx = bx + bw * 0.5
        dy, sc, w_al = bar_island_wave(bcx, last_x, pointer_x, t, T_BAR_IN, None, 68.0, MOTION)
        al = clamp(tl["vis_alpha"][n].value(t)) * w_al
        if al <= 0.002:
            continue

        cx, cy = rx + rw * 0.5, ry + rh * 0.5
        mvp = s.mvp @ translate(0.0, dy) @ scale_around(cx, cy, sc)
        clip_r = (cx + (rx - cx) * sc, cy + (ry - cy) * sc + dy, rw * sc, rh * sc)
        clip_rad = rr * sc

        # Exact 4-layer stack: shadow -> pure Liquid Glass lens -> neutral tint -> rim
        s.draw_glass((rx, ry, rw, rh), rr, USER_LIQUID, alpha=al, mvp=mvp)

        r_al = clamp(tl["rest_alpha"][n].value(t)) * al
        if r_al > 0.002:
            if n == "pill":
                for pvn, pa in pill_layers:
                    pv = pill_entry(views, pvn)
                    pw, ph = pv["at"][2], pv["at"][3]
                    px = rx + (rw - pw) * 0.5
                    py = ry + (rh - ph) * 0.5
                    s.draw_layer(layer_path(pv), (px, py, pw, ph), alpha=r_al * pa, clip_rect=clip_r, clip_r=clip_rad, mvp=mvp)
            else:
                info = views[f"bar/{n}"]
                ix = rx + (rw - bw) * 0.5
                iy = ry + (rh - bh)
                s.draw_layer(layer_path(info), (ix, iy, bw, bh), alpha=r_al, clip_rect=clip_r, clip_r=clip_rad, mvp=mvp)
                for sp in info.get("sprites", []):
                    sx, sy, sw_s, sh_s = sp["at"]
                    s.draw_layer(os.path.join(LAYERS_DIR, sp["file"]), (ix + sx, iy + sy, sw_s, sh_s), alpha=r_al, clip_rect=clip_r, clip_r=clip_rad, mvp=mvp)

        for vn, ca, cs in panels_by_owner.get(n, []):
            pv = views[vn]
            pw, ph = pv["at"][2], pv["at"][3]
            px = rx + (rw - pw) * 0.5
            py = ry + (rh - ph)
            ax, ay = rx + rw * 0.5, ry + rh
            pmvp = mvp @ scale_around(ax, ay, cs)
            s.draw_layer(layer_path(pv), (px, py, pw, ph), alpha=ca * al, clip_rect=clip_r, clip_r=clip_rad, mvp=pmvp)

    return s.read_rgb()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--stills", nargs="+", help="OUT.png T1 T2 ...")
    ap.add_argument("--video", help="Output MP4 path")
    ap.add_argument("--width", type=int, default=1920)
    ap.add_argument("--height", type=int, default=1080)
    ap.add_argument("--fps", type=int, default=FPS)
    ap.add_argument("--wallpaper", help="Optional real wallpaper PNG/JPG")
    args = ap.parse_args()

    _, views = load_layers()
    tl = build_timelines(views)

    if args.stills:
        out_path = args.stills[0]
        times = [float(x) for x in args.stills[1:]]
        sw, sh = 960, 540
        cols = 2 if len(times) > 1 else 1
        rows = (len(times) + cols - 1) // cols
        stage = LiquidStage(sw, sh)
        sheet = Image.new("RGB", (cols * (sw + 6) - 6, rows * (sh + 6) - 6), (20, 20, 26))
        for i, t in enumerate(times):
            frame = render_frame(stage, views, tl, t, args.wallpaper)
            sheet.paste(Image.fromarray(frame), ((i % cols) * (sw + 6), (i // cols) * (sh + 6)))
        os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
        sheet.save(out_path)
        print(f"Saved stills contact sheet: {out_path}")
        return

    if args.video:
        out_path = os.path.abspath(args.video)
        os.makedirs(os.path.dirname(out_path), exist_ok=True)
        stage = LiquidStage(args.width, args.height)
        total = int(round(DURATION * args.fps))
        cmd = [
            "ffmpeg",
            "-y",
            "-v",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "-s",
            f"{args.width}x{args.height}",
            "-r",
            str(args.fps),
            "-i",
            "-",
            "-c:v",
            "libx264",
            "-preset",
            "medium",
            "-crf",
            "16",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
            out_path,
        ]
        proc = subprocess.Popen(cmd, stdin=subprocess.PIPE)
        assert proc.stdin is not None
        for f in range(total):
            t = f / args.fps
            rgb_frame = render_frame(stage, views, tl, t, args.wallpaper)
            proc.stdin.write(rgb_frame.tobytes())
        proc.stdin.close()
        rc = proc.wait()
        if rc != 0:
            raise RuntimeError(f"ffmpeg failed with exit code {rc}")
        print(f"Saved video ({total} frames @ {args.fps}fps): {out_path}")
        return

    ap.print_help()


if __name__ == "__main__":
    main()
