<p align="center"><img src="docs/images/banner.webp" width="100%" alt="The bar over three wallpapers: its glass takes their colours while the pill shows music, a message and the volume"></p>
<h1 align="center">Smooth</h1>
<p align="center">A shell for Windows 11: a floating bar of glass islands, and one pill that grows into whatever you need.</p>

![Dark theme: quick settings, home panel and Start above the bar](docs/images/dark.jpg)

Smooth takes the place of the taskbar, the Start menu, Alt+Tab and the quick settings. It is one native program
written in Rust, drawn by the compositor that Windows itself uses. No browser engine, no background service, no account.

> **State: 0.4, early.** It runs, and it is careful with your taskbar, but it has been used on very few computers so
> far. `smooth --try` starts it next to the normal taskbar and changes nothing.

## What it does

**The bar** has one island per thing: apps, date and weather, memory, processor, disks, network, AI plan limits, GitHub
activity, screen time, wallpaper, and custom JSON metric widgets. Drag islands and apps to reorder them. Icons grow under the pointer, windows show live
previews that can be dragged to where the window should go, a program that wants you turns amber. It appears on every
screen, at the bottom or at the top, and always in the middle, whatever is on it. It can hide by itself, always or only
while a window reaches it: touch the edge of the screen and it comes out from under the pointer, spreading to both
sides.

**It answers to the touch.** Icons give way when pressed and hop when they open something, until its window is there. Buttons
light up from the point of the click, islands rise to meet the pointer. There is a calm style without the bounces, and
three speeds.

**The pill** in the middle shows what matters now: the music with a live sound wave, a running timer, the next event, a
notification, a volume change, a microphone or camera in use, a login code to copy, a Bluetooth device and its battery when it connects. Click it and it becomes the home panel:

- player with seeking, timer and focus mode;
- stash: the last things you copied, and files you dropped on the pill, ready to be dragged out again into any program;
- to-do list, notifications, calendar. “Dentist at 3 pm tomorrow” is enough to add an event.

**What you copied** opens with <kbd>Win</kbd>+<kbd>V</kbd>: texts, links, colours, files, and pictures you can actually see.
Type to search, arrows to choose, and <kbd>Enter</kbd> puts it right where you were typing. What you use often can be kept for good.

**A screenshot** flies into the pill and waits there for a few seconds. Drag it straight into a chat or a folder, or point at it for a
closer look and draw on it. If you do nothing, it goes away by itself, and is in the list if you need it later.

![The clipboard list and a screenshot in the pill](docs/images/clipboard.jpg)

**Start and search** open with the Windows key: apps, Steam games, settings, files, sums, a few words with a meaning
of their own (`timer 10`, `focus 25`, `10 km to miles`, `yt lo-fi`, `gh rust`), and the web. A right click on an app pins it, runs it as administrator, shows where
its file is, or uninstalls it.

**Alt+Tab** shows live windows. Type to filter, press a number to jump, Delete to close.

**AI plan limits** of all your accounts are one small mark on the bar, a ring for each that empties as the plan is used,
quiet until little is left. A click shows how much of every limit is left, when it starts over, and whether it will last at
this pace. The numbers come from what other programs keep on your computer: [T3 Code](https://github.com/pingdotgg/t3code)
(every account you use in it), Claude Code, Codex, or [any file or address of your own](#limits-from-anywhere).

**Agents.** If you let several of them work in T3 Code, the pill can tell you when one is done, has a question or needs your
permission, and a click opens that thread. Off until you switch it on under *Notifications*.

**Lyrics** are optional and off by default. Switch them on under *Settings → Home* and the pill and player show the synced line
from [LRCLIB](https://lrclib.net) for the song that is playing. Only the title, artist and duration are sent, once per song.

**Custom widgets** cover the long tail of account widgets without storing anyone's API keys in the shell. Add up to twelve
entries to `config.toml`; each names a JSON file or HTTPS address and a dotted path into it. They are read only while the
custom island is on the bar or its panel is open, at most every five minutes, and each answer is capped at a megabyte.

```toml
[[widgets]]
name = "Sales today"
source = "C:\\Users\\you\\sales.json" # or an https:// address
path = "sales.today"
unit = "USD"
link = "https://example.com/dashboard"
refresh_minutes = 15
```

**Quick settings** hold Wi-Fi, Bluetooth, sound output, a volume for every app, brightness (external monitors too), power
mode, colour picker, night light, and the icons other programs keep in the notification area.

![Light theme: weather, home panel and Start](docs/images/light.jpg)

Colours follow the wallpaper. There is a dark and a light theme, English and Polish, keyboard control everywhere, names
and values for screen readers, and no movement when Windows is told to show no animations.

| Keys | |
|---|---|
| <kbd>Win</kbd> | Start and search |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | that app on the bar; with <kbd>Shift</kbd> a new window |
| <kbd>Win</kbd>+<kbd>A</kbd> | quick settings |
| <kbd>Win</kbd>+<kbd>B</kbd> | focus the first notification-area icon in quick settings. Use the arrows to choose one and <kbd>Shift</kbd>+<kbd>F10</kbd> or the Menu key to open its menu |
| <kbd>Win</kbd>+<kbd>V</kbd> | what you copied; <kbd>Ctrl</kbd>+<kbd>Enter</kbd> copies it without pasting, <kbd>Ctrl</kbd>+<kbd>P</kbd> keeps it, <kbd>Ctrl</kbd>+<kbd>Tab</kbd> shows only pictures, texts or files |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | windows |
| middle click on an app | new window |
| drag a window's preview | move the window there, also to another screen; <kbd>Esc</kbd> puts it back |
| right click | menu; <kbd>Shift</kbd>+right click on a notification-area icon ends its program |

Each of these can be handed back to Windows in the settings.

To show the bar on the main monitor alone, turn off *Settings → Bar → On every screen*.

## Your taskbar always comes back

Replacing a part of the system is only acceptable if it can never leave you without one.

- What the taskbar was like is written down **before** it is hidden.
- A second, tiny process waits for the first. When Smooth quits, crashes or is killed, even together with its process tree, that one
  puts the taskbar back. After a crash it also starts Smooth again, unless it had been running for less than a minute.
- No system file is touched, nothing is injected into other programs, no administrator rights are needed.
- If all else fails: `smooth --restore`.

## Appearance, Liquid Glass & New Features

<p align="center"><img src="docs/images/liquid-glass-demo.webp" width="100%" alt="Spring-accurate Liquid Glass showcase: center Pill morphing into Home as bar islands part aside, followed by Appearance settings popping in and out over a static violet wallpaper"></p>

<p align="center"><img src="docs/images/liquid-glass-clear.jpg" width="100%" alt="Live crystal-clear Liquid Glass Settings window with real Snell refraction and corner dispersion"></p>

<p align="center"><img src="docs/images/liquid-glass-bar.jpg" width="100%" alt="Floating Smooth bar showing custom Start logo, apps, live music pill, weather, AI ring, wallpaper thumbnail and memory island"></p>

| Liquid Glass Appearance Settings | Local Spotify Integration | Wallpaper Engine Panel |
|---|---|---|
| ![Settings Appearance with Liquid Glass options expanded](docs/images/liquid-glass-settings.jpg) | ![Home panel with Spotify playback, Shuffle and Repeat controls](docs/images/spotify-player.jpg) | ![Wallpaper Engine panel with Active and Recent badges and Pause, Next, Wallpaper Engine CLI buttons](docs/images/wallpaper-engine.jpg) |

This fork builds on upstream `fursonek/smooth` (`7815378`) and adds the following features:

### What was added from the original Smooth

| Area | Original Smooth (`7815378`) | This fork |
|---|---|---|
| **Appearance modes** | Classic WARP frosted blur | **Blur** (live `0–24` blur slider, `0` turns blur off) + hardware-accelerated **D3D11 HLSL Liquid Glass** (`vs_5_0`/`ps_5_0`, lazily created, GPU warning popup, collapsible options) |
| **Liquid Glass optics** | — | Snell's-law **Refraction**, **Depth**, neutral-balanced **Dispersion** (`R=G=B=1`, adapted from `SaMaili/liquid-glass-renderer`), pure zero-tint **Frost**, **Light angle/intensity**, **Splay**, **Border** (default `0`), zero-rebuild slider fast path |
| **Screenshots & capture** | — | `Glass + Live` uses the **Windows Magnification API** (`MW_FILTERMODE_EXCLUDE`) with zero-alloc `GLASS_POOL` buffer recycling — **visible in screenshots** (`Win+Shift+S`, PrintScreen, OBS, Discord); Snipping Tool overlays ignored by fullscreen hiding |
| **Shadow & branding** | Fixed shadow, built-in 4-drop mark | Toggle backdrop shadow, adjust **Shadow radius** and **Shadow opacity**; upload a **Custom Smooth logo** (Start button, Settings, Welcome, Update, notifications) |
| **App press animations** | Single default animation | Choose **Bubbly**, **macOS**, or **Windows** press animation style |
| **Local Spotify integration** | Generic SMTC play/pause/next/prev/seek | Zero-account Spotify detection: **Prefer Spotify** toggle when multiple players are open, Spotify green fallback accent, click cover to focus/launch Spotify, **Shuffle** & **Repeat** (`Off` / `All` / `One`) controls, synced LRCLIB lyrics |
| **Wallpaper Engine** | Windows wallpapers only | Wallpaper Engine–only menu when running, reads active/recent items from `config.json` (assets filtered out), CLI controls (**Pause/Play**, **Next** via `-control nextWallpaper`, `openWallpaper` with title-cased forward-slash path matching, **Open Wallpaper Engine**), UIPI elevation check |
| **Previews & Alt+Tab** | Static thumbnail swap, `1..9` badges, hidden after `Win+D` | Live-tracking animated taskbar preview switching with smooth fade, minimized-window DWM thumbnails after `Win+D`, top-left app icon on taskbar preview, fallback icon only on DWM failure, removed `1..9` Alt+Tab badges |
| **Win+D & fullscreen** | Bar could stay hidden after `Win+D` from fullscreen games; elevated apps blocked `Win`/`Win+S` | Detects foreground desktop (`Progman`/`WorkerW` + `SHELLDLL_DefView`) to restore and raise the bar after `Win+D`; UIPI message filters + `SPI_SETWORKAREA` fallback keep maximized windows off the bar when running as Administrator |
| **Elevated startup** | `HKCU\...\Run` only | Registers an elevated Windows Task Scheduler logon task (`\Smooth`, `HighestAvailable`, **no UAC prompt at login**) so `Win`/`Win+S` work over Task Manager & Admin Terminal (falls back to `HKCU\...\Run` if unprivileged) |
| **Memory & performance** | Basic idle footprint | Automatic `Tick::Trim` cleanup (5 s after opening Settings or closing a panel, 30 s idle), zero-alloc capture buffer pool, `opt-level = 3` + fat LTO release profile |

### Features merged from upstream PRs

- **[PR #11](https://github.com/fursonek/smooth/pull/11)** — Optional synced **lyrics** from LRCLIB, **Bluetooth battery pill** notifications, **custom JSON widgets** (`[[widgets]]` in `config.toml`), configurable **focus duration**, and **unit conversions** in search (e.g. `10 km to miles`).
- **[PR #52](https://github.com/fursonek/smooth/pull/52)** — Opens the per-app **volume mixer** directly beside the main volume slider.
- **[PR #75](https://github.com/fursonek/smooth/pull/75)** — Waits for actual **cursor movement** before changing selection inside the Alt+Tab switcher.
- **[PR #119](https://github.com/fursonek/smooth/pull/119)** — **AI plan limits** upgrades: provider logos, customizable dual-ring bar view, Claude 5-hour window fix, and **Antigravity** (`agy`) support.

## Getting it

Download `smooth.exe` from the [latest release](https://github.com/fursonek/smooth/releases/latest). It is one file:

```
smooth.exe --try        beside the Windows taskbar, no keys taken
smooth.exe              the real thing
smooth.exe --install    copies it to your programs, with a shortcut
```

The file is not signed, so Windows may warn about it the first time. To build it yourself, get [Rust](https://rustup.rs) and the
Visual Studio C++ build tools, and run `cargo build --release`; the program is then in `target\release`.

`--quit` ends it, and `--uninstall` (or *Installed apps* in Windows) removes it. Settings, to-dos and the rest live in
`%LOCALAPPDATA%\Smooth`; `config.toml` can be edited by hand.

Needs Windows 11 on x64. Tested on Windows 11 builds 26200 and 26300.

**Updates** are manual in this fork. Nothing is looked for in the background and there is no download or install button:
*Settings → About* only reports, when clicked, whether a newer version exists. A newer version is integrated by rebasing
this fork onto it, keeping the custom features.

## What it costs

Release build, Windows 11 x64 (build 26200, measured side by side with the same isolated `SMOOTH_HOME`, `--try`):

| Build / Mode | Private RAM | Working Set | Threads | Program file |
|---|---|---|---|---|
| **Original Smooth (`7815378`)** | **23.7 MB** | 72.0 MB | 36 | 3.32 MB (`3,478,528` B) |
| **This fork — Blur mode** (WARP, CPU Direct2D) | **23.2 MB** | 70.0 MB | 38 | 5.06 MB (`5,309,952` B, `opt-level = 3`) |
| **This fork — Liquid Glass mode** (D3D11 hardware GPU + Magnification API capture) | **~126 MB** | ~144 MB | ~84 | 5.06 MB (`5,309,952` B, `opt-level = 3`) |
| **Guard process** | ~2 MB | ~2 MB | — | — |

The extra ~103 MB and ~46 threads in **Liquid Glass** mode come almost entirely from the hardware `D3D_DRIVER_TYPE_HARDWARE` driver and per-island DXGI swap chains; **Blur** mode never initializes them and matches the original build's ~23 MB footprint.

- Startup to seeing the bar: ~120–150 ms.
- Processor at rest (Blur mode): ~0.4–0.9% of one core (with memory, processor, and disk islands on).
- Processor in Liquid Glass (`Glass + Live`): higher due to continuous Magnification API screen capture (`MW_FILTERMODE_EXCLUDE`, keeping Smooth visible in screenshots) with zero-alloc buffer recycling; pauses automatically when hidden or in fullscreen games.
- Feature-specific extras: Custom widgets (only while island is on bar/open, max every 5 min, 1 MB cap), Lyrics (1 request per song, off by default), Antigravity CLI (opt-in, 5 min cache), Wallpaper Engine watch (idle kernel handle, 0% CPU).

The interface sleeps between events in Blur mode, and the compositor moves things at the refresh rate of each screen without it.
Switching back from Liquid Glass to Blur immediately drops `raw_walls`, GPU screen/blur textures, swap chains, and trims unused RAM/VRAM.
Note: `3.1 MB` / `3.86 MB` is the `.exe` **file size**, not RAM usage.

## Privacy

There is no telemetry and no account. One thing is on from the start, and can be switched off under *Settings → About*: a few times a
day Smooth asks GitHub whether there is a new version. GitHub sees what it sees of every visitor, an address and the name of the program. Everything
else talks to the network only once you switch it on:

| | |
|---|---|
| New versions | nothing about you or your computer, to [GitHub](https://github.com/fursonek/smooth/releases) |
| Weather | what you type to find your town, then its coordinates, to [Open-Meteo](https://open-meteo.com) |
| GitHub activity | your public contributions page, once you enter a user name |
| Calendars | the `.ics` addresses you add |
| AI plan limits | the `https://` addresses you add, and `agy usage --json` if you switch Antigravity on |
| Lyrics | song title, artist and duration, to LRCLIB, only if switched on |
| Custom widgets | the JSON files or `https://` addresses you add, if any |

Login codes are found by looking at notifications on your computer, and stay there. The clipboard list, pictures included, is
a folder on your computer and nothing else. It can be switched off, and leaves out what password managers mark as private. AI plan limits come from files T3 Code and Codex keep on your computer, from the
status line of Claude Code, and from the Antigravity CLI (`agy`) if you switch it on in the settings; Smooth never signs in anywhere for them. The pictures of
people in notifications come from the list of notifications Windows keeps.

## Limits from anywhere

*Settings → AI limits → Something else* takes the path of a JSON file or an `https://` address. Whatever can write this
can put a limit on the bar:

```json
{
  "name": "Budget",
  "windows": [{ "label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200 }]
}
```

`used` is a percentage unless there is an `of`. `resets_at` is a date or Unix seconds, `minutes` is how long the limit runs; both
may be left out. For several accounts, give a list of these, or `{"accounts": [...]}`. The file is read again every few minutes.

## Known limits

- Virtual desktops and Win+Tab stay with Windows.
- Night light and casting have no public interface, so those tiles open the page Windows has for them.
- While a program that runs as administrator is in front (such as Task Manager or elevated Terminal), Windows UIPI blocks keyboard hooks from non-elevated processes. Enabling *Start with Windows* from an elevated Smooth creates a Task Scheduler logon task (`\Smooth`, `HighestAvailable`) so Smooth starts elevated with no UAC prompt and shortcuts work everywhere.
- Some parts have only been tested with made-up data, because the computer they were written on does not have the hardware:
  battery, laptop brightness, joining a Wi-Fi network.
- Not tried at all: touch screens, input method editors, games in exclusive full screen, ARM64.

## The code

| | |
|---|---|
| [`crates/motion`](crates/motion) | springs that can be interrupted at any moment |
| [`crates/shapes`](crates/shapes) | colours, palettes from a wallpaper, rectangles |
| [`crates/compose`](crates/compose) | glass, shadows, text and springs on the Windows compositor |
| [`crates/core`](crates/core) | everything decided without asking Windows; fully unit-tested |
| [`crates/platform`](crates/platform) | windows, sound, media, notifications, network, taskbar |
| [`crates/shell`](crates/shell) | the program |

[docs/DESIGN.md](docs/DESIGN.md) explains how it works and why. [CONTRIBUTING.md](CONTRIBUTING.md) says how to change it.
The film and the banner above are code too: see [`film`](film).

## Credits & Licence

**Smooth** was originally created by **[fursonek](https://github.com/fursonek/smooth)** and Smooth contributors. This modified fork builds on upstream commit `7815378` and incorporates the additions and pull requests documented above in accordance with the GNU General Public License v3.0.

- The application is free software under the [GNU GPL, version 3](LICENSE).
- The `motion`, `shapes` and `compose` crates may be used under **MIT** or **Apache 2.0**.
- Liquid Glass refraction and dispersion shader model adapted from **[SaMaili/liquid-glass-renderer](https://github.com/SaMaili/liquid-glass-renderer)**.
- Weather data by [Open-Meteo](https://open-meteo.com) (CC BY 4.0). Synced lyrics (when enabled) by [LRCLIB](https://lrclib.net).

Smooth is an independent project, not affiliated with or endorsed by Microsoft. Windows is a trademark of Microsoft.
