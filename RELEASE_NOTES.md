# Smooth Light 0.6.0-light.4 (beta)

An unofficial edition of [Smooth](https://github.com/fursonek/smooth), the taskbar and Start replacement for Windows 11. It is built on
[123gg456atonix's Liquid Glass fork](https://github.com/123gg456atonix/smooth/releases/tag/v0.6.0-fork.2) and keeps the glass live,
at much less cost.

**Made by many people:**

- [fursonek and the Smooth contributors](https://github.com/fursonek/smooth): Smooth itself
- [123gg456atonix](https://github.com/123gg456atonix): the Liquid Glass fork this is built on
- [Darkmuzishn0001](https://github.com/Darkmuzishn0001): the new animations, the search at the bottom of Start, islands per screen
- adame: the T3 Code chat
- [ChamathSadaru](https://github.com/ChamathSadaru): notifications at the top of the screen
- [avram-florin](https://github.com/avram-florin): the fix for notifications writing to the disk without end
- [Tanuj-Sood](https://github.com/Tanuj-Sood): lyrics, mouse battery, custom widgets, unit conversion
- [SinghZoren](https://github.com/SinghZoren): logos and rings for the AI limits

**This is a beta, tested on one PC.** Problems with it belong here, not with the original projects.

## Fixed since 0.6.0-light.3

- A wireless mouse that answers late could, in rare cases, have brought Smooth down while it read the battery. This only concerns you
  if *Mouse battery* is on.

To update, quit Smooth, put the new `smooth.exe` in place of the old one and start it. Your settings stay.
If you used `--install`, run `smooth.exe --install` again with the new file.

![New in light.3: settings in groups, the graphics card on the bar and its panel, closing windows from Alt+Tab, the T3 Code chat](docs/images/light-3.webp)

*Drawn by Smooth itself with sample content; the live glass looks different on a real desktop.*

## New in 0.6.0-light.3

- **How busy the graphics card is**, on the bar and with the programs that use it most. Off at first: *Islands* → *GPU*.
- **Settings in four groups**, with pages of their own for music, Steam, devices and the AI.
- **New animations**, by Darkmuzishn0001.
- **Chat with T3 Code** in the panel of the AI limits, by adame.
- **A button to close a window** in Alt+Tab.
- **The search is at the bottom of Start.**
- Liquid Glass looks clearer when you switch it on for the first time. It is still off at first.
- Fixed: glass that moves keeps up with fast monitors; panels no longer hitch when springs are off; the lists of programs for memory and
  processor are there at once; Alt+Tab no longer begins with an old picture when the bar is hidden.

## Everything this edition adds to the fork

Compared with 123gg456atonix's v0.6.0-fork.2. New since 0.6.0-light.3: ★

**Glass and motion**
- Live Liquid Glass that costs much less. It only looks at what is behind the glass, slows down when nothing moves, and stops when a
  full-screen program hides the bar.
- ★ Glass that moves is drawn once for every frame of the monitor.
- ★ Islands open, close and switch along drawn curves, and content slides instead of fading. Springs can be switched off.
- ★ App icons grow together with their island, if you like, and windows minimise into their icon.

**The bar**
- Steam downloads, with the game's picture, a speed graph, pause and resume. A second click opens Steam.
- ★ The graphics card, with a graph and the programs that use it most.
- ★ With several screens, choose which islands the others show.
- Speeds in MB/s or Mbps, for downloads and the network.

**Music**
- Choose what stands beside the song: the sound wave, the buttons, or the buttons with a progress bar.
- Drag the playback bar in the pill or in quick settings, or turn the mouse wheel on it for five seconds at a time.
- A music player in quick settings (Win+A), with a button to switch between players. Off at first: *Music* → *Player in quick settings*.
- Lyrics keep the pill at one width, which you can set.

**Notifications, panels and settings**
- Notifications at the top of the screen, in glass, with a countdown ring and stacking. You choose their size, speed and screen.
  By ChamathSadaru.
- ★ Chat with T3 Code: your threads, new ones, dictation and pictures of the screen. It needs T3 Code on the same PC, and can be
  switched off under *AI and T3 Code*.
- ★ A button to close a window in Alt+Tab.
- ★ The search at the bottom of Start.
- ★ The daily brief opens from the date and time you click, and their buttons stay while a panel is open.
- ★ Settings in four groups: Look, Bar and panels, Apps and connections, System.

![Steam downloads, notifications at the top, the player in quick settings and three kinds of music pill](docs/images/light-features.webp)

**Fixed**
- Notifications could make Windows write to the disk without end. Based on work by avram-florin.
- Window previews flickered, most of all while a video was playing.
- The colour picker flickered and could show the window underneath.
- Panels opened with a visible jump in quality, and pills jittered at the end of opening.
- A hidden bar came back with an old picture in its glass, and the light at the edge flickered twice. ★ The same picture in Alt+Tab.
- ★ The lists of programs for memory and processor came a second late.
- The fog symbol in the weather was a white box.
- Several ways in which memory kept growing. One is still there, see *Good to know*.

## What the fork already added to Smooth

Compared with the official Smooth 0.6.0, you also get all of this. It came with 123gg456atonix's fork.

- The Liquid Glass material, with sliders for refraction, depth, dispersion, frost, light, splay and border. It can change to Blur in
  full-screen programs.
- Sliders for the blur, and for the size and strength of the shadow.
- Wallpaper Engine: choose, pause and resume its wallpapers from the bar.
- Shuffle and repeat for Spotify, and Spotify can go first when several players are open.
- Lyrics in time with the song, the battery of a wireless mouse, widgets of your own, and conversion of units in the search.
  By Tanuj-Sood.
- Logos and rings for the AI limits, and the limits of Antigravity. By SinghZoren.
- Three ways for icons to answer a press (Bubbly, macOS, Windows), and a logo of your own.
- Previews of minimised windows on the bar and in Alt+Tab.
- Starting with Windows as administrator, where that is allowed.

## What it costs

Ryzen 5 7500F, Radeon RX 9060 XT, one 1080p screen at 144 Hz, live glass on, nothing being touched:

| | The fork (v0.6.0-fork.2) | Smooth Light |
|---|---|---|
| Graphics card | 11–14 % | 0.2–1.3 % |
| Processor, of one core | 36–44 % | 0–12 % |
| Memory | 208–254 MB | about 220–290 MB, nearly 400 MB for a while in heavy use |

These are short measurements of the first version on one PC, so yours will differ. With a window
moving fast behind the bar, Smooth Light took 3–4 % of the graphics card and 15–26 % of one core.

## Getting it

1. Quit any other Smooth first. This one takes its place and **shares its settings**, in `%LOCALAPPDATA%\Smooth`. Keep a copy of
   `config.toml` from there if you may go back.
2. Run `smooth.exe --try` to see it beside your normal taskbar, or `smooth.exe` for the real thing.
   `--quit` ends it, and `--restore` brings the Windows taskbar back.
3. Live glass, notifications at the top, Steam downloads and the graphics card are **off at first**. In the settings: *Appearance* → *Material*,
   *Notifications* → *Notification island*, *Steam and network* → *Steam downloads*, and *Islands* → *GPU*.

**Windows will probably warn you**, because the file is not signed. Compare it with `SHA256SUMS.txt`, or build it from the source.

## Good to know

- Needs Windows 11 on x64. Tried on build 26300 only, with one AMD graphics card and one screen.
- Memory still grows over hours of use: 0.6.0-light.2 reached about 600 MB after three hours. Restarting Smooth brings it
  back down.
- The T3 Code chat was tried with sample data only, not with a real conversation.
- It does not update itself. The updater is off, because it would install the official Smooth over this one.
- Windows shows its own notification pop-ups too, until you turn on *Do not disturb* in Windows.
- Some of the new settings are in English only.

## Credits and licence

By [fursonek and the Smooth contributors](https://github.com/fursonek/smooth), [123gg456atonix](https://github.com/123gg456atonix),
[ChamathSadaru](https://github.com/ChamathSadaru), [avram-florin](https://github.com/avram-florin),
[Darkmuzishn0001](https://github.com/Darkmuzishn0001), adame, [Tanuj-Sood](https://github.com/Tanuj-Sood) and [SinghZoren](https://github.com/SinghZoren). `CREDITS.md` in the source says who did what.
The changes new in this edition were written with Claude, an AI model by Anthropic.

Free software under the GNU GPL, version 3. The full source is in the zip next to the program.
