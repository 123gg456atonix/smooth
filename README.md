<p align="center"><img src="docs/images/banner.webp" width="100%" alt="Smooth floating Liquid Glass bar over violet, coral, and mint silk wallpapers cycling greeting, music, a Discord notification, and volume"></p>
<h1 align="center">Smooth <small>(123gg456atonix fork · v0.7.1.4)</small></h1>
<p align="center">A fast, native Windows 11 shell written in Rust: a floating bar of glass islands, one expanding pill, and real-time D3D11 Liquid Glass.</p>
<p align="center">
  <a href="https://github.com/123gg456atonix/smooth/releases/latest"><strong>Download Latest</strong></a> ·
  <a href="#features"><strong>Features</strong></a> ·
  <a href="CHANGELOG.md"><strong>Changelog</strong></a> ·
  <a href="https://github.com/fursonek/smooth">Upstream (fursonek/smooth)</a> ·
  <a href="https://discord.gg/ypYdthMUR6">Discord</a>
</p>

![Dark theme: Quick Settings, Home panel, Start menu, and floating Liquid Glass bar](docs/images/dark.jpg)

Smooth replaces the Windows 11 taskbar, Start menu, Alt+Tab switcher, and Quick Settings with a single native Rust executable drawn directly by the Windows compositor. No browser engine, no background service, no account.

> **Try it safely first:** `smooth.exe --try` runs Smooth beside your normal Windows taskbar without hiding it or taking global keys. Full release notes live in **[CHANGELOG.md](CHANGELOG.md)**.

---

## Live Liquid Glass Preview

<p align="center"><img src="docs/images/liquid-glass-preview.webp" width="92%" alt="Animated Liquid Glass preview cycling greeting, music, Discord notification, design review, Home, Start, and Quick Settings over a silk wallpaper"></p>

---

## Features

### 1. Hardware D3D11 Liquid Glass

Real-time **Liquid Glass** with bevel refraction, chromatic dispersion, directional lighting, optional frost diffusion, and classic frosted blur fallback.

<p align="center"><img src="docs/images/features/liquid-glass-settings.jpg" width="88%" alt="Settings Appearance showing Liquid Glass options: Refraction, Depth, Dispersion, Frost, Light angle, Light intensity, Splay, and Glass border"></p>

- Choose **Blur** or **Glass** in *Settings → Appearance*.
- Tune **Refraction**, **Depth**, **Dispersion**, **Frost**, **Light angle**, **Light intensity**, **Splay**, and **Glass border**.
- Supports **Live**, **Wallpaper**, and **Solid** backgrounds.

### 2. Appearance, Shadows, Accent Wheel & Press Styles

<table>
  <tr>
    <td width="50%"><img src="docs/images/features/appearance-controls.jpg" alt="Shadows, Shadow radius, Shadow opacity, Darken when maximized, and Round corners controls"></td>
    <td width="50%"><img src="docs/images/features/accent-wheel.jpg" alt="Accent colour wheel with Automatic, Windows, and hex input"></td>
  </tr>
  <tr>
    <td><strong>Shadows &amp; Maximized Backdrop:</strong> Toggle drop shadows, tune radius (<code>0–64 px</code>) and opacity (<code>0–100%</code>), darken the bar behind maximized windows, and adjust corner rounding.</td>
    <td><strong>Accent Wheel &amp; Motion:</strong> Pick <strong>Automatic</strong> (from wallpaper), <strong>As in Windows</strong>, or a custom HSV colour wheel with <code>#hex</code> entry. Choose <strong>Bubbly</strong>, <strong>macOS</strong>, or <strong>Windows</strong> press animations and opt-in rolling digits.</td>
  </tr>
</table>

### 3. Visual Bar Layout Picker & Organized Settings

Interactive preview cards in *Settings → Bar* switch between **Middle** and **As in Windows** layouts (mirroring horizontal or upright edges), paired with a grouped 4-section Settings sidebar and instant search.

<p align="center"><img src="docs/images/features/bar-layout.jpg" width="88%" alt="Settings Bar page showing visual Middle and As in Windows layout cards"></p>

### 4. Clean Memory & Network Apps

<table>
  <tr>
    <td width="34%" align="center"><img src="docs/images/features/clean-memory.jpg" alt="Memory panel with Clean memory button"></td>
    <td width="33%" align="center"><img src="docs/images/features/pill-menu-clean-mem.jpg" alt="Bar right-click menu showing Clean memory"></td>
    <td width="33%" align="center"><img src="docs/images/features/network-apps.jpg" alt="Network panel with Download and Upload arrow icons and active apps"></td>
  </tr>
  <tr>
    <td><strong>Clean memory:</strong> One-click button in the Memory panel (<em>Free up RAM</em> + <em>Clear Standby RAM</em>) with a summary notification. Adapted from <a href="https://github.com/sarasen33pl-bit/MemoryOptimizer">MemoryOptimizer</a> (MIT).</td>
    <td><strong>Right-click menu shortcut:</strong> Optional <em>Clean memory</em> entry right inside the pill and bar context menu.</td>
    <td><strong>Network apps:</strong> Live list of active network applications with clean up/down arrow indicators.</td>
  </tr>
</table>

### 5. Wallpaper Engine & Wireless Device Batteries

<table>
  <tr>
    <td width="50%" align="center"><img src="docs/images/features/islands-extras.jpg" alt="Settings Islands showing Wallpaper Engine and island controls"></td>
    <td width="50%" align="center"><img src="docs/images/features/wallpaper-engine.jpg" alt="Wallpaper panel with Wallpaper Engine projects and controls"></td>
  </tr>
  <tr>
    <td><strong>Islands &amp; direct links:</strong> Place islands on the left, middle, or right, toggle Wallpaper Engine support, and jump straight to each island's settings.</td>
    <td><strong>Wallpaper Engine:</strong> Browse Workshop projects alongside Windows wallpapers with Play/Pause and Open controls.</td>
  </tr>
</table>

<p align="center"><img src="docs/images/features/device-batteries.jpg" width="46%" alt="Device batteries panel showing wireless peripheral charge levels"></p>

Monitor Bluetooth and supported 2.4 GHz USB receiver batteries (Logitech HID++, Razer, Kysona/ATK/VXE, and 8BitDo Ultimate 2) with optional low-battery warnings under *Settings → Devices*.

### 6. Unified Downloads & Notification Sound

<table>
  <tr>
    <td width="50%" align="center"><img src="docs/images/features/downloads-settings.jpg" alt="Settings Downloads and network showing Steam, Chromium, and Firefox toggles"></td>
    <td width="50%" align="center"><img src="docs/images/features/notification-sound.jpg" alt="Settings Notifications showing Notification sound toggle and Windows Sound link"></td>
  </tr>
  <tr>
    <td><strong>Unified Downloads:</strong> Track <strong>Steam</strong>, <strong>Chrome / Edge / Brave</strong>, and <strong>Firefox</strong> downloads without browser extensions.</td>
    <td><strong>Notification sound:</strong> Play your Windows default notification sound on incoming alerts, with a quick shortcut to Windows Sound settings.</td>
  </tr>
</table>

<table>
  <tr>
    <td width="54%" align="center"><img src="docs/images/features/home-download.jpg" alt="Home panel Downloads tab with dual speed and disk graph"></td>
    <td width="46%" align="center"><img src="docs/images/features/pill-download.jpg" alt="Center pill showing live download progress"></td>
  </tr>
</table>

### 7. AI Limits & Antigravity CLI

<table>
  <tr>
    <td width="58%"><img src="docs/images/features/ai-limits-settings.jpg" alt="Settings AI limits showing T3 Code, Claude, Codex, and Antigravity toggles"></td>
    <td width="42%" align="center"><img src="docs/images/features/ai-limits.jpg" alt="AI limits panel with brand marks and pace projections"></td>
  </tr>
</table>

Track remaining usage and pace projections across **T3 Code**, **Claude**, **Codex**, **Orca**, **Antigravity CLI** (`agy usage --json`), and custom JSON / `https://` endpoints with official brand marks.

### 8. Music Pill Controls, Sky Greeting & First-Time Setup

<table>
  <tr>
    <td width="34%" align="center"><img src="docs/images/features/music-controls.jpg" alt="Music pill hover controls with Shuffle, Previous, Play/Pause, Next, and Repeat"></td>
    <td width="33%" align="center"><img src="docs/images/features/home-sky.jpg" alt="Home panel showing rayed sun greeting icon"></td>
    <td width="33%" align="center"><img src="docs/images/features/welcome-material.jpg" alt="Welcome Material step offering Blur and Liquid Glass"></td>
  </tr>
  <tr>
    <td><strong>Music hover controls:</strong> Shuffle, Previous, Play/Pause, Next, and Repeat right on the music pill.</td>
    <td><strong>Live sky icon:</strong> Solar phases and 8 synodic moon phases shown beside the greeting in both the Home panel and the bar pill.</td>
    <td><strong>First-time setup:</strong> Guided 4-step wizard including <strong>Blur</strong> vs <strong>Liquid Glass</strong> material choice.</td>
  </tr>
</table>

---

## Light Theme & Clipboard History

![Light theme: Weather, Home panel, Start menu, and floating bar](docs/images/light.jpg)

![Clipboard history panel with search, pins, OCR, and QR codes](docs/images/clipboard.jpg)

<p align="center"><a href="https://discord.gg/ypYdthMUR6"><img src="docs/images/discord.webp" width="100%" alt="Join us on Discord"></a></p>

---

## Detailed Guide & Reference

<details>
<summary><strong>Full feature overview (bar, pill, Start, clipboard, Quick Settings, languages)</strong></summary>

<br>

- **The bar:** Modular islands for apps, date and weather, memory, processor, graphics card, disks, network, device batteries, AI limits, GitHub activity, screen time (today or since signing in), and wallpaper. Drag to reorder on any edge (bottom, top, left, right) and any monitor.
- **Tactile motion:** Interruptible spring physics with **Springy** and **Calm** styles, three speeds, selectable press styles (**Bubbly**, **macOS**, **Windows**), and opt-in **rolling changing digits**. Respects reduced-motion, power-saving, and high-contrast settings.
- **Center pill & Home panel:** Live music with sound wave, hover controls, seeking, and optional synced lyrics; timers, stopwatch, and focus mode; stash for recent copies and dropped files; to-dos, notifications, active downloads, calendar (with optional second calendar), and opt-in top-of-screen volume indicator.
- **Start & Search (<kbd>Win</kbd>):** Apps, folders, resizable app icons, Steam games, Windows tools, indexed files (with optional Everything integration), math, quick commands, optional web search toggle & custom search URL, and icon disk caching.
- **Clipboard (<kbd>Win</kbd>+<kbd>V</kbd>):** Encrypted local history of text, links, colors, files, and images with OCR copy and QR codes.
- **Alt+Tab:** Live window switcher with type-to-filter, number keys, and quick close button.
- **Quick Settings (<kbd>Win</kbd>+<kbd>A</kbd>):** Wi-Fi, Bluetooth, sound output, per-app volume mixer, brightness, power mode, color picker, night light, customizable tiles, USB eject, tray icons, and opt-in floating mode (keeps Weather and clock visible).
- **40 languages** with RTL layout support for Arabic and Persian. Contributions welcome — see [CONTRIBUTING.md](CONTRIBUTING.md#languages).

</details>

<details>
<summary><strong>Keyboard &amp; mouse shortcuts</strong></summary>

<br>

| Keys / Action | Behavior |
|---|---|
| <kbd>Win</kbd> or <kbd>Ctrl</kbd>+<kbd>Esc</kbd> | Open Start &amp; search (<kbd>→</kbd> reaches result actions) |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | Focus that app on the bar (+<kbd>Shift</kbd> for a new window) |
| <kbd>Win</kbd>+<kbd>A</kbd> | Open Quick Settings |
| <kbd>Win</kbd>+<kbd>X</kbd> or right-click Start | Windows tools menu with letter shortcuts |
| <kbd>Win</kbd>+<kbd>N</kbd> | Notifications in the Home panel |
| <kbd>Win</kbd>+<kbd>Ctrl</kbd>+<kbd>V</kbd> | Per-app volume mixer &amp; output selector |
| <kbd>Win</kbd>+<kbd>B</kbd> | Focus notification-area tray icons |
| <kbd>Win</kbd>+<kbd>V</kbd> | Clipboard history |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | Live window switcher |
| Wheel over pill / status | Volume (or virtual desktops) |
| Middle-click on an app | New window (or close all windows) |
| Drag a pinned app in Start | Reorder or drop onto another to create a folder |
| Drag a window preview | Move window across monitors |
| Drop a shortcut / `.exe` on the bar | Pin it there |
| <kbd>Shift</kbd>+*Restart* | Reboot into Windows recovery options |

</details>

<details>
<summary><strong>Taskbar safety, installation, building &amp; updates</strong></summary>

<br>

### Your taskbar always comes back
- Explorer's taskbar state is recorded before hiding it.
- A tiny watchdog process (< 1 MB) restores the taskbar automatically if Smooth exits or crashes.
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

Verify downloads against `SHA256SUMS.txt`:

```powershell
(Get-FileHash .\smooth.exe -Algorithm SHA256).Hash
```

Config and local data live in `%LOCALAPPDATA%\Smooth` (`config.toml` hot-reloads on save).

### Building from source
Requires Windows 11, [Rust](https://rustup.rs) (1.90+), and Visual Studio C++ Build Tools:

```powershell
cargo build --release --locked
# Output: target\release\smooth.exe
```

### Updates
In-app updates check [`123gg456atonix/smooth`](https://github.com/123gg456atonix/smooth/releases) using 4-part fork versions (`0.7.1.x`). Disable checks anytime under *Settings → About*. See **[CHANGELOG.md](CHANGELOG.md)** for full version history.

</details>

<details>
<summary><strong>Performance &amp; privacy</strong></summary>

<br>

See **[Performance.md](Performance.md)** for detailed measurements and comparisons.

- **Zero telemetry, zero accounts.** Network access only occurs for features you enable (update checks, Open-Meteo weather, public GitHub contributions, `.ics` calendars, LRCLIB lyrics, and optional AI usage endpoints).
- **Local data only:** Notifications, recent files, active downloads (if enabled), Steam manifests, Wallpaper Engine projects (if enabled), and encrypted clipboard history remain on your computer.

</details>

<details>
<summary><strong>Repository architecture</strong></summary>

<br>

| Crate | Responsibility |
|---|---|
| [`crates/motion`](crates/motion) | Interruptible spring physics |
| [`crates/shapes`](crates/shapes) | Colors, wallpaper palettes, geometry |
| [`crates/compose`](crates/compose) | Compositor glass, D3D11 Liquid Glass shader (`liquid_gpu.rs`), shadows, text |
| [`crates/core`](crates/core) | Pure logic &amp; unit tests (config, sky phases, batteries, Steam, Wallpaper Engine, i18n, updater) |
| [`crates/platform`](crates/platform) | Win32 interop, shared `WaitForMultipleObjects` handle hub (`watch.rs`), HID receivers, downloads, Wallpaper Engine |
| [`crates/shell`](crates/shell) | Application state, layout, views, rolling digits, rendering, preview generator (`--render`) |

See [docs/DESIGN.md](docs/DESIGN.md), [CHANGELOG.md](CHANGELOG.md), [Performance.md](Performance.md), [CONTRIBUTING.md](CONTRIBUTING.md), and [`film`](film).

</details>

---

## License & Credits

Free software under the [GNU GPL v3](LICENSE). `crates/motion`, `crates/shapes`, and `crates/compose` are dual-licensed under MIT or Apache 2.0.

- Core project: [`fursonek/smooth`](https://github.com/fursonek/smooth)
- Clean memory logic adapted from [`sarasen33pl-bit/MemoryOptimizer`](https://github.com/sarasen33pl-bit/MemoryOptimizer) (MIT)
- Weather data by [Open-Meteo](https://open-meteo.com) (CC BY 4.0)

Smooth is an independent project, not affiliated with or endorsed by Microsoft. Windows is a trademark of Microsoft.
