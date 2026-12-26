//! Draws any view into a file, without touching the screen: `smooth --render home out.png`.
//! Used to look at the interface while working on it, and for the pictures in the docs.
use crate::state::*;
use crate::ui::*;
use crate::{layout, views};
use smooth_compose::{Bitmap, Gfx, Painter};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::config::{Agents, Config, Detail, Island, Ring};
use smooth_core::date::Date;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Sky, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::Event;
use smooth_core::release::{Note, Release, Version};
use smooth_core::removal::{Entry, Remove};
use smooth_core::stash::{Picture, Sort, StashKind};
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::{Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;

/// `what out.png [light] [pl] [scale=1.5] [wall=picture.jpg] [accent=#rrggbb]`; with an accent the
/// picture is used as it is, so that several views can be put back into one scene.
pub fn run(args: &[String]) -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let has = |f: &str| args.iter().any(|a| a == f);
        let val = |f: &str| args.iter().find_map(|a| a.strip_prefix(f)?.strip_prefix('='));
        smooth_core::i18n::set_polish(has("pl"));
        let gfx = Gfx::new()?;
        let scale: f32 = val("scale").and_then(|s| s.parse().ok()).unwrap_or(1.0);
        let mut st = demo(!has("light"), val("wall"), val("accent").and_then(Color::parse));
        let name = args.first().map_or("bar", |s| s.as_str());
        if name == "bar-liquid" {
            st.cfg.look.material = smooth_core::config::Material::Glass;
            st.cfg.look.glass = smooth_core::config::Glass::Wallpaper;
            st.cfg.look.glass_refraction = 62.0;
            st.cfg.look.glass_depth = 34.0;
            st.cfg.look.glass_dispersion = 32.0;
            st.cfg.look.glass_frost = 3.0;
            st.cfg.look.glass_light_angle = -45.0;
            st.cfg.look.glass_light_intensity = 42.0;
            st.cfg.look.glass_splay = 68.0;
            st.cfg.look.glass_border = 0.0;
            if let Some(f) = val("wall") {
                if let Ok(p) = os::image::load(f, 1920) {
                    st.wallpaper = Some(Bitmap::new(p.w, p.h, p.bgra));
                }
            }
        }
        if matches!(name, "settings-liquid" | "spotify") {
            if let Some(f) = val("wall") {
                if let Ok(p) = os::image::load(f, 1920) {
                    st.wallpaper = Some(Bitmap::new(p.w, p.h, p.bgra));
                }
            }
        }
        if name == "widget-wallpaper" && !st.wallpapers.is_empty() {
            st.wall_engine = true;
            st.wall_engine_running = true;
            st.wall_active = st.wallpapers.first().map(|x| vec![x.0.clone()]).unwrap_or_default();
        }
        if name == "liquid-clear" {
            let out = args.get(1).cloned().unwrap_or("liquid-clear.png".into());
            return liquid_showcase_seq(&gfx, &mut st, val("wall"), scale.max(1.0), Some(&out), None, 1);
        }
        if name == "liquid-frames" {
            let dir = std::path::PathBuf::from(args.get(1).map_or("liquid-frames", |s| s.as_str()));
            let count: usize = val("frames").and_then(|s| s.parse().ok()).unwrap_or(120).clamp(24, 180);
            let _ = std::fs::create_dir_all(&dir);
            return liquid_showcase_seq(&gfx, &mut st, val("wall"), scale.max(1.0), None, Some(&dir), count);
        }
        if name == "layers" {
            let dir = std::path::PathBuf::from(args.get(1).map_or(".", |s| s.as_str()));
            let names: Vec<_> = args[2.min(args.len())..].iter().filter(|a| *a != "light" && *a != "pl" && !a.contains('=')).collect();
            // Sharp enough to be seen from up close.
            crate::icons::SIZE.store(256, std::sync::atomic::Ordering::Relaxed);
            let picture = |f: &str| val(f).and_then(|p| os::image::load(p, 512).ok()).map(|p| Bitmap::new(p.w, p.h, p.bgra));
            let mut icons = std::collections::HashMap::from([("Notes".to_string(), picture("icon"))]);
            icons.insert(format!("{}{}", crate::icons::FACE, val("face").unwrap_or("")), picture("face"));
            let staged = || {
                let mut st = demo(!has("light"), None, val("accent").and_then(Color::parse));
                st.notes[0].face = val("face").map(|f| smooth_core::toast::Face { path: f.into(), round: true });
                if let Some(p) = val("cover").and_then(|p| os::image::load(p, 640).ok()) {
                    let tint = smooth_core::color::accent(&p.rgba());
                    st.cover = Some((Arc::new(p.clone()), Bitmap::new(p.w, p.h, p.bgra), tint));
                }
                st
            };
            return layers(&gfx, staged, icons, &dir, &names, scale);
        }
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            std::process::exit(2);
        };
        let out = args.get(1).cloned().unwrap_or("out.png".into());
        // The first pass finds out which pictures are needed.
        for _ in 0..2 {
            let (w, h, px) = paint(&gfx, &st, &list, scale)?;
            let wanted: Vec<String> = st.wanted.borrow_mut().drain().collect();
            for k in wanted {
                let i = crate::icons::load(&k).map(|p| Bitmap::new(p.w, p.h, p.bgra));
                st.icons.borrow_mut().insert(k, i);
            }
            os::image::save_png(std::path::Path::new(&out), &Pixels { w, h, bgra: px })?;
        }
        Ok(())
    }
}

fn pick(st: &mut State, name: &str) -> Option<Vec<What>> {
    let page = |s: &str| Page::ALL.into_iter().find(|p| format!("{p:?}").to_lowercase() == s);
    let island = |s: &str| Island::ALL.iter().copied().find(|i| format!("{i:?}").to_lowercase() == s);
    Some(vec![match name {
        "bar" | "bar-liquid" => return Some(vec![]),
        "home" | "spotify" => {
            if name == "spotify" {
                if let Some(t) = &mut st.track {
                    t.app = "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify".into();
                    t.can_shuffle = true;
                    t.can_repeat = true;
                    t.shuffle = true;
                }
                st.cfg.look.material = smooth_core::config::Material::Glass;
                st.cfg.look.glass_frost = 4.0;
                st.cfg.look.glass_refraction = 62.0;
                st.cfg.look.glass_depth = 32.0;
                st.cfg.look.glass_dispersion = 30.0;
                if let Some(c) = st.cover.as_mut() {
                    c.2 = None;
                }
            }
            What::Home
        }
        "month" => {
            st.month = true;
            st.tab = Tab::Todo;
            What::Home
        }
        "notes" => {
            st.tab = Tab::Notes;
            What::Home
        }
        "start" => What::Start,
        "search" => {
            st.drafts.insert(Field::Search, TextBox::new("no"));
            st.field = Some(Field::Search);
            st.results = crate::search::results(st, "no");
            What::Start
        }
        "code" => What::Code,
        "update" | "updating" | "updated" | "stuck" => {
            st.update = new_version(name != "updated");
            match name {
                "updating" => st.update.stage = Stage::Looking,
                "stuck" => st.update.stage = Stage::Failed(tr("What arrived is not what was published").into()),
                _ => {}
            }
            What::Update
        }
        "clips" | "clips-pictures" | "clips-search" | "clips-empty" | "shot" | "pill-shot" => {
            copy(st);
            if name.ends_with("pictures") {
                st.sort = Sort::Pictures;
            }
            if name.ends_with("search") {
                st.drafts.insert(Field::Clips, TextBox::new("the"));
            }
            if name.ends_with("empty") {
                st.stash = Default::default();
            }
            st.field = Some(Field::Clips);
            st.clips = st.stash.find(st.draft(Field::Clips), st.sort);
            st.selected = st.newest();
            match name {
                "shot" => What::Shot,
                "pill-shot" => {
                    (st.track, st.code) = (None, None);
                    What::Island(Island::Pill)
                }
                _ => What::Clips,
            }
        }
        "about" => {
            st.update = new_version(true);
            What::Settings(Page::About)
        }
        "newer" => {
            st.update = new_version(true);
            What::Home
        }
        "switcher" => What::Switcher,
        "windows" => What::Windows("Notes".into()),
        "carried" => What::Carried(61),
        "quick" => What::Quick(Quick::Main),
        "wifi" => What::Quick(Quick::Wifi),
        "bluetooth" => What::Quick(Quick::Bluetooth),
        "mixer" | "mixer-empty" => {
            st.mixer = true;
            if name == "mixer-empty" {
                st.sound.sessions.clear();
            }
            What::Quick(Quick::Main)
        }
        "sound" => What::Quick(Quick::Sound),
        "power" => What::Quick(Quick::Power),
        "weather" => What::Weather,
        "menu" => What::Menu(Menu::App("Notes".into())),
        "menu-start" => What::Menu(Menu::StartApp("Notes".into())),
        "menu-uninstall" => What::Menu(Menu::Uninstall("Notes".into())),
        "tip" => What::Tip("Visual Studio Code".into()),
        "welcome0" => What::Welcome(0),
        "welcome1" => What::Welcome(1),
        "welcome2" => What::Welcome(2),
        _ => match name.split_once('-') {
            Some(("settings", p)) => {
                if p == "ai-open" {
                    st.cfg.ai.detail = Detail::Accounts;
                    st.cfg.ai.rings = Ring::Dual;
                    What::Settings(Page::Ai)
                } else if p == "liquid" {
                    st.cfg.look.material = smooth_core::config::Material::Glass;
                    st.cfg.look.glass = smooth_core::config::Glass::Live;
                    st.glass_open = true;
                    What::Settings(Page::Look)
                } else {
                    What::Settings(page(p)?)
                }
            }
            Some(("ai", mode)) => {
                st.cfg.ai.detail = Detail::Accounts;
                match mode {
                    "logos" => (st.cfg.ai.rings, st.cfg.ai.logos, st.cfg.ai.names, st.cfg.ai.numbers) = (Ring::Single, true, false, true),
                    "dual" => (st.cfg.ai.rings, st.cfg.ai.logos, st.cfg.ai.names, st.cfg.ai.numbers) = (Ring::Dual, true, false, true),
                    "minimal" => (st.cfg.ai.rings, st.cfg.ai.logos, st.cfg.ai.names, st.cfg.ai.numbers) = (Ring::Dual, true, false, false),
                    "names" => (st.cfg.ai.rings, st.cfg.ai.logos, st.cfg.ai.names, st.cfg.ai.numbers) = (Ring::Dual, true, true, true),
                    _ => return None,
                }
                What::Island(Island::Ai)
            }
            Some(("widget", i)) => What::Widget(island(i)?),
            Some(("pill", mode)) => {
                if mode != "music" {
                    st.track = None;
                }
                let soon = Instant::now() + Duration::from_secs(60);
                match mode {
                    "toast" => st.toast = st.notes.first().map(|n| Toast { note: n.clone(), until: soon, to: To::Sender }),
                    "agent" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Question)]),
                    "agents" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Working), agent("Release notes", Phase::Working)]),
                    "code" => {}
                    "volume" => st.volume_until = Some(soon),
                    "timer" => st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true }),
                    _ => {}
                }
                st.cfg.alerts.agents = Agents::All;
                if mode != "code" {
                    st.code = None;
                }
                if mode == "next" {
                    st.events[0].start = st.now + 720;
                }
                What::Island(Island::Pill)
            }
            _ => return None,
        },
    }])
}

/// Somebody has been copying for a while; the pictures are the ones Windows comes with.
fn copy(st: &mut State) {
    let utc = os::util::now();
    let mut put = |k, ago, p| {
        st.stash.push(k, utc - ago, p);
    };
    let mut at = 86400 * 3;
    for (i, name) in [
        "Screen\\img105",
        "Wallpaper\\ThemeB\\img25",
        "Wallpaper\\ThemeC\\img30",
        "Screen\\img104",
        "Wallpaper\\ThemeD\\img33",
        "Wallpaper\\ThemeA\\img21",
        "Wallpaper\\Windows\\img19",
        "Screen\\img101",
    ]
    .into_iter()
    .enumerate()
    {
        let path = format!("C:\\Windows\\Web\\{name}.jpg");
        if let Ok(Pixels { w, h, .. }) = os::image::load(&path, 4096) {
            let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
            put(StashKind::Image(path), at, Some(Picture { w, h, bytes, shot: i % 2 == 1 }));
            at /= 3;
        }
    }
    put(StashKind::Text("#2f7cf6".into()), 400, None);
    put(
        StashKind::Text("The harbour office opens at eight. Bring the blue folder and both sets of keys, and ask for the tide table at the desk.\n\nThe boat leaves from the second pier.".into()),
        200,
        None,
    );
    put(StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), r"C:\Windows\win.ini".into()]), 120, None);
    put(StashKind::Text("https://www.rust-lang.org/learn".into()), 50, None);
    if let Some(i) = st.stash.items.iter().find(|i| i.shot()) {
        st.shot = Some(Shot { id: i.id, until: Instant::now() + Duration::from_secs(60), away: false });
    }
}

/// The parts of views, each in a file of its own and without the glass, for putting them together elsewhere.
/// `layers.json` says where everything goes. A view can have a value: `pill-volume:0.4`, `search:timer 10`.
fn layers(gfx: &Rc<Gfx>, demo: impl Fn() -> State, mut icons: std::collections::HashMap<String, Option<Rc<Bitmap>>>, dir: &std::path::Path, names: &[&String], scale: f32) -> Result<()> {
    let _ = std::fs::create_dir_all(dir);
    let sh = &gfx.shared;
    let four = |r: Rect| serde_json::json!([r.x, r.y, r.w, r.h]);
    let hex = |c: Color| serde_json::json!([c.r, c.g, c.b, c.a]);
    let mut all = serde_json::Map::new();
    for (n, full) in names.iter().enumerate() {
        let (name, value) = full.split_once(':').unwrap_or((full, ""));
        let mut st = demo();
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            continue;
        };
        let number = value.parse::<f32>().ok();
        match (name, number) {
            ("pill-volume", Some(v)) => st.sound.volume = v,
            ("pill-timer", Some(v)) => st.timer = Some(Timer { total: 600, ends: Instant::now(), paused: None, focus: false }).map(|t| Timer { ends: t.ends + Duration::from_secs_f32(v), ..t }),
            ("switcher", Some(v)) => {
                st.selected = v as usize;
                st.switch.truncate(6);
            }
            ("search", _) if !value.is_empty() => {
                st.drafts.insert(Field::Search, TextBox::new(value));
                st.results = crate::search::results(&st, value);
                st.selected = 0;
            }
            _ => {}
        }
        let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let whole = list.is_empty();
        let parts: Vec<(What, Rect)> = if whole {
            layout::islands(&st, sh, &mut ctx, None).into_iter().map(|(i, r)| (What::Island(i), r)).collect()
        } else {
            let s = views::size(&st, sh, ctx, &list[0]);
            vec![(list[0].clone(), rect(0.0, 0.0, s.0, s.1))]
        };
        for (what, r) in parts {
            let key = match &what {
                What::Island(i) if whole => format!("{full}/{}", format!("{i:?}").to_lowercase()),
                _ => full.to_string(),
            };
            let file = |k: &str| format!("{n}{}{k}.png", if whole { key.rsplit('/').next().unwrap_or("") } else { "" });
            let mut out = Out::default();
            // Twice: the first time finds out which pictures are needed.
            for _ in 0..2 {
                st.icons.borrow_mut().extend(icons.clone());
                let (w, h) = ((r.w * scale).ceil() as u32, (r.h * scale).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale, |p| {
                    p.inner(rect(0.0, 0.0, r.w, r.h), |p| {
                        let mut ui = Ui::new(p, &st, ctx);
                        views::draw(&mut ui, &what);
                        out = ui.out;
                    });
                    if let Some((a, h)) = out.body {
                        p.clip(a);
                        p.inner(rect(a.x, a.y, a.w, h), |p| views::body(&mut Ui::new(p, &st, ctx), &what));
                        p.unclip();
                    }
                })?;
                os::image::save_png(&dir.join(file("")), &Pixels { w, h, bgra })?;
                for k in st.wanted.borrow_mut().drain() {
                    icons.entry(k.clone()).or_insert_with(|| crate::icons::load(&k).map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                }
            }
            let mut sprites = vec![];
            for (i, s) in out.sprites.iter().enumerate() {
                let (w, h) = ((s.r.w * scale * 1.5).ceil() as u32, (s.r.h * scale * 1.5).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale * 1.5, |p| draw_sprite(p, &st.pal, &s.draw, p.area()))?;
                let name = file(&format!("-{i}"));
                os::image::save_png(&dir.join(&name), &Pixels { w, h, bgra })?;
                sprites.push(serde_json::json!({ "key": s.key, "at": four(s.r), "file": name }));
            }
            let view = serde_json::json!({
                "file": file(""), "at": four(r), "radius": views::radius(&what, r.h), "sprites": sprites,
                "ring": out.ring.map(|(r, q)| serde_json::json!([r.x, r.y, r.w, r.h, q])),
                "wave": out.wave.map(|(r, c)| serde_json::json!({ "at": four(r), "colour": hex(c) })),
                "caret": out.caret.map(four),
                "windows": out.thumbs.iter().map(|(h, r)| serde_json::json!({ "id": h, "at": four(*r) })).collect::<Vec<_>>(),
                "spots": out.spots.iter().map(|s| serde_json::json!({ "name": s.label, "at": four(s.r) })).collect::<Vec<_>>(),
            });
            all.insert(key, view);
        }
        let p = &st.pal;
        all.insert("palette".into(), serde_json::json!({ "accent": hex(p.accent), "text": hex(p.text), "dim": hex(p.dim), "rim": hex(p.rim), "top": hex(p.tint.0), "bottom": hex(p.tint.1) }));
    }
    let _ = std::fs::write(dir.join("layers.json"), serde_json::Value::Object(all).to_string());
    Ok(())
}

/// Renders a static-wallpaper showcase of Smooth's real Liquid Glass bar, Home panel, and
/// Appearance settings using Smooth's exact `smooth_motion::Motion` spring physics
/// (`panel()` = omega 15.0 / zeta 0.78, `retreat()` = omega 19.0 / zeta 1.0).
fn liquid_showcase_seq(
    gfx: &Rc<Gfx>,
    st: &mut State,
    wall: Option<&str>,
    scale: f32,
    single_out: Option<&str>,
    frames_dir: Option<&std::path::Path>,
    count: usize,
) -> Result<()> {
    let (w, h) = (1536.0_f32, 864.0_f32);
    let (pw, ph) = ((w * scale).round() as u32, (h * scale).round() as u32);
    let sh = &gfx.shared;
    st.accent = rgb(0x907ef8);
    st.cfg.look.material = smooth_core::config::Material::Glass;
    st.cfg.look.glass = smooth_core::config::Glass::Wallpaper;
    st.cfg.look.glass_refraction = 68.0;
    st.cfg.look.glass_depth = 38.0;
    st.cfg.look.glass_dispersion = 48.0;
    st.cfg.look.glass_frost = 0.0;
    st.cfg.look.glass_light_angle = -45.0;
    st.cfg.look.glass_light_intensity = 54.0;
    st.cfg.look.glass_splay = 76.0;
    st.cfg.look.glass_border = 0.0;
    st.glass_open = true;
    st.pal = Palette::new(true, st.accent, 0.24);
    let photo = wall.and_then(|f| os::image::load(f, 2048).ok()).map(|p| Bitmap::new(p.w, p.h, p.bgra));

    // Completely static wallpaper so only Smooth's Liquid Glass panels animate.
    let bg_px = gfx.offscreen(pw, ph, scale, |p| {
        if let Some(b) = &photo {
            p.image(b, rect(0.0, 0.0, w, h), 0.0, 1.0);
        } else {
            p.fill_gradient(rect(0.0, 0.0, w, h), 0.0, &[(0.0, rgb(0x0b1024)), (1.0, rgb(0x1f2d5e))], true);
        }
    })?;
    let bg_bmp = Bitmap::new(pw, ph, bg_px);

    let mut ctx = Ctx { apps: 10, monitor: 1, w, h };
    // Pre-fetch icons once.
    {
        let mut ctx_probe = ctx;
        let _ = gfx.offscreen(64, 64, 1.0, |p| {
            for (i, r) in layout::islands(st, sh, &mut ctx_probe, None) {
                view(p, st, ctx_probe, &What::Island(i), r);
            }
            view(p, st, ctx_probe, &What::Home, rect(0.0, 0.0, 456.0, 560.0));
        });
        let wanted: Vec<String> = st.wanted.borrow_mut().drain().collect();
        for k in wanted {
            let i = crate::icons::load(&k).map(|p| Bitmap::new(p.w, p.h, p.bgra));
            st.icons.borrow_mut().insert(k, i);
        }
    }

    st.cfg.bar.order.retain(|i| !matches!(i, Island::Github | Island::Disk));
    let islands_rest = layout::islands(st, sh, &mut ctx, None);
    let home_sz = views::size(st, sh, ctx, &What::Home);
    let islands_home = layout::islands(st, sh, &mut ctx, Some((Island::Pill, home_sz)));
    let liq = smooth_compose::Liquid {
        refraction: st.cfg.look.glass_refraction,
        depth: st.cfg.look.glass_depth,
        dispersion: st.cfg.look.glass_dispersion,
        frost: 0.0,
        light_angle: st.cfg.look.glass_light_angle,
        light_intensity: st.cfg.look.glass_light_intensity,
        splay: st.cfg.look.glass_splay,
        border: st.cfg.look.glass_border,
    };

    // Pre-render each island's resting content bitmap once (so islands can glide smoothly apart
    // and the Pill's own text can cross-fade cleanly into Home, matching real Smooth).
    let mut island_cbmps = std::collections::HashMap::new();
    for (i, r) in &islands_rest {
        let px_buf = gfx.offscreen((r.w * scale).ceil() as u32, (r.h * scale).ceil() as u32, scale, |p| {
            view(p, st, ctx, &What::Island(*i), rect(0.0, 0.0, r.w, r.h));
        })?;
        island_cbmps.insert(*i, Bitmap::new((r.w * scale).ceil() as u32, (r.h * scale).ceil() as u32, px_buf));
    }

    // Pre-render Home and Settings->Appearance content layers once.
    let home_target = islands_home.iter().find(|(i, _)| *i == Island::Pill).map(|(_, r)| *r).unwrap_or(rect((w - home_sz.0) * 0.5, h - 10.0 - home_sz.1, home_sz.0, home_sz.1));
    let home_rad = views::radius(&What::Home, home_target.h);
    let home_cpx = gfx.offscreen((home_target.w * scale).ceil() as u32, (home_target.h * scale).ceil() as u32, scale, |p| {
        view(p, st, ctx, &What::Home, rect(0.0, 0.0, home_target.w, home_target.h));
    })?;
    let home_cbmp = Bitmap::new((home_target.w * scale).ceil() as u32, (home_target.h * scale).ceil() as u32, home_cpx);

    let set_what = What::Settings(Page::Look);
    let set_sz = views::size(st, sh, ctx, &set_what);
    let set_target = layout::middle(ctx, set_sz);
    let set_rad = views::radius(&set_what, set_target.h);
    let set_cpx = gfx.offscreen((set_target.w * scale).ceil() as u32, (set_target.h * scale).ceil() as u32, scale, |p| {
        view(p, st, ctx, &set_what, rect(0.0, 0.0, set_target.w, set_target.h));
    })?;
    let set_cbmp = Bitmap::new((set_target.w * scale).ceil() as u32, (set_target.h * scale).ceil() as u32, set_cpx);

    // Pre-render resting lenses & full resting frame (used whenever bar islands are settled).
    let mut rest_lenses = Vec::with_capacity(islands_rest.len());
    for (i, r) in &islands_rest {
        let what = What::Island(*i);
        let rad = views::radius(&what, r.h);
        let shape = smooth_compose::Shape { rect: rect(r.x * scale, r.y * scale, r.w * scale, r.h * scale), radius: rad * scale };
        let (lw, lh, lpx) = smooth_compose::glass::render_liquid_preview(&bg_bmp, (pw as f32, ph as f32), shape, &liq, scale, true);
        rest_lenses.push((*i, *r, rad, Bitmap::new(lw, lh, lpx)));
    }
    let rest_px = gfx.offscreen(pw, ph, scale, |p| {
        p.image(&bg_bmp, rect(0.0, 0.0, w, h), 0.0, 1.0);
        for (i, r, rad, bmp) in &rest_lenses {
            for k in (1..=8).rev() {
                let g = k as f32 * 1.8;
                p.fill(rect(r.x - g, r.y - g + 5.0, r.w + 2.0 * g, r.h + 2.0 * g), rad + g, Color::BLACK.alpha(0.018));
            }
            p.image(bmp, *r, *rad, 1.0);
            p.fill_gradient(*r, *rad, &[(0.0, Color::WHITE.alpha(0.08)), (1.0, Color::BLACK.alpha(0.06))], false);
            if let Some(cb) = island_cbmps.get(i) {
                p.image(cb, *r, *rad, 1.0);
            }
        }
    })?;
    let rest_bmp = Bitmap::new(pw, ph, rest_px);

    // Pre-render fully parted bar (open Home) lenses too so steady hold frames reuse them cleanly.
    let home_map: std::collections::HashMap<Island, Rect> = islands_home.iter().copied().collect();
    let lerp_r = |a: Rect, b: Rect, t: f32| rect(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, (a.w + (b.w - a.w) * t).max(8.0), (a.h + (b.h - a.h) * t).max(8.0));

    let motion = smooth_motion::Motion::default();
    let sp_open = motion.panel().unwrap(); // omega=15.0, zeta=0.78 (exact Smooth spring)
    let sp_close = motion.retreat().unwrap(); // omega=19.0, zeta=1.0 (no overshoot on exit)
    let ease_out = |u: f32| 1.0 - (1.0 - u.clamp(0.0, 1.0)).powi(3);
    let ease_in_out = |u: f32| {
        let u = u.clamp(0.0, 1.0);
        u * u * (3.0 - 2.0 * u)
    };

    let render_morph = |path: &str, open_v: f32, pill_a: f32, home_a: f32, home_zoom: f32| -> Result<()> {
        let mut draw_list = Vec::with_capacity(islands_rest.len());
        for (i, rr) in &islands_rest {
            let hr = home_map.get(i).copied().unwrap_or(*rr);
            let cur = lerp_r(*rr, hr, open_v);
            let rad = if *i == Island::Pill {
                let r0 = views::radius(&What::Island(Island::Pill), rr.h);
                (r0 + (home_rad - r0) * open_v.clamp(0.0, 1.0)).min(cur.h * 0.5)
            } else {
                views::radius(&What::Island(*i), cur.h)
            };
            let shape = smooth_compose::Shape { rect: rect(cur.x * scale, cur.y * scale, cur.w * scale, cur.h * scale), radius: rad * scale };
            let (lw, lh, lpx) = smooth_compose::glass::render_liquid_preview(&bg_bmp, (pw as f32, ph as f32), shape, &liq, scale, true);
            draw_list.push((*i, *rr, cur, rad, Bitmap::new(lw, lh, lpx)));
        }
        let out_px = gfx.offscreen(pw, ph, scale, |p| {
            p.image(&bg_bmp, rect(0.0, 0.0, w, h), 0.0, 1.0);
            // Draw non-Pill islands first so the growing Home panel always lies above its neighbours.
            for pass in 0..2 {
                for (i, rr, cur, rad, lbmp) in &draw_list {
                    if (pass == 0) == (*i == Island::Pill) {
                        continue;
                    }
                    let is_pill = *i == Island::Pill;
                    let shadow_steps = if is_pill && open_v > 0.05 { 12 } else { 8 };
                    for k in (1..=shadow_steps).rev() {
                        let g = k as f32 * if is_pill && open_v > 0.05 { 2.0 } else { 1.8 };
                        let a = if is_pill && open_v > 0.05 { 0.015 } else { 0.018 };
                        p.fill(rect(cur.x - g, cur.y - g + 5.0, cur.w + 2.0 * g, cur.h + 2.0 * g), rad + g, Color::BLACK.alpha(a));
                    }
                    p.image(lbmp, *cur, *rad, 1.0);
                    let bottom_shade = if is_pill { 0.06 + 0.08 * open_v.clamp(0.0, 1.0) } else { 0.06 };
                    p.fill_gradient(*cur, *rad, &[(0.0, Color::WHITE.alpha(0.07)), (1.0, Color::BLACK.alpha(bottom_shade))], false);
                    if is_pill {
                        p.clip(*cur);
                        if pill_a > 0.01 {
                            if let Some(cb) = island_cbmps.get(i) {
                                p.image(cb, rect(cur.cx() - rr.w * 0.5, cur.bottom() - rr.h, rr.w, rr.h), *rad, pill_a);
                            }
                        }
                        if home_a > 0.01 {
                            let zw = home_target.w * home_zoom;
                            let zh = home_target.h * home_zoom;
                            p.image(&home_cbmp, rect(cur.cx() - zw * 0.5, cur.bottom() - zh, zw, zh), *rad, home_a);
                        }
                        p.unclip();
                    } else if let Some(cb) = island_cbmps.get(i) {
                        p.clip(*cur);
                        p.image(cb, rect(cur.x, cur.y, rr.w, rr.h), *rad, 1.0);
                        p.unclip();
                    }
                }
            }
        })?;
        os::image::save_png(std::path::Path::new(path), &Pixels { w: pw, h: ph, bgra: out_px })
    };

    // Paint Settings sheet using exact Glass::pop_in / Glass::pop_out (fade + scale over resting bar).
    let render_sheet = |path: &str, sheet: Option<(f32, f32)>| -> Result<()> {
        let Some((s_v, alpha)) = sheet else {
            return os::image::save_png(std::path::Path::new(path), &Pixels { w: pw, h: ph, bgra: rest_bmp.bgra.clone() });
        };
        let cw = set_target.w * s_v;
        let ch = set_target.h * s_v;
        let cur = rect(set_target.cx() - cw * 0.5, set_target.cy() - ch * 0.5, cw.max(12.0), ch.max(12.0));
        let rad = set_rad * s_v;
        let shape = smooth_compose::Shape { rect: rect(cur.x * scale, cur.y * scale, cur.w * scale, cur.h * scale), radius: rad * scale };
        let (lw, lh, lpx) = smooth_compose::glass::render_liquid_preview(&bg_bmp, (pw as f32, ph as f32), shape, &liq, scale, true);
        let lbmp = Bitmap::new(lw, lh, lpx);
        let out_px = gfx.offscreen(pw, ph, scale, |p| {
            p.image(&rest_bmp, rect(0.0, 0.0, w, h), 0.0, 1.0);
            for k in (1..=12).rev() {
                let g = k as f32 * 2.0;
                p.fill(rect(cur.x - g, cur.y - g + 6.0, cur.w + 2.0 * g, cur.h + 2.0 * g), rad + g, Color::BLACK.alpha(0.015 * alpha));
            }
            p.image(&lbmp, cur, rad, alpha);
            p.fill_gradient(cur, rad, &[(0.0, Color::WHITE.alpha(0.055 * alpha)), (1.0, Color::BLACK.alpha(0.14 * alpha))], false);
            p.image(&set_cbmp, cur, rad, alpha);
        })?;
        os::image::save_png(std::path::Path::new(path), &Pixels { w: pw, h: ph, bgra: out_px })
    };

    if let Some(out) = single_out {
        return render_morph(out, 1.0, 0.0, 1.0, 1.0);
    }

    let Some(dir) = frames_dir else { return Ok(()) };
    // Timeline (4.5s @ 30 FPS = 135 frames, seamless loop back to bare bar):
    //   0.00..0.35s : clean bar at rest
    //   0.35..1.90s : Pill morphs into Home while neighbours part aside (real Motion::panel())
    //   1.90..2.35s : Home retreats cleanly back into Pill (real Motion::retreat(), zero overshoot)
    //   2.35..2.65s : brief clean bar beat
    //   2.65..4.15s : Settings -> Appearance pops in (exact Glass::pop_in: 0.93->1.0, 140ms) & holds
    //   4.15..4.50s : Settings -> Appearance pops out (exact Glass::pop_out: 1.0->0.96, 140ms)
    let cin = motion.content_in().as_secs_f32();
    let cout = motion.content_out().as_secs_f32();
    let pop = motion.popover().as_secs_f32();
    let total_s = 4.5_f32;
    for i in 0..count {
        let t = (i as f32 / count as f32) * total_s;
        let out_path = dir.join(format!("frame_{i:03}.png"));
        let out_s = out_path.to_string_lossy();
        if (0.35..2.35).contains(&t) {
            if t < 1.90 {
                let dt = t - 0.35;
                let (open_v, _) = sp_open.sample(0.0, 0.0, 1.0, dt);
                let pill_a = (1.0 - dt / cout).clamp(0.0, 1.0);
                let home_a = ease_out((dt - cout * 0.5) / cin);
                let home_z = 0.95 + 0.05 * ease_out(dt / (cin * 3.0));
                render_morph(&out_s, open_v, pill_a, home_a, home_z)?;
            } else {
                let dt = t - 1.90;
                let (open_v, _) = sp_close.sample(1.0, 0.0, 0.0, dt);
                let home_a = (1.0 - dt / cout).clamp(0.0, 1.0);
                let pill_a = ease_out((dt - cout * 0.5) / cin);
                render_morph(&out_s, open_v, pill_a, home_a, 1.0)?;
            }
        } else if (2.65..4.15 + pop).contains(&t) {
            if t < 4.15 {
                let u = ease_out((t - 2.65) / pop);
                render_sheet(&out_s, Some((0.93 + 0.07 * u, u)))?;
            } else {
                let u = ease_in_out((t - 4.15) / pop);
                render_sheet(&out_s, Some((1.0 - 0.04 * u, 1.0 - u)))?;
            }
        } else {
            render_sheet(&out_s, None)?;
        }
    }
    Ok(())
}

fn new_version(newer: bool) -> Update {
    let own = Version::own();
    let item = |t: &str| Note::Item(t.into());
    let notes = vec![
        Note::Head("New".into()),
        item("New versions are only looked for when you click in Settings; nothing installs itself."),
        item("Windows can be moved to another screen by dragging their preview."),
        Note::Head("Better".into()),
        item("Alt+Tab lays windows out wider than tall."),
        item("Notifications show the picture of whoever wrote."),
    ];
    let version = if newer { Version(own.0, own.1 + 1, 0) } else { own };
    let release = Release { version, notes, url: String::new(), api: String::new(), size: 1, sum: String::new(), page: String::new() };
    Update { release: Some(release), stage: Stage::Rest, looked: Some(Date::new(2026, 5, 14).at(16 * 60)) }
}

fn agent(title: &str, phase: Phase) -> Agent {
    Agent { id: title.into(), title: title.into(), project: "Notes".into(), run: String::new(), phase }
}

fn glass(p: &mut Painter, st: &State, r: Rect, radius: f32) {
    if st.cfg.look.shadow && st.cfg.look.shadow_opacity > 0.0 && st.cfg.look.shadow_radius > 0.0 {
        let base = if st.pal.dark { 0.018 } else { 0.007 };
        let alpha = base * st.cfg.look.shadow_opacity;
        let step = 1.6 * (st.cfg.look.shadow_radius / 34.0);
        for i in (1..=14).rev() {
            let g = i as f32 * step;
            p.fill(rect(r.x - g, r.y - g + 5.0, r.w + 2.0 * g, r.h + 2.0 * g), radius + g, Color::BLACK.alpha(alpha));
        }
    }
    if st.cfg.look.material == smooth_core::config::Material::Glass {
        if let Some(wall) = &st.wallpaper {
            let l = &st.cfg.look;
            let liq = smooth_compose::Liquid {
                refraction: l.glass_refraction,
                depth: l.glass_depth,
                dispersion: l.glass_dispersion,
                frost: l.glass_frost,
                light_angle: l.glass_light_angle,
                light_intensity: l.glass_light_intensity,
                splay: l.glass_splay,
                border: l.glass_border,
            };
            let area = p.area();
            let shape = smooth_compose::Shape { rect: r, radius };
            let (lw, lh, lpx) = smooth_compose::glass::render_liquid_preview(wall, (area.w, area.h), shape, &liq, 1.0, st.pal.dark);
            let bmp = Bitmap::new(lw, lh, lpx);
            p.image(&bmp, r, radius, 1.0);
        }
        p.fill_gradient(r, radius, &[(0.0, st.pal.tint.0.alpha(0.28)), (1.0, st.pal.tint.1.alpha(0.20))], false);
        if st.cfg.look.glass_border > 0.01 {
            p.stroke(r, radius, 1.0, st.pal.rim.alpha(st.cfg.look.glass_border / 100.0));
        }
        return;
    }
    p.fill_gradient(r, radius, &[(0.0, st.pal.tint.0), (1.0, st.pal.tint.1)], false);
    p.stroke(r, radius, 1.0, st.pal.rim);
}

/// One view the way the compositor would show it.
pub fn view(p: &mut Painter, st: &State, ctx: Ctx, w: &What, r: Rect) -> Out {
    let mut out = Out::default();
    p.inner(r, |p| {
        let mut ui = Ui::new(p, st, ctx);
        views::draw(&mut ui, w);
        out = ui.out;
        if let Some((r, q)) = out.ring {
            p.stroke(r, q, 2.0, st.pal.accent);
        }
        for s in &out.sprites {
            draw_sprite(p, &st.pal, &s.draw, s.r);
        }
        if let Some((r, c)) = out.wave {
            for i in 0..5 {
                let h = r.h * [0.45, 0.8, 1.0, 0.6, 0.3][i];
                p.fill(rect(r.x + i as f32 * 5.6, r.cy() - h / 2.0, 3.4, h), 1.7, c);
            }
        }
        if let Some((r, t, s)) = &out.marquee {
            p.text(t, *r, *s);
        }
        if let Some(r) = out.caret {
            p.fill(r, 0.8, st.pal.accent);
        }
        for (_, r) in &out.thumbs {
            p.fill_gradient(*r, 9.0, &[(0.0, rgb(0x2b3350)), (1.0, rgb(0x10131f))], false);
        }
        if let Some((r, h)) = out.body {
            p.clip(r);
            p.inner(rect(r.x, r.y, r.w, h), |p| {
                let mut ui = Ui::new(p, st, ctx);
                views::body(&mut ui, w);
                let o = ui.out;
                if let Some((r, q)) = o.ring {
                    p.stroke(r, q, 2.0, st.pal.accent);
                }
                if let Some(c) = o.caret {
                    p.fill(c, 0.8, st.pal.accent);
                }
            });
            p.unclip();
        }
    });
    out
}
fn paint(gfx: &Rc<Gfx>, st: &State, list: &[What], scale: f32) -> Result<(u32, u32, Vec<u8>)> {
    let sh = &gfx.shared;
    let mut ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    let (w, h) = match list.first() {
        None => (1920.0, 130.0),
        Some(x) => {
            let s = views::size(st, sh, ctx, x);
            (s.0 + 80.0, s.1 + 80.0)
        }
    };
    let (pw, ph) = ((w * scale) as u32, (h * scale) as u32);
    let px = gfx.offscreen(pw, ph, scale, |p| {
        match &st.wallpaper {
            Some(b) => p.image(b, p.area(), 0.0, 1.0),
            None => p.fill_gradient(p.area(), 0.0, &[(0.0, rgb(0x3a4a7a)), (1.0, rgb(0xb0688c))], true),
        }
        match list.first() {
            None => {
                let all = layout::islands(st, sh, &mut ctx, None);
                for (i, r) in all {
                    let r = r.offset(0.0, h - ctx.h);
                    let what = What::Island(i);
                    glass(p, st, r, views::radius(&what, r.h));
                    view(p, st, ctx, &what, r);
                }
            }
            Some(x) => {
                let r = rect(40.0, 40.0, w - 80.0, h - 80.0);
                glass(p, st, r, views::radius(x, r.h));
                view(p, st, ctx, x, r);
            }
        }
    })?;
    Ok((pw, ph, px))
}

/// A made-up day, so that every view has something to show.
fn demo(dark: bool, wall: Option<&str>, accent: Option<Color>) -> State {
    let mut cfg = Config::default();
    cfg.general.name = "Ada".into();
    cfg.bar.order = vec![Island::Wallpaper, Island::Github, Island::Cpu, Island::Memory, Island::Status, Island::Pill, Island::Apps, Island::Ai, Island::Disk];
    cfg.weather.town = Some(Town { name: "Kraków".into(), region: "Małopolskie, Polska".into(), lat: 50.0, lon: 20.0 });
    cfg.feeds.github = "ada".into();
    cfg.bar.hidden_apps = vec!["Hidden".into()];
    let mut st = State::new(cfg, os::util::SystemLook { dark, transparency: true, animations: true, h24: true, polish: false });
    let day = Date::new(2026, 5, 14);
    (st.now, st.day) = (day.at(16 * 60 + 29), day);
    st.user = "Ada Nowak".into();
    let picture = match wall {
        Some(f) => os::image::load(f, if accent.is_some() { 4096 } else { 480 }).ok(),
        None => None,
    };
    if let (None, Some(a)) = (&picture, accent) {
        st.accent = a;
        st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
    }
    if let Some(mut p) = picture {
        match accent {
            Some(a) => {
                st.accent = a;
                st.cfg.bar.order.retain(|i| *i != Island::Wallpaper);
            }
            None => {
                st.accent = smooth_core::color::accent(&p.rgba()).unwrap_or(st.accent);
                p.blur(st.cfg.look.blur as usize);
            }
        }
        st.wallpaper = Some(Bitmap::new(p.w, p.h, p.bgra));
    }
    st.pal = Palette::new(dark, st.accent, st.cfg.look.tint);
    let app = |id: &str, name: &str, t: &str| os::apps::App { id: id.into(), name: name.into(), target: t.into(), ..Default::default() };
    st.apps = vec![
        app("Microsoft.Windows.Explorer", "Explorer", ""),
        app("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Notepad", ""),
        app("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Calculator", ""),
        app("Microsoft.Paint_8wekyb3d8bbwe!App", "Paint", ""),
        app("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "Terminal", ""),
        app("MSEdge", "Microsoft Edge", ""),
        app("Notes", "Notes", ""),
        app("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", "Settings", ""),
    ];
    let notes = &mut st.apps[6];
    (notes.target, notes.remove) = (r"C:\Program Files\Notes\notes.exe".into(), Remove::Entry(Entry { name: "Notes".into(), ..Default::default() }));
    let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
    st.taskbar_pins = ids[..5].to_vec();
    st.tasks = ids
        .iter()
        .enumerate()
        .map(|(i, id)| Task { id: id.clone(), windows: if i % 2 == 0 { (0..1 + i as isize / 3).map(|k| (i * 10) as isize + k + 1).collect() } else { vec![] }, pinned: i < 5 })
        .collect();
    for t in &st.tasks {
        for w in &t.windows {
            st.owner.insert(*w, t.id.clone());
            let title = match w {
                1 => "Pictures",
                21 => "Calculator",
                41 => "cargo build",
                42 => "~/projects",
                61 => "Packing list",
                62 => "Recipes",
                _ => "Ideas for the garden",
            };
            st.wins.push(os::wins::Win { hwnd: *w, title: title.into(), aumid: t.id.clone(), exe: String::new(), pid: 1, minimized: w % 4 == 3, monitor: 1 });
        }
    }
    st.active = 21;
    st.attention.insert(61);
    st.switch = st.wins.iter().map(|w| w.hwnd).collect();
    st.selected = 1;
    let mut cover = vec![];
    for y in 0..96u32 {
        for x in 0..96u32 {
            let d = ((x as f32 - 60.0).hypot(y as f32 - 38.0) / 26.0).min(1.0);
            cover.extend_from_slice(&[(150.0 - 70.0 * d) as u8, (120.0 + 60.0 * (1.0 - d)) as u8, (240.0 - 60.0 * d - y as f32 * 0.6) as u8, 255]);
        }
    }
    let cover = Arc::new(Pixels { w: 96, h: 96, bgra: cover });
    let tint = smooth_core::color::accent(&cover.rgba());
    st.cover = Some((cover.clone(), Bitmap::new(96, 96, cover.bgra.clone()), tint));
    st.track = Some(os::media::Track {
        app: "MSEdge".into(),
        title: "Northern Lights".into(),
        artist: "The Quiet Hours".into(),
        cover: Some(cover),
        playing: true,
        position: 83.0,
        duration: 214.0,
        at: Instant::now(),
        can_next: true,
        can_prev: true,
        can_seek: true,
        shuffle: false,
        repeat: os::media::Repeat::Off,
        can_shuffle: false,
        can_repeat: false,
        sources: 2,
    });
    let dev = |id: &str, name: &str, h| os::audio::Device { id: id.into(), name: name.into(), headphones: h };
    let ses = |exe: &str, volume, muted| os::audio::Session { exe: exe.into(), volume, muted, playing: true };
    st.sound = os::audio::Sound {
        volume: 0.62,
        muted: false,
        device: "a".into(),
        devices: vec![dev("a", "Headphones", true), dev("b", "Desk speakers", false)],
        sessions: vec![ses(r"C:\Windows\explorer.exe", 0.8, false), ses(r"C:\Windows\notepad.exe", 0.4, true), ses("", 0.5, false)],
    };
    let wifi = |s: &str, signal, secure, known, connected| os::net::Wifi { ssid: s.into(), signal, secure, known, connected, profile: String::new() };
    let bt = |n: &str, connected, battery| os::net::Bluetooth { name: n.into(), connected, battery };
    st.net = os::net::Net {
        online: true,
        name: "Lighthouse".into(),
        wireless: true,
        bars: 3,
        wifi: Some(true),
        bluetooth: Some(true),
        networks: vec![wifi("Lighthouse", 90, true, true, true), wifi("Harbour Guest", 70, false, false, false), wifi("Library", 40, true, false, false)],
        blocked: false,
        failed: Some("Harbour Guest".into()),
        devices: vec![bt("Headphones", true, Some(80)), bt("Keyboard", false, None)],
    };
    st.wifi_ask = Some("Library".into());
    st.battery = Some(os::power::Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: Some(312) });
    st.screens = vec![os::power::Screen { monitor: 1, level: 0.7 }];
    st.mode = Some(os::power::Mode::Balanced);
    st.plans = vec![os::power::Plan { id: 1, name: "Balanced".into(), active: true }, os::power::Plan { id: 2, name: "High performance".into(), active: false }];
    const GB: u64 = 1 << 30;
    let disk = |letter, label: &str, free, total| os::stats::Disk { letter, label: label.into(), free: free * GB, total: total * GB };
    st.stats = os::stats::Stats { cpu: 0.41, mem_used: 27 * GB, mem_total: 32 * GB, disks: vec![disk('C', "", 296, 953), disk('D', "Games", 120, 1862)], down: 1.4e6, up: 9.2e4 };
    st.cpu = (0..60).map(|i| 0.25 + 0.2 * (i as f32 * 0.35).sin().abs() + if i % 13 == 0 { 0.25 } else { 0.0 }).collect();
    st.traffic = (0..60).map(|i| (6e5 + 5e5 * (i as f32 * 0.3).sin(), 1e5 + 8e4 * (i as f32 * 0.5).cos())).collect();
    st.top = [("explorer", 0.12, 900), ("notepad", 0.06, 420), ("regedit", 0.02, 300), ("write", 0.01, 210), ("hh", 0.01, 120), ("splwow64", 0.0, 80)]
        .iter()
        .map(|p| os::stats::Process { exe: format!(r"C:\Windows\{}.exe", p.0), cpu: p.1, memory: p.2 << 20 })
        .collect();
    let utc = os::util::now();
    let note =
        |id, app: &str, aumid: &str, title: &str, body: &str, ago| os::notify::Note { id, app: app.into(), aumid: aumid.into(), title: title.into(), body: body.into(), at: utc - ago, face: None };
    st.notes = vec![
        note(1, "Mail", "MSEdge", "Olek Kowal", "Are we still on for tomorrow? I can bring the prints.", 240),
        note(2, "Calendar", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Design review", "Starts in 15 minutes in the small room", 3000),
    ];
    st.code = Some(Code { digits: "482913".into(), from: "Messages".into(), copied: false, until: Instant::now() + Duration::from_secs(60) });
    for (t, k) in [
        (500, StashKind::Text("https://www.rust-lang.org/learn".into())),
        (90, StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), "b".into()])),
        (40, StashKind::Text("Meet at the north entrance, 13:00".into())),
        (5, StashKind::Code { code: "482913".into(), from: "Messages".into() }),
    ] {
        st.stash.push(k, utc - t, None);
    }
    st.stash.items[1].pinned = true;
    st.todos = [("Send the invoice", false), ("Water the plants", false), ("Book train tickets", true)].iter().map(|t| Todo { text: t.0.into(), done: t.1, day }).collect();
    let ev = |t: &str, place: &str, d: i64, m: i64, len: i64| Event { title: t.into(), place: place.into(), start: day.add(d).at(m), end: day.add(d).at(m + len), all_day: false };
    st.events = vec![ev("Design review", "Small room", 0, 990, 45), ev("Dinner with Ola", "", 0, 1140, 90), ev("Dentist", "", 2, 600, 30), ev("Release day", "", 4, 540, 60)];
    st.own = vec![OwnEvent { title: "Call the bank".into(), start: day.at(17 * 60 + 30) }];
    st.weather = Some(Weather {
        temp: 17.0,
        feels: 15.4,
        wind: 14.0,
        humidity: 62.0,
        sky: Sky::Partly,
        day: true,
        hours: (0..24).map(|i| (((16 + i) % 24) as u8, 17.0 - i as f32 * 0.4, if i % 5 == 3 { Sky::Rain } else { Sky::Partly }, i as f32 * 7.0 % 60.0)).collect(),
        days: (0..7).map(|i| (day.add(i), 6.0 + i as f32, 15.0 + (i % 3) as f32 * 2.0, [Sky::Partly, Sky::Rain, Sky::Clear][i as usize % 3])).collect(),
    });
    let win = |label: &str, used, left, length| Window { label: label.into(), used, resets_at: utc + left, length };
    let plan = |id: &str, name: &str, maker: &str, windows, ago| Plan { id: id.into(), name: name.into(), maker: maker.into(), windows, seen: utc - ago, spare: 0 };
    st.accounts = vec![
        plan("claude", "Claude", "Claude", vec![win("", 58.0, 7200, 18000), win("", 34.0, 4 * 86400, 7 * 86400)], 0),
        plan("codex", "Codex", "Codex", vec![win("", 81.0, 9000, 18000), win("", 61.0, 2 * 86400, 7 * 86400)], 4000),
        plan("antigravity", "Antigravity", "Antigravity", vec![win("", 12.0, 14400, 18000), win("", 24.0, 5 * 86400, 7 * 86400)], 60),
    ];
    st.found = crate::jobs::Found { t3: Some(2), antigravity: true, own: vec![] };
    st.github = (0..200).map(|i| (day.add(i - 199), [0, 2, 1, 3, 4, 0, 1][(i * i) as usize % 7], (i * i) as u32 % 7 * 2)).map(|(d, l, n)| (d, l, if l == 0 { 0 } else { n.max(1) })).collect();
    for d in 0..7 {
        for (i, a) in ids.iter().enumerate().take(5) {
            st.screen.add(day.add(-d), a, 900 * (5 - i as i64) + d * 700);
        }
    }
    st.recent = vec![("notepad.exe".into(), r"C:\Windows\notepad.exe".into()), ("win.ini".into(), r"C:\Windows\win.ini".into())];
    st.wallpapers = os::wallpaper::choices_named(12, 12);
    st.towns = vec![];
    st
}
