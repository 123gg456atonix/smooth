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

## Appearance, Liquid Glass & Wallpaper Engine

This fork adds several visual and desktop-integration features under **Settings → Appearance** and the **Wallpaper** island:

- **Appearance modes (`Blur` vs `Glass`)**
  - **Blur (default):** classic lightweight frosted blur rendered via WARP software Direct2D. The **Blur** slider (`0–24`) works live in both `Live` and `Wallpaper` modes; `0` turns blur off completely.
  - **Glass (Liquid Glass):** hardware-accelerated **Direct3D 11 HLSL** shader pipeline (`vs_5_0` / `ps_5_0`, compiled via `d3dcompiler_47.dll`, lazily created only when enabled) with a GPU/resource warning popup before switching on. Options sit in a collapsible **Liquid Glass options** menu:
    - **Refraction** (`0–100`): Snell's-law meniscus edge refraction with smooth corner-wrapping normals (no seam even when depth exceeds corner radius).
    - **Depth** (`4–60`): thickness of the curved glass bevel.
    - **Dispersion** (`0–100`): neutral-balanced triangular chromatic aberration (`R=1, G=1, B=1`, adapted from `SaMaili/liquid-glass-renderer`'s `background-all.frag`).
    - **Frost** (`0–24`): pure normalized 4-pass separable 13-tap Gaussian blur (`0` = crystal clear, zero tint or darkening added).
    - **Light angle** (`-180°–180°`) & **Light intensity** (`0–100`): directional specular highlight and opposite caustic bounce.
    - **Splay** (`0–100`): spread of the inner bevel sheen.
    - **Border** (`0–100`, default `0`): opacity of the subtle rim outline.
    - In **Live** mode, Smooth captures the real screen behind it via `BitBlt` (~61 FPS at 1080p, including open apps, videos, and Wallpaper Engine) and enables `WDA_EXCLUDEFROMCAPTURE` automatically while `Glass + Live` is active so it never captures itself *(trade-off: Smooth is omitted from screenshots like `Win+Shift+S` while `Glass + Live` is active)*. Switching to **Wallpaper** uses `PrintWindow(Progman)` (desktop + Wallpaper Engine only, visible in screenshots).
    - All 7+1 Liquid Glass sliders update through a zero-rebuild fast path without repainting UI content or resetting scroll position.
- **Shadow controls:** toggle backdrop shadow on/off, adjust **Shadow radius** and **Shadow opacity**.
- **App press animations:** choose **Bubbly**, **macOS**, or **Windows** under *Settings → Appearance → Motion*.
- **Custom Smooth logo:** replace the built-in 4-drop mark with your own image under *Settings → Appearance → Logo* (updates the Start button on the bar, Settings, Update, Welcome, and pill notifications; click **Original logo** to reset).
- **Windows default accent:** Automatic accent reads Windows' DWM accent color directly (`HKCU\Software\Microsoft\Windows\DWM`).
- **Wallpaper Engine integration:** when Wallpaper Engine is running, the wallpaper picker switches to a Wallpaper Engine–only menu, reads active and recent items from Wallpaper Engine's `config.json` (filtering out Workshop assets), sorts active → recent → rest with badges, switches wallpapers via `-control openWallpaper -file "<project.json>"`, and provides Pause/Play + Open Wallpaper Engine buttons. *(Note: if Wallpaper Engine runs elevated via its high-priority service while Smooth runs non-elevated, Windows UIPI blocks IPC messages and Smooth notifies you.)*
- **Improved previews:** Alt+Tab and taskbar hover previews show cached DWM thumbnails for minimized windows too (e.g. after `Win+D`), taskbar previews include the app icon in the top-left corner, fallback icons only appear when DWM provides no thumbnail, and Alt+Tab removes the `1..9` header badges.
- **Automatic cleanup:** unused large preview bitmaps, Direct2D/DXGI caches, and working-set memory are trimmed 5 seconds after closing a panel or opening Settings, and every 30 seconds while idle.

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
| **This fork — Blur mode** (WARP, CPU Direct2D) | **23.2 MB** | 70.0 MB | 38 | 3.86 MB (`4,044,288` B) |
| **This fork — Liquid Glass mode** (D3D11 hardware GPU + live `BitBlt` capture) | **126.1 MB** | 144.0 MB | 84 | 3.86 MB (`4,044,288` B) |
| **Guard process** | ~2 MB | ~2 MB | — | — |

The extra ~103 MB and 46 threads in **Liquid Glass** mode come almost entirely from the hardware `D3D_DRIVER_TYPE_HARDWARE` driver and per-island DXGI swap chains; **Blur** mode never initializes them and matches the original build's ~23 MB footprint.

- Startup to seeing the bar: ~120–150 ms.
- Processor at rest (Blur mode): ~0.4–0.9% of one core (with memory, processor, and disk islands on).
- Processor in Liquid Glass (`Glass + Live`): higher due to continuous `BitBlt` screen capture paced up to the monitor's refresh rate (min 60 FPS); pauses automatically when hidden or in fullscreen games.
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
- While a program that runs as administrator is in front, Windows keeps its keys from normal programs, so the Windows key and
  Alt+Tab behave as usual there.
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

## Licence

The program is free software under the [GNU GPL, version 3](LICENSE). `motion`, `shapes` and `compose` can be used in anything, under
MIT or Apache 2.0. Weather data by [Open-Meteo](https://open-meteo.com), CC BY 4.0.

Smooth is an independent project, not affiliated with or endorsed by Microsoft. Windows is a trademark of Microsoft.
