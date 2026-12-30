"""1:1 GLSL 430 + Python port of Smooth's real Liquid Glass, shadow, tint, layout, and motion engine.

Sources mirrored verbatim from this repository:
  - Shader & 4-pass 13-tap Gaussian blur: crates/compose/src/liquid_gpu.rs
  - Shadow falloff, neutral tint, rim, pop_in/pop_out, easing: crates/compose/src/glass.rs
  - Liquid Glass defaults & bar defaults: crates/core/src/config.rs
  - grow() / make_room() island pushing: crates/core/src/layout.rs
  - panel_owner() / hold() / GAP / MARGIN: crates/shell/src/overlay.rs, crates/shell/src/layout.rs
  - Springs & motion tokens: crates/motion/src/lib.rs
  - Panel unfold/fold & page enter/leave: crates/shell/src/surface.rs
"""

from __future__ import annotations

import math
from dataclasses import dataclass

import moderngl as M
import numpy as np
from PIL import Image

from gl import GL, PAL, SILK, VS, rgb, setu

# ---------------------------------------------------------------------------
# Easing & Springs (crates/compose/src/glass.rs + crates/motion/src/lib.rs)
# ---------------------------------------------------------------------------

GAP = 8.0
MARGIN = 8.0


def clamp(x: float, a: float = 0.0, b: float = 1.0) -> float:
    return a if x < a else b if x > b else x


def lerp(a: float, b: float, t: float) -> float:
    return a + (b - a) * t


def cubic_bezier(x1: float, y1: float, x2: float, y2: float, x: float) -> float:
    if x <= 0.0:
        return 0.0
    if x >= 1.0:
        return 1.0

    def bx(t: float) -> float:
        mt = 1.0 - t
        return 3.0 * mt * mt * t * x1 + 3.0 * mt * t * t * x2 + t * t * t

    def by(t: float) -> float:
        mt = 1.0 - t
        return 3.0 * mt * mt * t * y1 + 3.0 * mt * t * t * y2 + t * t * t

    lo, hi = 0.0, 1.0
    t = x
    for _ in range(18):
        t = 0.5 * (lo + hi)
        if bx(t) < x:
            lo = t
        else:
            hi = t
    return by(t)


def ease(u: float) -> float:
    """crates/compose/src/glass.rs::ease: cubic-bezier(0.16, 1.0, 0.3, 1.0)."""
    return cubic_bezier(0.16, 1.0, 0.3, 1.0, clamp(u))


@dataclass(frozen=True)
class Spring:
    omega: float
    zeta: float

    def sample(self, x0: float, v0: float, target: float, t: float) -> tuple[float, float]:
        w, z, d = self.omega, self.zeta, x0 - target
        if t <= 0.0:
            return x0, v0
        if abs(z - 1.0) < 1e-3:
            c = v0 + w * d
            e = math.exp(-w * t)
            return target + (d + c * t) * e, (c - w * (d + c * t)) * e
        if z < 1.0:
            wd = w * math.sqrt(1.0 - z * z)
            e = math.exp(-z * w * t)
            b = (v0 + z * w * d) / wd
            s, c = math.sin(wd * t), math.cos(wd * t)
            x = e * (d * c + b * s)
            v = -z * w * x + e * wd * (b * c - d * s)
            return target + x, v
        q = w * math.sqrt(z * z - 1.0)
        r1, r2 = -z * w + q, -z * w - q
        c2 = (v0 - r1 * d) / (r2 - r1)
        c1 = d - c2
        e1, e2 = math.exp(r1 * t), math.exp(r2 * t)
        return target + c1 * e1 + c2 * e2, c1 * r1 * e1 + c2 * r2 * e2

    def settle(self, eps: float = 0.0005) -> float:
        decay = self.zeta * self.omega if self.zeta <= 1.0 else self.omega * (self.zeta - math.sqrt(self.zeta * self.zeta - 1.0))
        return -math.log(eps) / decay


class Animated:
    """Interruptible spring keeping exact position & velocity (crates/motion/src/lib.rs)."""

    def __init__(self, initial: float):
        self.keys: list[tuple[float, float, float, float, Spring | None]] = [(-1e9, float(initial), 0.0, float(initial), None)]

    def go(self, t: float, target: float, spring: Spring | None) -> "Animated":
        x, v = self.at(t)
        self.keys.append((t, x, v, float(target), spring))
        self.keys.sort(key=lambda k: k[0])
        return self

    def at(self, t: float) -> tuple[float, float]:
        i = len(self.keys) - 1
        while i > 0 and self.keys[i][0] > t:
            i -= 1
        t0, x0, v0, target, sp = self.keys[i]
        if sp is None:
            return target, 0.0
        dt = t - t0
        if dt > sp.settle(0.0005):
            return target, 0.0
        return sp.sample(x0, v0, target, dt)

    def value(self, t: float) -> float:
        return self.at(t)[0]

    def left(self, t: float, eps: float = 1.0) -> float:
        i = len(self.keys) - 1
        while i > 0 and self.keys[i][0] > t:
            i -= 1
        t0, x0, v0, target, sp = self.keys[i]
        if sp is None:
            return 0.0
        gone = max(0.0, t - t0)
        end = sp.settle(0.0005)
        if gone >= end:
            return 0.0
        step = 0.004
        steps = int((end - gone) / step)
        for j in range(steps, -1, -1):
            if abs(sp.sample(x0, v0, target, gone + j * step)[0] - target) > eps:
                return (j + 1) * step
        return 0.0


class Motion:
    """Exact port of crates/motion/src/lib.rs::Motion."""

    def __init__(self, style: str = "springy", speed: str = "normal", reduced: bool = False):
        self.style = style
        self.speed = speed
        self.reduced = reduced

    def _k(self) -> float:
        return {"relaxed": 0.72, "normal": 1.0, "snappy": 1.4}[self.speed]

    def _spring(self, omega: float, zeta: float) -> Spring | None:
        if self.reduced:
            return None
        z = 1.0 if self.style == "calm" else zeta
        return Spring(omega * self._k(), z)

    def _time(self, ms: float) -> float:
        return 0.0 if self.reduced else (ms / 1000.0 / self._k())

    def panel(self) -> Spring | None:
        return self._spring(15.0, 0.78)

    def retreat(self) -> Spring | None:
        return self._spring(19.0, 1.0)

    def follow(self) -> Spring | None:
        return self._spring(22.0, 0.82)

    def emerge(self, near: float) -> Spring | None:
        return self._spring(23.0 + 4.0 * near, 0.78 - 0.24 * near)

    def sink(self) -> Spring | None:
        return self._spring(18.0, 1.0)

    def run_up(self, near: float) -> float | None:
        sp = self.sink()
        if sp is None or self.style == "calm":
            return None
        return sp.omega * (0.36 + 0.22 * near)

    def content_in(self) -> float:
        return self._time(150.0)

    def content_out(self) -> float:
        return self._time(80.0)

    def popover(self) -> float:
        return self._time(140.0)

    def sinking(self) -> float:
        return self._time(260.0)

    def wave(self, far: float) -> float:
        return self._time(clamp(far / 8.0, 0.0, 120.0))


# ---------------------------------------------------------------------------
# Exact layout::grow() and layout::make_room() (crates/core/src/layout.rs)
# ---------------------------------------------------------------------------


def make_room(row: list[tuple[str, float, float]], who: str, new_x: float, new_w: float, width: float = 1920.0, gap: float = GAP, margin: float = MARGIN) -> dict[str, tuple[float, float]]:
    """Exact port of crates/core/src/layout.rs::make_room.

    `row`: ordered list of `(name, x, w)`.
    Returns dict mapping visible `name -> (x, w)`. Islands pushed off-screen are dropped (just like Rust!).
    """
    idx = next((i for i, p in enumerate(row) if p[0] == who), None)
    if idx is None:
        return {k: (x, w) for k, x, w in row}
    out: dict[str, tuple[float, float]] = {who: (new_x, new_w)}
    # Push left neighbors leftward only as far as touched
    x = new_x
    for k, px, pw in reversed(row[:idx]):
        x = min(x - gap - pw, px)
        if x < margin:
            break
        out[k] = (x, pw)
    # Push right neighbors rightward only as far as touched
    x = new_x + new_w + gap
    for k, px, pw in row[idx + 1 :]:
        x = max(x, px)
        if x + pw > width - margin:
            break
        out[k] = (x, pw)
        x += pw + gap
    return out


def grow_row(row: list[tuple[str, float, float]], who: str, new_w: float, hold: float, width: float = 1920.0, gap: float = GAP, margin: float = MARGIN) -> dict[str, tuple[float, float]]:
    """Exact port of crates/core/src/layout.rs::grow."""
    found = next(((x, w) for k, x, w in row if k == who), None)
    if found is None:
        return {k: (x, w) for k, x, w in row}
    px, pw = found
    last = max(margin, width - margin - new_w)
    nx = clamp(round(px + (pw - new_w) * hold), margin, last)
    return make_room(row, who, nx, new_w, width, gap, margin)


def pop_state(t: float, t_open: float, t_close: float | None, motion: Motion, switcher: bool = False) -> tuple[float, float]:
    """Exact Glass::pop_in / Glass::pop_out (crates/compose/src/glass.rs)."""
    if t < t_open:
        return 0.0, 0.93
    d_in = motion.popover() * (0.4 if switcher else 1.0)
    if t_close is None or t < t_close:
        u = 1.0 if d_in <= 0 else ease((t - t_open) / d_in)
        return u, lerp(0.93, 1.0, u)
    u_open = 1.0 if d_in <= 0 else ease((t_close - t_open) / d_in)
    a0, s0 = u_open, lerp(0.93, 1.0, u_open)
    d_out = motion.popover() * 0.8
    u = 1.0 if d_out <= 0 else ease((t - t_close) / d_out)
    return lerp(a0, 0.0, u), lerp(s0, 0.96, u)


def bar_island_wave(cx: float, last_cx: float, pointer_x: float, t: float, t_in: float | None, t_out: float | None, h_travel: float, motion: Motion) -> tuple[float, float, float]:
    """Exact bar island emerge/sink wave (crates/shell/src/overlay.rs::slide)."""
    far = abs(cx - pointer_x)
    near = 1.0 - clamp(far / 900.0)
    if t_in is not None and (t_out is None or t < t_out):
        delay = motion.wave(far)
        dt = t - t_in - delay
        if dt <= 0.0:
            return h_travel, 0.66 - 0.36 * near, 0.0
        sp = motion.emerge(near)
        if sp is None:
            return 0.0, 1.0, 1.0
        k, _ = sp.sample(0.0, 0.0, 1.0, dt)
        al = ease(dt / max(motion.content_out(), 1e-4))
        return h_travel * (1.0 - k), lerp(0.66 - 0.36 * near, 1.0, k), al
    if t_out is not None and t >= t_out:
        delay = motion.wave((last_cx - cx) * 0.4)
        dt = t - t_out - delay
        if dt <= 0.0:
            return 0.0, 1.0, 1.0
        sp = motion.sink()
        if sp is None:
            return h_travel, 0.72, 0.0
        ru = motion.run_up(near) or 0.0
        y, _ = sp.sample(0.0, -h_travel * ru, h_travel, dt)
        al = 1.0 - ease(dt / max(motion.sinking(), 1e-4))
        sc = lerp(1.0, 0.72, clamp(y / max(h_travel, 1.0)))
        return y, sc, al
    return 0.0, 1.0, 1.0


def eval_fade(t: float, t0: float, dur: float, a0: float, a1: float, delay: float = 0.0) -> float:
    if t < t0 + delay:
        return a0
    if dur <= 0.0:
        return a1
    return lerp(a0, a1, ease((t - t0 - delay) / dur))


# ---------------------------------------------------------------------------
# Liquid Glass parameters (exact defaults from crates/core/src/config.rs)
# ---------------------------------------------------------------------------


@dataclass
class LiquidParams:
    refraction: float = 68.0
    depth: float = 38.0
    dispersion: float = 48.0
    frost: float = 0.0
    light_angle: float = -45.0
    light_intensity: float = 54.0
    splay: float = 76.0
    border: float = 0.0
    dark: bool = True
    shadow_strength: float = 1.0
    shadow_radius: float = 34.0
    # Neutral tint matching crates/compose/src/glass.rs:488-496 for palette.top.a = 0.62
    pal_tint_a: float = 0.62


# ---------------------------------------------------------------------------
# GLSL 430 Shaders (1:1 port of liquid_gpu.rs + glass.rs compositor stack)
# ---------------------------------------------------------------------------

QUAD_VS = """#version 430
in vec2 in_pos;
uniform mat4 mvp;
uniform vec4 R;
out vec2 p;
out vec2 q;
void main() {
    q = in_pos * 0.5 + 0.5;
    p = R.xy + q * R.zw;
    gl_Position = mvp * vec4(p, 0.0, 1.0);
}
"""

# Exact 13-tap Gaussian blur kernel (crates/compose/src/liquid_gpu.rs::BLUR_PS_SRC)
LIQUID_BLUR_FS = """#version 430
in vec2 uv;
out vec4 o;
uniform sampler2D srcTex;
uniform vec2 dir;
void main() {
    const float w0 = 0.13298;
    const float w1 = 0.12580;
    const float w2 = 0.10621;
    const float w3 = 0.08005;
    const float w4 = 0.05387;
    const float w5 = 0.03237;
    const float w6 = 0.01737;
    const float total = w0 + 2.0 * (w1 + w2 + w3 + w4 + w5 + w6);
    vec3 c = textureLod(srcTex, uv, 0.0).rgb * w0;
    c += (textureLod(srcTex, uv + dir * 1.0, 0.0).rgb + textureLod(srcTex, uv - dir * 1.0, 0.0).rgb) * w1;
    c += (textureLod(srcTex, uv + dir * 2.0, 0.0).rgb + textureLod(srcTex, uv - dir * 2.0, 0.0).rgb) * w2;
    c += (textureLod(srcTex, uv + dir * 3.0, 0.0).rgb + textureLod(srcTex, uv - dir * 3.0, 0.0).rgb) * w3;
    c += (textureLod(srcTex, uv + dir * 4.0, 0.0).rgb + textureLod(srcTex, uv - dir * 4.0, 0.0).rgb) * w4;
    c += (textureLod(srcTex, uv + dir * 5.0, 0.0).rgb + textureLod(srcTex, uv - dir * 5.0, 0.0).rgb) * w5;
    c += (textureLod(srcTex, uv + dir * 6.0, 0.0).rgb + textureLod(srcTex, uv - dir * 6.0, 0.0).rgb) * w6;
    o = vec4(c / total, 1.0);
}
"""

# Exact GlassStyle::new shadow_pixels() (crates/compose/src/glass.rs:107-122)
SHADOW_FS = """#version 430
in vec2 p;
out vec4 o;
uniform vec2 rectPos;
uniform vec2 rectSize;
uniform float corner;
uniform float reach;
uniform float strength;
uniform float dropY;
uniform float alpha;
void main() {
    vec2 halfS = rectSize * 0.5;
    vec2 lp = p - (rectPos + halfS + vec2(0.0, dropY));
    vec2 qv = abs(lp) - halfS + corner;
    float d = length(max(qv, 0.0)) + min(max(qv.x, qv.y), 0.0) - corner;
    float soft = pow(1.0 - clamp(d / max(reach, 1.0) + 0.12, 0.0, 1.0), 3.0) * 0.62;
    float tight = pow(1.0 - clamp(d / max(reach * 0.22, 1.0), 0.0, 1.0), 2.0) * 0.30;
    float a = clamp((soft + tight) * strength, 0.0, 1.0) * alpha;
    if (a < 0.002) discard;
    o = vec4(0.0, 0.0, 0.0, a);
}
"""

# Exact GLASS_PS_SRC (crates/compose/src/liquid_gpu.rs:84-224) — PURE lens pass, zero tint baked in!
LIQUID_GLASS_FS = """#version 430
in vec2 p;
out vec4 o;
uniform sampler2D srcTex;    // half-res 4-pass Gaussian blurred backdrop
uniform sampler2D sharpTex;  // full-res sharp backdrop
uniform vec2 rectPos;
uniform vec2 rectSize;
uniform vec2 overlaySize;
uniform float corner;
uniform float depthPx;
uniform float refrAmp;
uniform float dispAmp;
uniform float dispBase;
uniform float frostT;
uniform vec2 lightDir;
uniform float intensity;
uniform float splay;
uniform float dark;
uniform float hasFrost;
uniform float border;
uniform float alpha;

float meniscusDeflect(float u, float ior) {
    float sinA = clamp((1.0 - u) * 0.78, 0.0, 0.78);
    float cosA = sqrt(max(1.0 - sinA * sinA, 0.08));
    float sinB = sinA / ior;
    float cosB = sqrt(max(1.0 - sinB * sinB, 0.01));
    float raw = min((sinA / cosA) - (sinB / cosB), 1.5);
    float sm = pow(max(1.0 - u, 0.0), 1.55);
    return raw * sm;
}

vec3 aberrateSample(sampler2D tex, vec2 uv, vec2 off) {
    const float fwd[3] = float[3](1.0, 2.0 / 3.0, 1.0 / 3.0);
    const float bwd[4] = float[4](0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0);
    vec3 s = vec3(0.0);
    for (int i = 0; i < 3; ++i) {
        float t = fwd[i];
        vec3 c = textureLod(tex, clamp(uv + t * off, 0.0, 1.0), 0.0).rgb;
        s.r += c.r * t;
        s.g += c.g * (1.0 - t);
    }
    for (int j = 0; j < 4; ++j) {
        float t = bwd[j];
        vec3 c = textureLod(tex, clamp(uv - t * off, 0.0, 1.0), 0.0).rgb;
        s.g += c.g * (1.0 - t);
        s.b += c.b * t;
    }
    return vec3(s.r * 0.5, s.g * (1.0 / 3.0), s.b * 0.5);
}

void main() {
    vec2 halfS = rectSize * 0.5;
    vec2 lp = p - (rectPos + halfS);
    vec2 ap = abs(lp);
    vec2 qv = ap - halfS + corner;
    float d = length(max(qv, 0.0)) + min(max(qv.x, qv.y), 0.0) - corner;
    if (d > 0.5) discard;

    vec2 invOv = 1.0 / max(overlaySize, vec2(1.0));
    vec2 screenUV = vec2(p.x * invOv.x, 1.0 - p.y * invOv.y);
    float frostMix = (hasFrost > 0.5) ? clamp(frostT * 3.0, 0.0, 1.0) : 0.0;
    float edgeAA = clamp(0.5 - d, 0.0, 1.0);

    if (d < -depthPx - 3.5) {
        vec2 cUV = clamp(screenUV, 0.0, 1.0);
        vec3 col = textureLod(hasFrost > 0.5 ? srcTex : sharpTex, cUV, 0.0).rgb;
        if (frostMix > 0.0 && frostMix < 1.0) {
            vec3 shc = textureLod(sharpTex, cUV, 0.0).rgb;
            col = mix(shc, col, frostMix);
        }
        float outA = edgeAA * alpha;
        o = vec4(col * outA, outA);
        return;
    }

    vec2 sp = vec2(lp.x >= 0.0 ? 1.0 : -1.0, lp.y >= 0.0 ? 1.0 : -1.0);
    vec2 g;
    if (qv.x > 0.0 || qv.y > 0.0) {
        vec2 m = max(qv, vec2(0.0));
        float len = max(length(m), 1e-5);
        g = (m / len) * sp;
    } else {
        float blendW = max(depthPx, corner) * 0.70;
        float t = clamp((qv.x - qv.y) / blendW * 0.5 + 0.5, 0.0, 1.0);
        float sm = t * t * (3.0 - 2.0 * t);
        vec2 n = vec2(sm * sp.x, (1.0 - sm) * sp.y);
        g = n / max(length(n), 1e-5);
    }

    float u = clamp(-d / max(depthPx, 1.0), 0.0, 1.0);
    float bevelMask = pow(max(1.0 - u, 0.0), 1.10);
    float deflect = meniscusDeflect(u, 1.52);
    float shift = deflect * refrAmp;
    vec2 gUV = vec2(g.x, -g.y);
    vec2 baseUV = clamp(screenUV - gUV * shift * invOv, 0.0, 1.0);

    vec3 col;
    if (dispAmp > 0.01 && dispBase > 0.05) {
        float disp = deflect * dispBase * dispAmp;
        col = (hasFrost > 0.5)
            ? aberrateSample(srcTex, baseUV, gUV * disp * invOv)
            : aberrateSample(sharpTex, baseUV, gUV * disp * invOv);
    } else {
        col = textureLod(hasFrost > 0.5 ? srcTex : sharpTex, baseUV, 0.0).rgb;
    }
    if (frostMix > 0.0 && frostMix < 1.0) {
        vec3 shc = textureLod(sharpTex, baseUV, 0.0).rgb;
        col = mix(shc, col, frostMix);
    }

    if (frostMix < 1.0) {
        float luma = dot(col, vec3(0.2126, 0.7152, 0.0722));
        float sat = 1.0 + (dark > 0.5 ? 0.28 : 0.22) * bevelMask * (1.0 - frostMix);
        col = clamp(mix(vec3(luma), col, sat), 0.0, 1.0);
    }

    float ndotl = -(g.x * lightDir.x + g.y * lightDir.y);
    float bp = bevelMask * bevelMask;
    float bevelHi = pow(max(ndotl, 0.0), 2.0) * bp * intensity * (0.18 + 0.22 * splay);
    float bevelOpp = pow(max(-ndotl, 0.0), 2.4) * bp * intensity * 0.12;
    col = clamp(col + bevelHi + bevelOpp, 0.0, 1.0);

    float shadeBand = clamp(1.0 - abs(d + 2.2) / 1.8, 0.0, 1.0);
    float shadeA = shadeBand * border * (dark > 0.5 ? 0.16 : 0.10) * (0.5 + 0.5 * abs(ndotl));
    col *= (1.0 - shadeA);

    float borderBand = clamp(1.0 - abs(d + 0.75) / 1.05, 0.0, 1.0);
    float fresnel = pow(clamp(1.0 - max(-d, 0.0) / 3.2, 0.0, 1.0), 2.0);
    float spec = pow(max(ndotl, 0.0), 1.8) * intensity;
    float opp = pow(max(-ndotl, 0.0), 2.2) * intensity * 0.55;
    float baseRim = (dark > 0.5 ? 0.18 : 0.26) * border;
    float rimA = clamp(borderBand * (baseRim + (0.85 * spec + 0.65 * opp) * border) + fresnel * 0.10 * border, 0.0, 1.0);

    float outA = (rimA + (1.0 - rimA)) * edgeAA * alpha;
    vec3 preRGB = (vec3(1.0) * rimA + col * (1.0 - rimA)) * edgeAA * alpha;
    o = vec4(preRGB, outA);
}
"""

# Separate Tint + Rim compositor layers matching Glass::style() (crates/compose/src/glass.rs:487-500)
TINT_RIM_FS = """#version 430
in vec2 p;
out vec4 o;
uniform vec2 rectPos;
uniform vec2 rectSize;
uniform float corner;
uniform vec4 tintTop;
uniform vec4 tintBot;
uniform float rimOp;
uniform float alpha;
void main() {
    vec2 halfS = rectSize * 0.5;
    vec2 lp = p - (rectPos + halfS);
    vec2 qv = abs(lp) - halfS + corner;
    float d = length(max(qv, 0.0)) + min(max(qv.x, qv.y), 0.0) - corner;
    float fillA = clamp(0.5 - d, 0.0, 1.0);
    if (fillA <= 0.0) discard;

    float yy = clamp((lp.y + halfS.y) / max(rectSize.y, 1.0), 0.0, 1.0);
    vec4 tint = mix(tintTop, tintBot, yy);
    vec4 outC = vec4(tint.rgb * tint.a, tint.a) * fillA;

    if (rimOp > 0.005) {
        float lineA = clamp(1.0 - abs(d + 0.5) / 0.85, 0.0, 1.0) * fillA;
        float ra = mix(rimOp, rimOp * 0.45, yy) * lineA;
        outC = vec4(vec3(ra), ra) + outC * (1.0 - ra);
    }
    o = outC * alpha;
}
"""

PIC_FS = """#version 430
in vec2 p;
in vec2 q;
out vec4 o;
uniform sampler2D tx;
uniform vec4 src;
uniform float alpha;
uniform vec4 clipRect;
uniform float clipR;
uniform vec2 overlaySize;
uniform vec2 scalePx;
float sdBox(vec2 pt, vec4 b, float r) {
    vec2 h = b.zw * 0.5;
    r = min(r, min(h.x, h.y));
    vec2 k = abs(pt - b.xy - h) - h + r;
    return length(max(k, 0.0)) + min(max(k.x, k.y), 0.0) - r;
}
void main() {
    vec4 c = texture(tx, src.xy + q * src.zw);
    float a = alpha;
    if (clipRect.z > 0.0) {
        vec2 sp = vec2(gl_FragCoord.x / scalePx.x, overlaySize.y - gl_FragCoord.y / scalePx.y);
        float d = sdBox(sp, clipRect, clipR);
        a *= clamp(0.5 - d / max(fwidth(d), 1e-5), 0.0, 1.0);
    }
    o = c * a;
}
"""

WALL_FS = (
    """#version 430
in vec2 uv;
out vec4 o;
uniform float dim;
uniform vec2 scaleUV;
"""
    + SILK
    + """
void main() {
    vec2 q = vec2(uv.x * scaleUV.x, 1.0 - uv.y * scaleUV.y);
    vec3 c = pow(clamp(silk(q) * dim, 0.0, 1.0), vec3(1.0 / 2.2));
    o = vec4(c, 1.0);
}
"""
)

COPY_FS = """#version 430
in vec2 uv;
out vec4 o;
uniform sampler2D tx;
void main() {
    o = textureLod(tx, uv, 0.0);
}
"""

CARD_FS = """#version 430
in vec2 p;
out vec4 o;
uniform vec4 b;
uniform float r;
uniform vec4 fillCol;
uniform vec4 rimCol;
uniform float alpha;
float sdBox(vec2 pt, vec4 box, float rr) {
    vec2 h = box.zw * 0.5;
    rr = min(rr, min(h.x, h.y));
    vec2 k = abs(pt - box.xy - h) - h + rr;
    return length(max(k, 0.0)) + min(max(k.x, k.y), 0.0) - rr;
}
void main() {
    float d = sdBox(p, b, r);
    float w = max(fwidth(d), 1e-5);
    float fillA = clamp(0.5 - d / w, 0.0, 1.0);
    float lineA = clamp(1.0 - abs(d + 0.75) / 1.0, 0.0, 1.0) * fillA;
    vec3 col = mix(fillCol.rgb, rimCol.rgb, lineA * rimCol.a);
    float a = (fillCol.a * fillA + rimCol.a * lineA * (1.0 - fillCol.a)) * alpha;
    o = vec4(col * a, a);
}
"""


def ortho_mvp(w: float, h: float) -> np.ndarray:
    return np.array(
        [
            [2.0 / w, 0.0, 0.0, -1.0],
            [0.0, -2.0 / h, 0.0, 1.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
        dtype="f4",
    )


def translate(tx: float, ty: float) -> np.ndarray:
    m = np.eye(4, dtype="f4")
    m[0, 3], m[1, 3] = tx, ty
    return m


def scale_around(cx: float, cy: float, sx: float, sy: float | None = None) -> np.ndarray:
    if sy is None:
        sy = sx
    m = np.eye(4, dtype="f4")
    m[0, 0], m[1, 1] = sx, sy
    m[0, 3] = cx * (1.0 - sx)
    m[1, 3] = cy * (1.0 - sy)
    return m


class LiquidStage(GL):
    """Exact OpenGL mirror of Smooth's Windows Composition + D3D11 Liquid Glass stack."""

    def __init__(self, w: int = 1920, h: int = 1080, logical_w: float = 1920.0, logical_h: float = 1080.0):
        super().__init__(w, h)
        self.lw, self.lh = logical_w, logical_h
        self.scale = w / logical_w
        self.mvp = ortho_mvp(logical_w, logical_h)
        c = self.ctx
        c.enable(M.BLEND)
        q = c.buffer(np.array([-1, -1, 1, -1, -1, 1, 1, 1], "f4").tobytes())

        def prog(fs: str, vs: str = QUAD_VS):
            p = c.program(vertex_shader=vs, fragment_shader=fs)
            vao = c.simple_vertex_array(p, q if vs is QUAD_VS else self.tri, "in_pos")
            return p, vao

        self.p_shadow, self.v_shadow = prog(SHADOW_FS)
        self.p_glass, self.v_glass = prog(LIQUID_GLASS_FS)
        self.p_tint, self.v_tint = prog(TINT_RIM_FS)
        self.p_pic, self.v_pic = prog(PIC_FS)
        self.p_card, self.v_card = prog(CARD_FS)
        self.p_blur, self.v_blur = prog(LIQUID_BLUR_FS, VS)
        self.p_wall, self.v_wall = prog(WALL_FS, VS)
        self.p_copy, self.v_copy = prog(COPY_FS, VS)

        self.main = self.fbo(w, h, dtype="f1", n=4)
        self.sharp = self.fbo(w, h, dtype="f1", n=4)
        bw, bh = max(16, w // 2), max(16, h // 2)
        self.blur_a = self.fbo(bw, bh, dtype="f1", n=4)
        self.blur_b = self.fbo(bw, bh, dtype="f1", n=4)
        self._last_frost_q = -1
        self.tex_cache: dict[str, M.Texture] = {}

    def load(self, path: str, im: Image.Image | None = None) -> M.Texture:
        if path not in self.tex_cache:
            img = (im or Image.open(path)).convert("RGBA")
            arr = np.asarray(img, dtype="f4")
            arr[..., :3] *= arr[..., 3:] / 255.0
            t = self.ctx.texture(img.size, 4, np.clip(arr + 0.5, 0, 255).astype("u1").tobytes())
            t.repeat_x = t.repeat_y = False
            t.filter = (M.LINEAR, M.LINEAR)
            self.tex_cache[path] = t
        return self.tex_cache[path]

    def begin(self):
        self.main.use()
        self.ctx.clear(0.0, 0.0, 0.0, 1.0)
        self._last_frost_q = -1

    def draw_silk(self, pal_name: str, time_s: float, light: float = 0.0, dim: float = 1.0):
        self.main.use()
        self.ctx.blend_func = (M.ONE, M.ZERO)
        self.p_wall["pal"].value = [rgb(c) for c in PAL[pal_name]]
        setu(self.p_wall, time=float(time_s), light=float(light), dim=float(dim), scaleUV=(self.lw / self.lh, 1.0))
        self.v_wall.render()

    def draw_wallpaper(self, path: str):
        t = self.load(path)
        self.main.use()
        self.ctx.blend_func = (M.ONE, M.ONE_MINUS_SRC_ALPHA)
        t.use(0)
        setu(self.p_pic, tx=0, src=(0.0, 0.0, 1.0, 1.0), alpha=1.0, clipRect=(0.0, 0.0, 0.0, 0.0), clipR=0.0, overlaySize=(self.lw, self.lh), scalePx=(self.scale, self.scale))
        self.p_pic["mvp"].write(self.mvp.T.tobytes())
        self.p_pic["R"].value = (0.0, 0.0, self.lw, self.lh)
        self.v_pic.render(M.TRIANGLE_STRIP)

    def draw_card(self, rect: tuple[float, float, float, float], r: float, fill: tuple[float, float, float, float], rim: tuple[float, float, float, float] = (1, 1, 1, 0.14), alpha: float = 1.0):
        if alpha <= 0.002:
            return
        self.main.use()
        self.ctx.blend_func = (M.ONE, M.ONE_MINUS_SRC_ALPHA)
        pad = 2.0
        self.p_card["mvp"].write(self.mvp.T.tobytes())
        self.p_card["R"].value = (rect[0] - pad, rect[1] - pad, rect[2] + pad * 2, rect[3] + pad * 2)
        setu(self.p_card, b=rect, r=float(r), fillCol=fill, rimCol=rim, alpha=float(alpha))
        self.v_card.render(M.TRIANGLE_STRIP)

    def capture_backdrop(self, frost_val: float = 0.0):
        self.ctx.blend_func = (M.ONE, M.ZERO)
        self.main.t.use(0)
        self.sharp.use()
        setu(self.p_copy, tx=0)
        self.v_copy.render()

        if frost_val > 0.05:
            frost_t = clamp(frost_val / 24.0, 0.0, 1.0)
            frost_q = int(round(frost_t * 200.0))
            if self._last_frost_q != frost_q:
                inv_w = 1.0 / self.blur_a.width
                inv_h = 1.0 / self.blur_a.height
                s = frost_t * self.scale
                passes = [
                    (self.sharp.t, self.blur_a, (inv_w * s * 0.95, 0.0)),
                    (self.blur_a.t, self.blur_b, (0.0, inv_h * s * 0.95)),
                    (self.blur_b.t, self.blur_a, (inv_w * s * 1.95, 0.0)),
                    (self.blur_a.t, self.blur_b, (0.0, inv_h * s * 1.95)),
                ]
                for src, dst, direction in passes:
                    dst.use()
                    src.use(0)
                    setu(self.p_blur, srcTex=0, dir=direction)
                    self.v_blur.render()
                self._last_frost_q = frost_q
        self.main.use()

    def draw_glass(self, rect: tuple[float, float, float, float], corner: float, liq: LiquidParams, alpha: float = 1.0, mvp: np.ndarray | None = None):
        """Exact 4-layer stack from Glass::style(): shadow -> gpu_lens -> neutral tint -> rim."""
        if alpha <= 0.002 or rect[2] < 2.0 or rect[3] < 2.0:
            return
        self.main.use()
        self.ctx.blend_func = (M.ONE, M.ONE_MINUS_SRC_ALPHA)
        mat = self.mvp if mvp is None else mvp
        sw, sh = float(rect[2]), float(rect[3])
        rx, ry = float(rect[0]), float(rect[1])
        min_half = max(1.0, min(sw * 0.5, sh * 0.5))
        c_rad = max(1.0, min(float(corner), min_half))

        # 1. Shadow (crates/compose/src/glass.rs::shadow_pixels)
        if liq.shadow_strength > 0.005 and liq.shadow_radius >= 1.0:
            reach = float(liq.shadow_radius)
            drop_y = round(reach * 0.18)
            pad = reach + 4.0
            self.p_shadow["mvp"].write(mat.T.tobytes())
            self.p_shadow["R"].value = (rx - pad, ry - pad + drop_y, sw + pad * 2.0, sh + pad * 2.0)
            setu(
                self.p_shadow,
                rectPos=(rx, ry),
                rectSize=(sw, sh),
                corner=c_rad,
                reach=reach,
                strength=float(liq.shadow_strength),
                dropY=drop_y,
                alpha=float(alpha),
            )
            self.v_shadow.render(M.TRIANGLE_STRIP)

        # 2. Pure GPU Liquid Glass lens (crates/compose/src/liquid_gpu.rs::GLASS_PS_SRC)
        self.blur_b.t.use(0)
        self.sharp.t.use(1)
        depth_px = clamp(liq.depth, 3.0, min_half)
        refr_amp = (liq.refraction / 100.0) * depth_px * 1.45
        disp_amp = (liq.dispersion / 100.0) * 0.65
        disp_base = max(refr_amp, depth_px * 0.16 * disp_amp) if disp_amp > 0.01 else refr_amp
        rad = math.radians(liq.light_angle)
        self.p_glass["mvp"].write(mat.T.tobytes())
        self.p_glass["R"].value = (rx - 2.0, ry - 2.0, sw + 4.0, sh + 4.0)
        setu(
            self.p_glass,
            srcTex=0,
            sharpTex=1,
            rectPos=(rx, ry),
            rectSize=(sw, sh),
            overlaySize=(self.lw, self.lh),
            corner=c_rad,
            depthPx=float(depth_px),
            refrAmp=float(refr_amp),
            dispAmp=float(disp_amp),
            dispBase=float(disp_base),
            frostT=float(clamp(liq.frost / 24.0, 0.0, 1.0)),
            lightDir=(math.cos(rad), math.sin(rad)),
            intensity=float(clamp(liq.light_intensity / 100.0, 0.0, 1.0)),
            splay=float(clamp(liq.splay / 100.0, 0.0, 1.0)),
            dark=1.0 if liq.dark else 0.0,
            hasFrost=1.0 if liq.frost > 0.05 else 0.0,
            border=float(clamp(liq.border / 100.0, 0.0, 1.0)),
            alpha=float(alpha),
        )
        self.v_glass.render(M.TRIANGLE_STRIP)

        # 3 & 4. Separate neutral Tint gradient + optional 1px Rim (crates/compose/src/glass.rs:487-500)
        a = clamp(liq.pal_tint_a * 0.45, 0.0, 0.35)
        trgb = (0.04, 0.05, 0.07) if liq.dark else (1.0, 1.0, 1.0)
        self.p_tint["mvp"].write(mat.T.tobytes())
        self.p_tint["R"].value = (rx - 2.0, ry - 2.0, sw + 4.0, sh + 4.0)
        setu(
            self.p_tint,
            rectPos=(rx, ry),
            rectSize=(sw, sh),
            corner=c_rad,
            tintTop=(*trgb, a),
            tintBot=(*trgb, a * 0.8),
            rimOp=float(clamp(liq.border / 100.0, 0.0, 1.0)),
            alpha=float(alpha),
        )
        self.v_tint.render(M.TRIANGLE_STRIP)

    def draw_layer(
        self,
        path: str,
        rect: tuple[float, float, float, float],
        alpha: float = 1.0,
        clip_rect: tuple[float, float, float, float] = (0.0, 0.0, 0.0, 0.0),
        clip_r: float = 0.0,
        mvp: np.ndarray | None = None,
    ):
        if alpha <= 0.002 or rect[2] < 1.0 or rect[3] < 1.0:
            return
        t = self.load(path)
        self.main.use()
        self.ctx.blend_func = (M.ONE, M.ONE_MINUS_SRC_ALPHA)
        t.use(0)
        self.p_pic["mvp"].write((self.mvp if mvp is None else mvp).T.tobytes())
        self.p_pic["R"].value = (float(rect[0]), float(rect[1]), float(rect[2]), float(rect[3]))
        setu(self.p_pic, tx=0, src=(0.0, 0.0, 1.0, 1.0), alpha=float(alpha), clipRect=clip_rect, clipR=float(clip_r), overlaySize=(self.lw, self.lh), scalePx=(self.scale, self.scale))
        self.v_pic.render(M.TRIANGLE_STRIP)

    def read_rgb(self) -> np.ndarray:
        raw = self.main.read(components=3, alignment=1)
        return np.frombuffer(raw, dtype="u1").reshape(self.h, self.w, 3)[::-1].copy()
