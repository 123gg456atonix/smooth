# Performance

Measured benchmarks on Smooth comparing **`v0.6.0-fork.3.3`** vs **`v0.7.1.2`** (plus the earlier **`v0.6.0-fork.3.1` → `v0.6.0-fork.3.2`** Live Liquid Glass region-capture comparison below).

## Test System

| Component | Spec |
|---|---|
| CPU | AMD Ryzen 5 7500F (6 cores / 12 threads) |
| GPU | NVIDIA GeForce RTX 5060 (1920 × 1080 @ 60 Hz) |
| RAM | 15.7 GB (16 GB installed) |
| OS | Windows 11 Pro (Build 26200) |
| Methodology | `smooth.exe --try` with an isolated clone of the same user `config.toml` (`material = "glass"`, `glass = "live"`, `wallpaper_engine = true`, `downloads = true`, `chromium_downloads = true`), 10 s settle + `n = 12` 1 Hz samples |

---

## `v0.6.0-fork.3.3` vs `v0.7.1.2` (Head-to-Head)

| Metric | `v0.6.0-fork.3.3` | **`v0.7.1.2`** | Change |
|---|---:|---:|---:|
| **Executable Size** | `5.06 MB` | **`4.30 MB`** | **`-0.76 MB` (`-15.0%`)** |
| **CPU (% of 1 core)** | `5.66%` | `5.73%` | `+0.07%` (flat) |
| **CPU (% total)** | `0.47%` | `0.48%` | `+0.01%` (flat) |
| **GPU Avg** | `1.38%` | `1.92%` | `+0.54%` |
| **GPU Peak (1 s sample)** | `1.65%` | `7.01%` | `+5.36%` *(single transient spike)* |
| **Working Set RAM** | `152.58 MB` | `207.49 MB` | `+54.91 MB` (`+36.0%`) |
| **Private Bytes RAM** | `151.15 MB` | `203.30 MB` | `+52.15 MB` (`+34.5%`) |
| **Dedicated VRAM** | `39.81 MB` | `42.50 MB` | `+2.69 MB` (`+6.8%`) |
| **Shared VRAM** | `6.04 MB` | `18.76 MB` | `+12.72 MB` (`+210.6%`) |

### Analysis & Tradeoffs
- **Smaller binary (`-15%`):** `v0.7.1.2` dropped from `5.06 MB` to **`4.30 MB`** even after merging upstream `0.7.1`, 40 languages, Start folders, Antigravity CLI support, Download Tracker, Clean Memory, and Network Apps.
- **CPU stays flat:** Steady-state CPU stayed essentially identical (`5.66%` vs `5.73%` of one core; `0.47%` vs `0.48%` total).
- **Higher RAM & Shared VRAM in `v0.7.1.2`:** Private memory rose `+52 MB` and Shared VRAM rose `+12.7 MB` with the full live-glass + downloads + Wallpaper Engine config active. Key contributors include the **6-slot `Ramp` staging ring** (prevents GPU stalls / menu-open stutter and enables device-lost recovery), **`MagCapture` pooling**, **`frost_blur_q` caching**, **upstream `0.7.1` features** (OCR/clipboard, calendar, 40-language catalogs), and **background download tracking** (`Steam` + Chromium `shared_proto_db`).
- **Next optimization targets:** Re-evaluating the 6-slot `Ramp` ring depth (e.g. 2–3 slots instead of 6), trimming staging texture lifetimes when panels close, and measuring per-feature RSS with `downloads = false` / `wallpaper_engine = false` / `material = "blur"`.

---

## Historical: Live Liquid Glass Optimization (`v0.6.0-fork.3.1` → `v0.6.0-fork.3.2`)

Before/after comparison of **Live Liquid Glass** crediting **[RuslanAdyghe/smooth-light](https://github.com/RuslanAdyghe/smooth-light)** (`0.6.0-light.2`) for the region-based live capture architecture (`material = "glass"`, `glass = "live"`, `refraction = 100`, `depth = 51`, `dispersion = 37`, `frost = 7.5`, `splay = 78`, `border = 0`, `shadow = false`, Wallpaper Engine + Chrome/Terminal/Discord maximized, `n = 12` 1 Hz samples after 10 s settle):

| Metric | Before (`0.6.0-fork.3.1`) | `liquid-glass-perf.patch`\* | `Smooth Light` (`0.6.0-light.2`) | **After (`0.6.0-fork.3.2`)** |
|---|---:|---:|---:|---:|
| **CPU (% of 1 core)** | `33.08%` | `29.26%` | **`0.96%`** | **`3.32%`** (`-90.0%`, `10×` lower) |
| **CPU (% total)** | `2.76%` | `2.44%` | **`0.08%`** | **`0.28%`** |
| **GPU Total (avg)** | `19.55%` (min `15.41%`) | `13.85%` steady | **`0.51%`** | **`0.81%`** (`-95.9%`, `24×` lower) |
| **GPU Copy Engine** | `0.14%` | `0.03%` | **`0.00%`** | **`0.01%`** |
| **Working Set RAM** | `171.44 MB` | `170.32 MB` | `152.32 MB` | **`144.48 MB`** (`-27.0 MB`) |
| **Private Bytes RAM** | `172.58 MB` | `182.76 MB` | `158.53 MB` | **`158.48 MB`** (`-14.1 MB`) |
| **Dedicated VRAM** | **`54.03 MB`** | `56.10 MB` | `54.07 MB` | `55.97 MB` |
| **Shared VRAM** | `20.30 MB` | `20.41 MB` | `8.53 MB` | **`8.35 MB`** (`-58.9%`, `2.4×` lower) |

*\*`liquid-glass-perf.patch` was measured earlier on `d8a28b7` with Wallpaper Engine visible and `frost = 11.5`.*

### Why Region Capture Worked
- **Watch only behind visible glass** (`crates/core/src/live.rs`, `crates/shell/src/overlay.rs`, `crates/shell/src/jobs.rs`): Replaced unconditional 60 Hz full-screen `1920 × 1080` (`8.29 MB`) `MagCapture` with tight 8px-quantized bounding strips (`Eye` slots).
- **Dirty-rect GPU patching** (`crates/compose/src/liquid_gpu.rs`): Partial `D3D11_BOX` `UpdateSubresource` uploads only changed rectangles.
- **Adaptive pacing & magnifier reuse** (`crates/platform/src/wallpaper.rs`, `crates/shell/src/jobs.rs`): Adaptive `Pace` (`16.6 ms` moving → `100 ms` bar / `40 ms` panel resting), dynamic `timeBeginPeriod(1)`, and `MagCapture::resize()`.

## Credits

Live Liquid Glass region capture, dirty-rect patching, adaptive pacing, and magnifier reuse are adapted from **[smooth-light](https://github.com/RuslanAdyghe/smooth-light)** by **[RuslanAdyghe](https://github.com/RuslanAdyghe)**.
