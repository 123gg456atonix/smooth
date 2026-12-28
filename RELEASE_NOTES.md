# Smooth Light 0.6.0-light.2 (beta)

An unofficial edition of [Smooth](https://github.com/fursonek/smooth), the taskbar and Start replacement for Windows 11. It is built on
[123gg456atonix's Liquid Glass fork](https://github.com/123gg456atonix/smooth/releases/tag/v0.6.0-fork.2) and keeps the glass live,
at much less cost.

**This is a beta, tested on one PC.** Problems with it belong here, not with the original projects.

## Fixed since 0.6.0-light.1

- With the bar set to always hide, the light at the edge of the screen flickered twice when you brought it back.

To update, quit Smooth, put the new `smooth.exe` in place of the old one and start it. Your settings stay.
If you used `--install`, run `smooth.exe --install` again with the new file.

![Steam downloads, notifications at the top, the player in quick settings and three kinds of music pill](docs/images/light-features.webp)

*Drawn by Smooth itself with sample content; the live glass looks different on a real desktop.*

## New in this edition

- **Live Liquid Glass that costs much less.** It only looks at what is behind the glass, slows down when nothing moves, and stops
  when a full-screen program hides the bar.
- **Steam downloads on the bar**, with the game's picture, a speed graph, pause and resume. A second click opens Steam.
- **Notifications at the top of the screen**, in glass, with a countdown ring and stacking. By ChamathSadaru.
- **Speeds in MB/s or Mbps**, for downloads and the network.
- **Choose what stands beside the song**: the sound wave, the buttons, or the buttons with a progress bar.
- **Drag the playback bar in the pill or in quick settings** to move through a song, or turn the mouse wheel on it for five seconds at a time.
- **A music player in quick settings** (Win+A), with a button to switch between players. Off at first: *Home panel* → *Player in
  quick settings*.
- **Lyrics keep the pill at one width**, which you can set.

## Fixed in this edition

- Notifications could make Windows write to the disk without end. Based on work by avram-florin.
- Window previews flickered, most of all while a video was playing.
- The colour picker flickered and could show the window underneath.
- Panels opened with a visible jump in quality, and pills jittered at the end of opening.
- A hidden bar came back with an old picture in its glass.
- The fog symbol in the weather was a white box.
- Memory kept growing while you used it.

## What it costs

Ryzen 5 7500F, Radeon RX 9060 XT, one 1080p screen at 144 Hz, live glass on, nothing being touched:

| | The fork (v0.6.0-fork.2) | Smooth Light |
|---|---|---|
| Graphics card | 11–14 % | 0.2–1.3 % |
| Processor, of one core | 36–44 % | 0–12 % |
| Memory | 208–254 MB | about 220–290 MB, nearly 400 MB for a while in heavy use |

These are short measurements on one PC, so yours will differ. With a window
moving fast behind the bar, Smooth Light took 3–4 % of the graphics card and 15–26 % of one core.

## Getting it

1. Quit any other Smooth first. This one takes its place and **shares its settings**, in `%LOCALAPPDATA%\Smooth`. Keep a copy of
   `config.toml` from there if you may go back.
2. Run `smooth.exe --try` to see it beside your normal taskbar, or `smooth.exe` for the real thing.
   `--quit` ends it, and `--restore` brings the Windows taskbar back.
3. Live glass, notifications at the top and Steam downloads are **off at first**. In the settings: *Appearance* → *Material*,
   *Notifications* → *Notification island*, and *Bar* → *Islands* → *Steam downloads*.

**Windows will probably warn you**, because the file is not signed. Compare it with `SHA256SUMS.txt`, or build it from the source.

## Good to know

- Needs Windows 11 on x64. Tried on build 26300 only, with one AMD graphics card and one screen.
- It does not update itself. The updater is off, because it would install the official Smooth over this one.
- Windows shows its own notification pop-ups too, until you turn on *Do not disturb* in Windows.
- Some of the new settings are in English only.

## Credits and licence

By [fursonek and the Smooth contributors](https://github.com/fursonek/smooth), [123gg456atonix](https://github.com/123gg456atonix),
[ChamathSadaru](https://github.com/ChamathSadaru), [avram-florin](https://github.com/avram-florin),
[Darkmuzishn0001](https://github.com/Darkmuzishn0001), adame, [Tanuj-Sood](https://github.com/Tanuj-Sood) and [SinghZoren](https://github.com/SinghZoren). `CREDITS.md` in the source says who did what.
The changes new in this edition were written with Claude, an AI model by Anthropic.

Free software under the GNU GPL, version 3. The full source is in the zip next to the program.
