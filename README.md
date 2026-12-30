<p align="center"><img src="docs/images/banner.webp" width="100%" alt="Smooth floating bar over three wallpapers showing adaptive glass, music, a message, and volume"></p>
<h1 align="center">Smooth <small>(123gg456atonix fork · v0.7.1.2)</small></h1>
<p align="center">A fast, native Windows 11 shell written in Rust: a floating bar of glass islands, one expanding pill, and hardware-accelerated Liquid Glass.</p>
<p align="center">
  <a href="https://github.com/123gg456atonix/smooth/releases/latest"><strong>Download Latest</strong></a> ·
  <a href="#whats-different-from-upstream"><strong>Fork Features</strong></a> ·
  <a href="https://github.com/fursonek/smooth">Upstream (fursonek/smooth)</a> ·
  <a href="https://discord.gg/ypYdthMUR6">Discord</a> ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

![Dark theme: Quick Settings, Home panel with solar phase icon, Start menu, and floating bar](docs/images/dark.jpg)

Smooth replaces the Windows 11 taskbar, Start menu, Alt+Tab switcher, and Quick Settings with a single native Rust executable drawn directly by the Windows compositor. No browser engine, no background service, no account.

> **Try it safely first:** `smooth.exe --try` runs Smooth right beside your normal Windows taskbar without hiding it or grabbing global keys. Built on upstream [`fursonek/smooth`](https://github.com/fursonek/smooth) **0.7.1** with fork features & fixes through **v0.7.1.2**.

---

## What's different from upstream

This fork tracks upstream **`fursonek/smooth` v0.7.1** and adds **Liquid Glass**, deep customization controls, system utilities, unified download tracking, Wallpaper Engine integration, and stability fixes.

### 1. Liquid Glass (D3D11 GPU shader)

Switch between classic frosted blur and real-time hardware-accelerated **Liquid Glass** with bevel refraction, chromatic dispersion, directional lighting, frost caching, anti-tear double-capture confirmation, and panel-over-panel backdrop isolation.

<p align="center"><img src="docs/images/features/liquid-glass.jpg" width="88%" alt="Settings Appearance showing Material set to Glass with expanded Liquid Glass options: Refraction, Depth, Dispersion, Frost, Light angle, Light intensity, Splay"></p>

- Toggle **Blur | Glass** in *Settings → Appearance* (with live confirmation warning).
- Expand **Liquid Glass options** to tune **Refraction**, **Depth**, **Dispersion**, **Frost**, **Light angle**, **Light intensity**, **Splay**, and **Glass border**.
- Includes a 6-slot `Ramp` ring with `DXGI_ERROR_DEVICE_REMOVED` / `DEVICE_RESET` recovery and frost-blur caching for smoother menu opens.

### 2. Appearance, Shadows, Maximized Backdrop & Accent Wheel

Fine-tune every surface and interaction from *Settings → Appearance*:

<table>
  <tr>
    <td width="50%"><img src="docs/images/features/appearance-controls.jpg" alt="Shadows, Shadow radius, Shadow opacity, Darken when maximized, and Round corners controls"></td>
    <td width="50%"><img src="docs/images/features/accent-press.jpg" alt="Accent colour picker with Automatic, Windows, and custom colour wheel beside Press style"></td>
  </tr>
  <tr>
    <td><strong>Shadows &amp; Maximized Backdrop:</strong> Toggle drop shadows, tune radius (<code>0–64 px</code>) and rounded opacity (<code>0–100%</code>), and darken the bar smoothly when a window is maximized.</td>
    <td><strong>Accent Wheel &amp; Press Style:</strong> Choose <strong>Automatic</strong> (from wallpaper), <strong>As in Windows</strong>, or a custom HSV <strong>colour wheel</strong> with brightness slider and editable <code>#hex</code> field. Pick <strong>Bubbly</strong>, <strong>macOS</strong>, or <strong>Windows</strong> press animations.</td>
  </tr>
</table>

### 3. Visual Bar Layout Picker

Drag-and-drop preview cards inside *Settings → Bar* show live bar layouts (**Middle** vs **As in Windows**, including upright vertical bar scaling) with a one-click **Reset the layout** button.

<p align="center"><img src="docs/images/features/bar-layout.jpg" width="88%" alt="Settings Bar page showing visual Middle and As in Windows layout cards and Reset the layout button"></p>

### 4. Clean Memory & Network Apps

Two practical system tools built right into the bar's hardware panels:

<table>
  <tr>
    <td width="50%" align="center"><img src="docs/images/features/clean-memory.jpg" alt="Memory panel featuring the Clean memory button at the bottom"></td>
    <td width="50%" align="center"><img src="docs/images/features/network-apps.jpg" alt="Network panel showing Download and Upload arrow icons and Using the network section"></td>
  </tr>
  <tr>
    <td><strong>Clean memory:</strong> One-click button on the <strong>Memory</strong> panel that runs both <em>Free up RAM</em> (empty working sets) and <em>Clear Standby RAM</em> (flush modified list, purge low-priority &amp; full standby lists, flush file cache) on a background thread. Adapted from <a href="https://github.com/sarasen33pl-bit/MemoryOptimizer">MemoryOptimizer</a> (MIT).</td>
    <td><strong>Apps using the network:</strong> Live <em>Using the network</em> list inside the <strong>Network</strong> panel, plus clean up/down arrow icons on the Upload and Download cards.</td>
  </tr>
</table>

### 5. Wallpaper Engine & Device Batteries

Enable both directly in *Settings → Islands*:

<table>
  <tr>
    <td width="50%"><img src="docs/images/features/islands-extras.jpg" alt="Settings Islands showing Wallpaper Engine toggle and Device batteries island placement"></td>
    <td width="50%"><img src="docs/images/features/wallpaper-engine.jpg" alt="Wallpaper panel showing All, Wallpaper Engine, and Windows tabs with thumbnail grid"></td>
  </tr>
  <tr>
    <td><strong>Device batteries island:</strong> Dedicated bar island and panel for wireless mice, keyboards, headsets, and Bluetooth peripheral battery levels.</td>
    <td><strong>Wallpaper Engine:</strong> Browse Steam Workshop projects alongside Windows wallpapers under <strong>All | Wallpaper Engine | Windows</strong>, with Play/Pause and Open controls plus elevation-mismatch handling.</td>
  </tr>
</table>

### 6. Unified Downloads & Windows Notification Sound

Zero-extension download tracking and native Windows notification sound support in *Settings → Notifications*:

<table>
  <tr>
    <td width="50%"><img src="docs/images/features/downloads.jpg" alt="Settings Notifications showing Downloads toggle plus Chrome/Edge/Brave and Firefox toggles"></td>
    <td width="50%"><img src="docs/images/features/notification-sound.jpg" alt="Settings Notifications showing Notification sound toggle and Change notification sound button"></td>
  </tr>
  <tr>
    <td><strong>Unified Downloads:</strong> Track <strong>Steam</strong>, <strong>Chrome / Edge / Brave</strong> (<code>shared_proto_db</code>), and <strong>Firefox</strong> (<code>downloads.json</code>) downloads right in the center pill and Home panel with a dual speed/disk graph—no browser extension required.</td>
    <td><strong>Notification sound:</strong> Play the Windows default notification sound when new alerts arrive, with a shortcut button straight to Windows Sound settings to customize it.</td>
  </tr>
</table>

### 7. AI Limits with Antigravity CLI & Official Brand Marks

Combines upstream account tracking with native **Antigravity CLI** (`agy usage --json`) support and official **Claude**, **OpenAI / Codex**, and **Antigravity** brand marks.

<table>
  <tr>
    <td width="58%"><img src="docs/images/features/ai-limits-settings.jpg" alt="Settings AI limits showing T3 Code, Claude, Codex, and Antigravity toggles"></td>
    <td width="42%" align="center"><img src="docs/images/features/ai-limits.jpg" alt="AI limits panel with official Claude and Codex brand marks and pace projections"></td>
  </tr>
</table>

### 8. Music Pill Controls (Shuffle & Repeat)

Hover over the music pill for instant playback controls including **Shuffle**, **Previous**, **Play / Pause**, **Next**, and **Repeat** (Off / All / One) whenever the active player supports them.

<p align="center"><img src="docs/images/features/music-controls.png" width="44%" alt="Music pill hover controls showing album art, Shuffle, Previous, Pause, Next, and Repeat buttons"></p>

### 9. Sun & Moon Greeting Icon & 4-Step First-Time Welcome

<table>
  <tr>
    <td width="44%" align="center"><img src="docs/images/features/home-sky.jpg" alt="Home panel displaying the golden sun sky phase icon next to Good afternoon, Ada"></td>
    <td width="56%" align="center"><img src="docs/images/features/welcome-material.jpg" alt="Welcome Step 3 of 4 showing Blur and Liquid Glass material selection cards"></td>
  </tr>
  <tr>
    <td><strong>Live sky phase icon:</strong> 5 solar phases and 8 synodic moon phases rendered as crisp vector icons next to the Home greeting.</td>
    <td><strong>4-step Welcome wizard:</strong> Adds a dedicated <strong>Material</strong> choice step (<em>Blur</em> vs <em>Liquid Glass</em>) between Look and Permissions.</td>
  </tr>
</table>

### More Fork Additions & Fixes

- **Fork auto-updater & 4-part versions:** Points update checks to [`123gg456atonix/smooth`](https://github.com/123gg456atonix/smooth) with 4-part `Version(a, b, c, d)` parsing (`0.7.1.x`).
- **Custom Start logo:** Choose a custom picture for the Start button under *Settings → Bar* (also used in the Welcome dialog).
- **Taskbar & window polish:** Top-left app icon on window previews (no fallback plate once a live thumbnail loads), `Win+X` letter shortcuts, tray click fixes, `Win` key handling over elevated decoys, and invisible fullscreen detection.
- **Drag-and-drop & elevation:** Cross-UIPI drag-and-drop fixes when running elevated, plus `run_plain()` medium-integrity launches for apps opened from elevated Smooth.
- **Stability & performance:** Clean background-worker shutdown (`notify`, `download_track`, `stats`), `MagCapture` pooling, tighter anti-tear detection, and cached frost blur.

---

## Core Experience

![Light theme: Weather with UV and air quality, Home panel, Start menu, and floating bar](docs/images/light.jpg)

![Clipboard history panel with QR/OCR actions and a screenshot waiting in the pill](docs/images/clipboard.jpg)

<p align="center"><a href="https://discord.gg/ypYdthMUR6"><img src="docs/images/discord.webp" width="100%" alt="Join us on Discord: get help, show your desktop, talk to the people who build it"></a></p>

---

## Detailed Guide & Reference

<details>
<summary><strong>Full feature overview (bar, pill, Start, clipboard, Quick Settings, languages)</strong></summary>

<br>

- **The bar** has one island per thing: apps, date and weather, memory, processor, graphics card, disks, network, device batteries, AI plan limits, GitHub activity, screen time, and wallpaper. Drag islands and apps to reorder them, place them on the left, middle, or right, or turn on a full-width strip of glass. Icons magnify on hover, windows show live draggable previews, and demanding apps turn amber. Runs on every screen—bottom, top, left, or right—and can auto-hide always or only when a window reaches it.
- **Window media controls:** Hover over a media player on the bar to play, pause, or skip tracks from its preview (controlled via *Settings → Home panel → Music*).
- **Tactile motion:** Spring-based animations with **Springy** and **Calm** styles, three speeds, and selectable press styles (**Bubbly**, **macOS**, **Windows**). Respects Windows reduced-motion settings, power-saving mode, and high-contrast themes.
- **The center pill** shows what matters right now: live music with a sound wave and hover controls, running timers, upcoming events, active downloads, notifications, volume/brightness changes, microphone/camera indicators, and login codes. Click it to open the **Home panel**:
  - music player with seeking, per-app volume, and optional synced lyrics;
  - timer, stopwatch, and focus mode;
  - stash of recent copies and dropped files;
  - to-do list, notifications, and calendar (natural phrasing like *"Dentist at 3 pm tomorrow"*, plus optional Persian, Islamic, Hebrew, or Lunar second calendars).
- **Clipboard (<kbd>Win</kbd>+<kbd>V</kbd>):** Searchable texts, links, colors, files, and images with OCR text copy and QR codes for links. Stored locally and encrypted for your Windows account.
- **Screenshots:** Fly into the pill to drag straight into chats/folders, inspect, annotate, or auto-save to the clipboard list.
- **Start & Search (<kbd>Win</kbd>):** Apps, Steam games, desktop programs, Windows settings/tools, indexed files, math (`today + 90`), quick commands (`timer 10`, `yt lo-fi`, `gh rust`), typo/layout tolerance (English ↔ Russian), folders, and web search.
- **Alt+Tab:** Live window switcher with instant type-to-filter, number keys, and Delete / Ctrl+W to close.
- **Touch support:** Tap, long-press context menus, inertial scrolling, and automatic repositioning above the Windows touch keyboard.
- **AI plan limits & agents:** Live remaining limits and pace projections from [T3 Code](https://github.com/pingdotgg/t3code), Claude app / Claude Code, Codex, Orca, Antigravity CLI, or custom JSON / `https://` sources. Optional pill alerts for T3 Code, GitHub Copilot, and OpenCode/OpenChamber agent sessions.
- **Quick Settings (<kbd>Win</kbd>+<kbd>A</kbd>):** Wi-Fi, Bluetooth with device batteries, sound output, per-app volume mixer, brightness (including external monitors), power mode, color picker, night light, customizable tiles, USB eject, and notification-area tray icons.
- **40 languages:** English, Bahasa Indonesia, Català, Čeština, Dansk, Deutsch, Eesti, Español, Français, Hrvatski, Italiano, Latviešu, Lietuvių, Magyar, Nederlands, Norsk bokmål, Polski, Português, Română, Slovenčina, Slovenščina, Srpski, Suomi, Svenska, Tiếng Việt, Türkçe, Ελληνικά, Български, Қазақша, Русский, Українська, العربية, فارسی, हिन्दी, বাংলা, ไทย, 日本語, 简体中文, 繁體中文, and 한국어 (with RTL layout for Arabic and Persian). Contributions are welcome—see [CONTRIBUTING.md](CONTRIBUTING.md#languages).

</details>

<details>
<summary><strong>Keyboard &amp; mouse shortcuts</strong></summary>

<br>

| Keys / Action | Behavior |
|---|---|
| <kbd>Win</kbd> or <kbd>Ctrl</kbd>+<kbd>Esc</kbd> | Open Start &amp; search (<kbd>→</kbd> reaches result actions) |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | Focus that app on the bar (+<kbd>Shift</kbd> for a new window) |
| <kbd>Win</kbd>+<kbd>A</kbd> | Open Quick Settings |
| <kbd>Win</kbd>+<kbd>X</kbd> or right-click Start | Windows tools menu; press the letter beside an entry (<kbd>U</kbd> <kbd>U</kbd> shuts down, <kbd>U</kbd> <kbd>R</kbd> restarts) |
| <kbd>Win</kbd>+<kbd>N</kbd> | Notifications in the Home panel |
| <kbd>Win</kbd>+<kbd>Ctrl</kbd>+<kbd>V</kbd> | Per-app volume mixer &amp; output selector |
| <kbd>Win</kbd>+<kbd>B</kbd> | Focus notification-area tray icons (arrows to move, <kbd>Shift</kbd>+<kbd>F10</kbd> / Menu key for context menu) |
| <kbd>Win</kbd>+<kbd>V</kbd> | Clipboard history (<kbd>Ctrl</kbd>+<kbd>Enter</kbd> copy only, <kbd>Ctrl</kbd>+<kbd>P</kbd> pin, <kbd>Ctrl</kbd>+<kbd>Tab</kbd> filter) |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | Live window switcher |
| Wheel over pill / status | Volume (or virtual desktops via *Settings → Bar → Mouse wheel over the bar*) |
| Middle-click on an app | New window (or close all windows via *Settings → Apps and windows*) |
| Drag a pinned app in Start | Reorder, or drop onto another to create a folder (<kbd>Ctrl</kbd>+arrows without a mouse) |
| <kbd>Shift</kbd>+click on an app | Open a new window |
| Wheel over an app | Cycle its windows or change its volume (configurable) |
| Drag a window preview | Move window, including across monitors (<kbd>Esc</kbd> cancels) |
| Drop a file on an app | Open with that app (or hover to bring windows forward) |
| Drop a shortcut / `.exe` on the bar | Pin it there |
| Right-click | Context menu (<kbd>Shift</kbd>+right-click tray icon to pin, unpin, or quit) |
| <kbd>Shift</kbd>+*Restart* | Reboot into Windows recovery options |

</details>

<details>
<summary><strong>Bar, monitors, tray icons &amp; notification tips</strong></summary>

<br>

- **Floating panels:** Turn on *Settings → Bar → Floating panels* to open Start, Quick Settings, and panels above the bar without shifting its icons.
- **Multi-monitor:** Toggle *Settings → Bar → On every screen*, choose whether each bar shows all apps or only its monitor's apps, and pick per-screen settings from *Settings for* at the top of *Bar* and *Islands*.
- **Show desktop &amp; Virtual desktops:** Enable either in *Settings → Islands*; drag to reposition anywhere on the bar.
- **Missing windows:** Check *Settings → Apps and windows → Always show* to reveal tool/overlay windows that ask to be hidden.
- **Tray icons:** Drag icons from Quick Settings onto the bar, click *Pin icons*, or configure *Settings → Islands → Tray icons*. Enable *An arrow for the other tray icons* to open unpinned icons from a compact popup beside the bar.
- **Duplicate notifications:** In *Settings → Notifications*, either keep the pill (*Hide the banners of Windows*) or keep Windows banners (*Show new ones → Off*). Keep notifications enabled in Windows' notification center so Smooth can read them. Right-click any alert to mute its app or ignore flashing alone.

</details>

<details>
<summary><strong>Taskbar safety, installation, building &amp; updates</strong></summary>

<br>

### Your taskbar always comes back
- Explorer's taskbar state is recorded **before** hiding it.
- A tiny watchdog process (< 1 MB) restores the taskbar automatically if Smooth quits, crashes, or is terminated—even as a process tree.
- No system files are patched, nothing is injected into other processes, and administrator rights are not required.
- Emergency recovery: `smooth.exe --restore`.

### Installing &amp; running
Download `smooth.exe` from the [latest release](https://github.com/123gg456atonix/smooth/releases/latest) (Windows 11, x64):

```powershell
smooth.exe --try        # run beside the Windows taskbar, no keys taken
smooth.exe              # replace the taskbar normally
smooth.exe --install    # copy to %LOCALAPPDATA%\Programs\Smooth with a shortcut
smooth.exe --quit       # exit the running instance
smooth.exe --uninstall  # remove Smooth and its startup entry
smooth.exe --restore    # restore the Windows taskbar
```

Verify downloads against the `SHA256SUMS.txt` asset on the release page:

```powershell
(Get-FileHash .\smooth.exe -Algorithm SHA256).Hash
```

Config, to-dos, and clipboard data live in `%LOCALAPPDATA%\Smooth` (`config.toml` hot-reloads when saved). Export/import settings under *Settings → Privacy*.

### Building from source
Requires Windows 11, [Rust](https://rustup.rs) (1.90+), and Visual Studio C++ Build Tools:

```powershell
cargo build --release --locked
# Output: target\release\smooth.exe
```

### Updates &amp; Defender false positives
- In-app updates check [`123gg456atonix/smooth`](https://github.com/123gg456atonix/smooth/releases) using 4-part fork versions (`0.7.1.x`). Nothing installs until you click *Update now*, and you can disable checks under *Settings → About*.
- If Microsoft Defender flags an unsigned build (especially `!ml` detections), verify the SHA-256 hash matches `SHA256SUMS.txt`, keep Defender enabled, and submit it as a [suspected false alarm](https://www.microsoft.com/wdsi/filesubmission).

</details>

<details>
<summary><strong>Performance &amp; privacy</strong></summary>

<br>

### Footprint (upstream baseline, Windows 11 build 26300, Ryzen 7 9800X3D)
| Metric | Value |
|---|---|
| Release binary | ~4.3 MB single executable |
| Cold start to visible bar | ~120–150 ms |
| Private memory (1080p, Blur mode) | ~20 MB (44 MB after Start populates) |
| Private memory (three screens) | ~26 MB |
| Idle CPU | 0.2–0.4% of one core |
| Guard watchdog process | < 1 MB |

*Note: Enabling real-time **Liquid Glass** (D3D11) trades modest extra GPU usage for live bevel refraction and dispersion. Choose **Blur** or **Wallpaper** glass mode for minimal GPU/battery cost.*

### Privacy &amp; network access
Zero telemetry, zero accounts. Network requests only occur for features you enable:

| Feature | Destination |
|---|---|
| Update checks *(can be disabled in Settings → About)* | [GitHub Releases](https://github.com/123gg456atonix/smooth/releases) |
| Weather &amp; air quality | [Open-Meteo](https://open-meteo.com) |
| GitHub activity | Your public contributions page |
| Calendar feeds | `.ics` URLs you add |
| Lyrics | [LRCLIB](https://lrclib.net) (track title &amp; artist) |
| AI limits | Optional `https://` URLs you add; Claude Code / Codex CLIs only if allowed |

**Local hooks &amp; data:**
- **Keyboard hook** ([`crates/platform/src/keys.rs`](crates/platform/src/keys.rs)) intercepts configured shortcuts only (disabled if you hand those keys back to Windows).
- **Audio metering** measures speaker output solely to animate the 5-bar music wave; never records mic or camera.
- **Screen capture** only samples live backgrounds (for Liquid Glass) and the single pixel under the pointer (color picker).
- **Local files read** include Windows notifications, recent files, active downloads (if enabled), Steam manifests, Wallpaper Engine projects (if enabled), and AI tool usage files. Only Claude Code's `statusLine` (with backup) and removed recent shortcuts are modified.

</details>

<details>
<summary><strong>AI limits: multiple Claude Code accounts &amp; custom JSON sources</strong></summary>

<br>

### Multiple Claude Code accounts
Separate accounts with `CLAUDE_CONFIG_DIR` (e.g. `.claude-work` shows up as *Claude work*). Copy the `statusLine` block from your primary `settings.json` into secondary config directories. In WSL, prepend `WSLENV=CLAUDE_CONFIG_DIR`.

### Custom JSON or HTTPS endpoint
*Settings → AI limits → Something else* accepts a local JSON file path or an `https://` URL:

```json
{
  "name": "Budget",
  "windows": [{ "label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200 }]
}
```

For pay-as-you-go balances or multiple accounts:

```json
[
  { "name": "API", "balance": 12.40, "currency": "USD" },
  { "name": "Work", "maker": "Claude", "windows": [{ "label": "Spending", "used": 250, "of": 1000, "currency": "USD" }] }
]
```

[DeepSeek](https://api-docs.deepseek.com/api/get-user-balance/), [OpenRouter](https://openrouter.ai/docs/api/api-reference/credits/get-remaining-credits), and `agy usage --json` (Antigravity CLI) responses are parsed directly. Local files reload on change; URLs poll every 5 minutes.

</details>

<details>
<summary><strong>Known limits &amp; repository architecture</strong></summary>

<br>

### Known limits
- Virtual desktops and `Win+Tab` rely on Windows shortcuts, which do not fire while an elevated window has focus.
- Night light uses undocumented Windows state (falls back to opening Windows Settings if unavailable). Cast always opens Windows' Cast menu.
- While an elevated app or certain games are in the foreground, Windows blocks normal-integrity keyboard hooks, so Windows Start / Alt+Tab may briefly appear.
- Battery, laptop brightness, and Wi-Fi join flows have fewer hardware combinations tested; exclusive fullscreen games and some IMEs remain lightly tested.

### Code layout
| Crate | Responsibility |
|---|---|
| [`crates/motion`](crates/motion) | Interruptible spring physics |
| [`crates/shapes`](crates/shapes) | Colors, wallpaper palettes, geometry |
| [`crates/compose`](crates/compose) | Compositor glass, D3D11 Liquid Glass shader (`liquid_gpu.rs`), shadows, text |
| [`crates/core`](crates/core) | Pure logic &amp; unit tests (config, sky phases, batteries, Steam, Wallpaper Engine, i18n, updater) |
| [`crates/platform`](crates/platform) | Win32 interop: windows, audio, media, downloads, peripherals, Wallpaper Engine, notifications, taskbar |
| [`crates/shell`](crates/shell) | Application state, layout, views, rendering, and preview generator (`--render`) |

See [docs/DESIGN.md](docs/DESIGN.md) for architecture notes, [CONTRIBUTING.md](CONTRIBUTING.md) to contribute, and [`film`](film) for the banner loop source.

</details>

---

## License & Credits

Free software under the [GNU GPL v3](LICENSE). `crates/motion`, `crates/shapes`, and `crates/compose` are dual-licensed under MIT or Apache 2.0.

- Core project: [`fursonek/smooth`](https://github.com/fursonek/smooth)
- Clean memory logic adapted from [`sarasen33pl-bit/MemoryOptimizer`](https://github.com/sarasen33pl-bit/MemoryOptimizer) (MIT)
- Weather data by [Open-Meteo](https://open-meteo.com) (CC BY 4.0)

Smooth is an independent project, not affiliated with or endorsed by Microsoft. Windows is a trademark of Microsoft.
