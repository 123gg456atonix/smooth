//! Doing what was asked for.
use crate::app::{App, Tick};
use crate::jobs;
use crate::overlay::{floats, grows_from, Slot};
use crate::state::*;
use crate::surface::{Poke, STEP};
use crate::views::topic;
use crate::win;
use smooth_core::agents::Maker;
use smooth_core::config::{Island, Several, Tool, Tools};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::layout::Seat;
use smooth_core::removal::Remove;
use smooth_core::start::{StartPins, Tile};
use smooth_core::stash::StashKind;
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::toast::Click;
use smooth_core::{feeds, quickadd, rect, Rect};
use smooth_platform::{apps, audio, clipboard, desks, keys, media, net, notify, power, stats, taskbar, tray, util, vault, wallpaper, wins};
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_SHIFT;

/// Where an action was started.
#[derive(Clone, Copy)]
pub struct At {
    pub monitor: isize,
    pub slot: Slot,
    pub from: Rect,
    pub x: f32,
    pub y: f32,
}

/// Open an address, a file or a program, or what stands in for it. Takes a while, so call it on its own thread.
pub fn launch(tools: &Tools, target: &str) {
    vault::lend(target);
    if let Some((t, words)) = Tool::of(target, std::path::Path::new(target).is_dir()) {
        // One that is gone leaves the work to Windows again.
        if let Some(p) = tools.chosen(t).filter(|p| std::path::Path::new(p).is_file()) {
            util::run(p, &words, false);
            return;
        }
    }
    util::open(target);
}

/// Whether an entry of a menu is done at once, without a window or a panel that would want the keyboard.
fn brings_nothing(a: &Act) -> bool {
    matches!(
        a,
        Act::None
            | Act::Pin(_)
            | Act::Unpin(_)
            | Act::StartPin(..)
            | Act::ResetIcon(_)
            | Act::HideApp(_)
            | Act::CloseApp(_)
            | Act::EndTask(_)
            | Act::EndProcess(_)
            | Act::EndProgram(_)
            | Act::Set(_)
            | Act::Hush(..)
            | Act::EnableLiquidGlass
            | Act::ToggleGlassOptions
            | Act::ToggleAccentWheel
            | Act::AccentWheel
            | Act::Only(_)
            | Act::RestartExplorer
            | Act::CleanTemp
            | Act::RestartGraphics
            | Act::GetIpAddress
            | Act::RebuildIconCache
            | Act::FlushDns
            | Act::Keyboard(_)
            | Act::MailOpen
            | Act::MailOpenAccounts
            | Act::MailBack
            | Act::MailFilter(_)
            | Act::MailGoogleStart
            | Act::MailGoogleReopen
            | Act::MailConnect
            | Act::MailToggleCustom
            | Act::MailRemove(_)
            | Act::MailOpenMsg(_)
            | Act::MailMarkSeen(..)
            | Act::MailDeleteMsg(_)
            | Act::MailRefresh
            | Act::MailCompose
            | Act::MailReply(_)
            | Act::MailOpenDraft(_)
            | Act::MailSaveDraft
            | Act::MailDeleteDraft(_)
            | Act::MailSend
            | Act::HyperVSelect(_)
            | Act::HyperVConnect(_)
            | Act::HyperVManager
            | Act::HyperVAction(..)
            | Act::HyperVCreateToggle
            | Act::HyperVCreateSubmit
            | Act::HyperVCreateGen(_)
            | Act::HyperVCreateCpu(_)
            | Act::HyperVCreateRam(_)
            | Act::HyperVCreateDisk(_)
            | Act::HyperVCreateDyn
            | Act::HyperVCreateSwitch
            | Act::HyperVCreateIsoPick
            | Act::HyperVCreateIsoClear
            | Act::HyperVDelete(_)
            | Act::HyperVDeleteAsk(_)
            | Act::HyperVDeleteCancel
            | Act::HyperVToggleSnaps
            | Act::HyperVTogglePerf
            | Act::HyperVMove(..)
            | Act::HyperVInspect(_)
            | Act::HyperVCloseInspect
            | Act::HyperVRestore(..)
            | Act::HyperVRefresh
    )
}

impl App {
    /// Switch something of the network on or off. Answers from before that do not count.
    fn switch(&mut self, c: net::Cmd) {
        self.switched += 1;
        let _ = self.to.net.send(c);
    }
    pub fn run_dialog(&mut self) {
        self.close(false);
        util::thread("run", || {
            taskbar::run_dialog();
        });
    }
    pub fn show_desktop(&mut self) {
        self.close(false);
        if !taskbar::toggle_desktop() {
            self.say(tr("Show desktop"), tr("That did not work"));
        }
    }
    /// Does something with the virtual desktops, or says that Windows did not take it.
    fn at_desks(&mut self, done: impl FnOnce() -> bool) {
        self.close(false);
        if !self.run.hands_off && !done() {
            self.say(tr("Virtual desktops"), tr("That did not work"));
        }
    }
    /// So many desktops further, but not past the last or the first one.
    pub fn next_desk(&mut self, by: isize) {
        let now = self.st.desks.shown as isize;
        let to = (now + by).clamp(0, self.st.desks.all.len() as isize - 1);
        if to != now {
            self.at_desks(|| desks::go(to - now));
        }
    }
    pub fn act(&mut self, a: Act, at: At) {
        // Opening a cascading submenu keeps its parent menu open beside it.
        if at.slot == Slot::Menu {
            if let Some(sub) = crate::views::menu::submenu_of(&a) {
                let anchor = self.screen(at.monitor).and_then(|s| s.surface(Slot::Menu)).map_or(at.from, |p| rect(p.rect.x, at.from.y, p.rect.w, at.from.h));
                self.open_submenu(What::Menu(sub), at.monitor, anchor);
                return;
            }
        }
        // A menu is gone once something was chosen from it.
        let chosen = matches!(at.slot, Slot::Menu | Slot::Submenu);
        if chosen {
            self.close_menu();
        }
        let done = chosen && brings_nothing(&a);
        match a {
            Act::None | Act::Slide(_) => {}
            Act::Open(What::Menu(m)) => {
                let mut point = (at.x, at.y);
                // A menu of the bar has nothing to do with the panel that is open next to it.
                if let Slot::Bar(i) = at.slot {
                    if self.panel().is_some_and(|p| grows_from(&self.st, p) != Some(i)) {
                        let was = self.screen(at.monitor).and_then(|s| s.island(i));
                        // The keyboard goes back to the same window, only later.
                        let before = self.before;
                        self.close(false);
                        self.before = before;
                        if let Some((was, is)) = was.zip(self.screen(at.monitor).and_then(|s| s.resting_island(&self.st, i))) {
                            point = crate::layout::follow_island(self.st.cfg.bar.edge, point, was, is);
                        }
                    }
                }
                self.open_menu(What::Menu(m), at.monitor, point.0, point.1)
            }
            // It must not take the keyboard from whatever the screenshot is for.
            Act::Open(What::Shot) => self.open_soft(What::Shot, at.monitor, at.from),
            Act::Open(w) => {
                let from = matches!(w, What::Windows(_)).then_some(at.from);
                self.open(w, Some(at.monitor), from)
            }
            Act::Toggle(What::Start) if self.st.cfg.search.windows_start => {
                self.close(false);
                taskbar::open_start();
            }
            Act::Toggle(w) => {
                if self.is_open(&w, at.monitor) && !self.soft {
                    self.close(true)
                } else {
                    let from = (floats(&self.st, &w) || matches!(w, What::Widget(smooth_core::config::Island::Apps))).then_some(at.from);
                    self.open(w, Some(at.monitor), from)
                }
            }
            Act::Close => self.close(true),
            // The menu has the keyboard at the moment.
            Act::Keyboard(id) => self.type_with(if self.before != 0 { self.before } else { wins::foreground() }, id),
            Act::ToggleTouchKeyboard => {
                if self.panel() == Some(&What::TouchKeyboard) {
                    self.close(false);
                } else {
                    self.st.touch_kb.accents = None;
                    self.open_soft(What::TouchKeyboard, at.monitor, at.from);
                }
            }
            Act::KeyDrag => {}
            Act::KeyDismissAccents => {
                self.st.touch_kb.accents = None;
                self.dirty |= topic::KEYBOARD;
            }
            Act::KeyClips => {
                self.st.touch_kb.show_clips ^= true;
                self.st.touch_kb.accents = None;
                self.dirty |= topic::KEYBOARD;
            }
            Act::KeyPaste(text) => {
                keys::send_text(&text);
                self.st.touch_kb.show_clips = false;
                self.dirty |= topic::KEYBOARD;
            }
            Act::KeyAccent(ch) => {
                let ctrl = self.st.touch_kb.ctrl;
                keys::send_char(ch, ctrl, false);
                self.st.touch_kb.shift = self.st.touch_kb.shift.after_char();
                self.st.touch_kb.ctrl = false;
                self.st.touch_kb.accents = None;
                self.dirty |= topic::KEYBOARD;
            }
            Act::KeyTap(act) => {
                use smooth_core::touch_kb::{self, KeyAction as KA};
                self.st.touch_kb.flash = Some((act, Instant::now() + Duration::from_millis(115)));
                self.after(Tick::KeyFlash, 125);
                match act {
                    KA::Char(ch) => {
                        let out = touch_kb::apply_case(ch, self.st.touch_kb.shift.upper());
                        let ctrl = self.st.touch_kb.ctrl;
                        keys::send_char(out, ctrl, false);
                        self.st.touch_kb.shift = self.st.touch_kb.shift.after_char();
                        self.st.touch_kb.ctrl = false;
                        self.st.touch_kb.accents = None;
                    }
                    KA::Space => {
                        let ctrl = self.st.touch_kb.ctrl;
                        keys::send_vk(0x20, ctrl, false, false);
                        self.st.touch_kb.ctrl = false;
                    }
                    KA::Backspace => {
                        let ctrl = self.st.touch_kb.ctrl;
                        keys::send_vk(0x08, ctrl, false, false);
                        self.st.touch_kb.ctrl = false;
                        self.st.touch_kb.accents = None;
                    }
                    KA::Enter => {
                        let (ctrl, sh) = (self.st.touch_kb.ctrl, self.st.touch_kb.shift.upper());
                        keys::send_vk(0x0D, ctrl, false, sh);
                        self.st.touch_kb.ctrl = false;
                        self.st.touch_kb.shift = self.st.touch_kb.shift.after_char();
                        self.st.touch_kb.accents = None;
                    }
                    KA::Shift => {
                        self.st.touch_kb.shift = self.st.touch_kb.shift.tap();
                    }
                    KA::Layer(l) => {
                        self.st.touch_kb.layer = l;
                        self.st.touch_kb.accents = None;
                    }
                    KA::Globe => {
                        let next = crate::views::touch_kb::active_map(&self.st).next();
                        self.st.touch_kb.map = Some(next);
                        self.st.touch_kb.accents = None;
                    }
                    KA::Undo => {
                        keys::send_vk(0x5A, true, false, false);
                    }
                    KA::Ctrl => {
                        self.st.touch_kb.ctrl ^= true;
                    }
                    KA::Clips => {
                        self.st.touch_kb.show_clips ^= true;
                        self.st.touch_kb.accents = None;
                    }
                    KA::Close => {
                        self.st.touch_kb.accents = None;
                        self.st.touch_kb.show_clips = false;
                        self.close(false);
                    }
                }
                self.dirty |= topic::KEYBOARD;
            }

            Act::App(id) if at.slot == Slot::Bar(Island::Apps) && self.st.cfg.bar.several == Several::Show && self.windows_of(&id, at.monitor).len() > 1 => {
                let w = What::Windows(id);
                // Those that pointing has brought stay with the first click.
                if self.is_open(&w, at.monitor) && !self.soft {
                    self.close(true)
                } else {
                    self.open(w, Some(at.monitor), Some(at.from))
                }
            }
            Act::App(id) => self.app(&id, at.monitor),
            Act::Seek(to) => {
                if let Some(t) = self.st.track.as_mut().filter(|t| t.can_seek) {
                    (t.position, t.at) = (to, Instant::now());
                    let _ = self.to.media.send(media::Cmd::Seek(to));
                    self.dirty |= topic::MEDIA;
                }
            }
            Act::Playing(id) => {
                let own: Vec<(isize, &str)> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| (w.hwnd, w.title.as_str())).collect();
                let song = self.st.track.as_ref().map_or("", |t| &t.title);
                self.bring(&id, smooth_core::tasks::playing(song, &own, self.st.active));
            }
            Act::One(id, w) => self.turn_to(&self.st.icon_of(&id, w), &[w]),
            Act::Windows(id) => self.open(What::Windows(id), Some(at.monitor), Some(at.from)),
            Act::Launch(id) => self.launch(id, false),
            Act::Admin(id) => self.launch(id, true),
            Act::Jump(exe, args) => {
                self.expect();
                self.close(false);
                util::thread("launch", move || {
                    util::run(&exe, &args, false);
                });
            }
            Act::Document(id, file) => self.open_files(id, vec![file]),
            Act::NewWindow(id) => self.launch(id, false),
            Act::Pin(id) => {
                let mut v = self.st.pins().to_vec();
                if !v.contains(&id) {
                    v.push(id.clone());
                }
                let profile = self.st.profile(&id).cloned();
                self.set(|c| {
                    c.bar.pins = Some(v);
                    c.bar.hidden_apps.retain(|h| *h != id);
                    c.bar.profiles.extend(profile.map(|p| (id, p)));
                });
            }
            Act::Unpin(id) => {
                let mut v = self.st.pins().to_vec();
                v.retain(|p| *p != id);
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::StartPin(id, on) => {
                self.arrange(|p| p.set_pin(&id, on));
            }
            Act::StartTile(Tile::App(id)) => self.launch(id, false),
            Act::StartTile(Tile::Folder(id)) => self.show_folder(Some(id)),
            Act::EditFolder(id) => {
                self.show_folder(Some(id));
                let Some(f) = self.st.start_folder() else { return };
                let mut name = TextBox::new(&f.name);
                name.select_all();
                self.st.drafts.insert(Field::FolderName, name);
                self.set_field(Some(Field::FolderName));
            }
            Act::TakePins => jobs::start_pins(&self.link),
            Act::AppFolder(name) => {
                if !self.st.open_folders.remove(&name) {
                    self.st.open_folders.insert(name);
                }
                self.dirty |= topic::VIEW;
            }
            Act::Letter(l) => self.go_to_letter(at.monitor, l, false),
            Act::Ungroup(id) => self.arrange(|p| p.ungroup(id)),
            Act::Group(app, with) => self.arrange(|p| {
                p.group(&Tile::App(app), &with, tr("New folder"));
            }),
            Act::MoveOut(id, app) => self.arrange(|p| {
                p.move_out(id, &app);
            }),
            Act::Uninstall(id) => {
                self.expect();
                self.close(false);
                if let Some(a) = self.st.app(&id).cloned() {
                    if matches!(a.remove, Remove::Package(_)) {
                        self.say(&tr("Uninstalling {}").replace("{}", &a.name), "");
                    }
                    jobs::uninstall(&self.link, a);
                }
            }
            Act::HideApp(id) => {
                let profile = self.st.profile(&id).cloned();
                self.set(|c| {
                    c.bar.hidden_apps.push(id.clone());
                    c.bar.profiles.extend(profile.map(|p| (id, p)));
                });
            }
            Act::ChooseIcon(id) => {
                self.close(false);
                jobs::choose_icon(&self.link, id);
            }
            Act::ResetIcon(id) => self.set(|c| {
                c.bar.icons.remove(&id);
            }),
            Act::CloseApp(id) => {
                for h in self.windows_of(&id, at.monitor) {
                    wins::close(h);
                }
            }
            Act::EndTask(id) => {
                let mut pids: Vec<u32> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.pid).collect();
                pids.sort_unstable();
                pids.dedup();
                let failed = pids.into_iter().filter(|p| !wins::end_task(*p)).count();
                if failed > 0 {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&id));
                }
            }
            Act::EndProcess(pid) => {
                if !wins::end_task(pid) {
                    self.say(tr("Windows did not allow it"), "");
                }
            }
            Act::EndProgram(p) => {
                if !stats::end(&p) {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&p.exe));
                }
                self.later(Tick::Stats, 200);
            }
            Act::Window(h) => {
                self.close(false);
                wins::activate(h);
            }
            Act::ShowDesktop => self.show_desktop(),
            Act::Desktop(n) if n == self.st.desks.shown => self.at_desks(desks::task_view),
            Act::Desktop(n) => self.next_desk(n as isize - self.st.desks.shown as isize),
            Act::NewDesktop => self.at_desks(desks::add),
            Act::CloseDesktop => self.at_desks(desks::close),
            Act::TaskView => self.at_desks(desks::task_view),
            Act::EmptyRecycleBin => {
                self.expect();
                self.close(false);
                util::thread("empty bin", util::empty_recycle_bin);
            }
            Act::Hush(id, flash) => {
                if self.st.toast.as_ref().is_some_and(|t| self.st.sender(&t.note) == id) {
                    self.st.toast = None;
                    self.dirty |= topic::NOTES;
                }
                self.set(|c| {
                    let list = if flash { &mut c.alerts.no_flash } else { &mut c.alerts.muted };
                    if list.contains(&id) {
                        list.retain(|x| *x != id);
                    } else {
                        list.push(id);
                    }
                });
            }
            Act::Eject(n) => {
                if let Some(d) = self.st.drives.iter().find(|d| d.number == n && !self.st.ejecting.contains(&n)).cloned() {
                    self.st.ejecting.push(n);
                    self.dirty |= topic::POWER;
                    jobs::eject(&self.link, d);
                }
            }
            Act::CloseWindow(h) => self.close_window(h),

            Act::Media(c) => {
                if c == media::Cmd::Toggle {
                    // Do not wait for the player to answer.
                    if let Some(t) = &mut self.st.track {
                        (t.position, t.at, t.playing) = (t.now(), Instant::now(), !t.playing);
                        if let Some(k) = &mut self.st.keys {
                            k.hold = true;
                        }
                        self.dirty |= topic::MEDIA;
                    }
                }
                let _ = self.to.media.send(c);
            }
            Act::Timer(s) => self.timer(Timer::new(s, false)),
            Act::Focus => self.timer(Timer::new(self.st.cfg.home.focus_minutes * 60, true)),
            Act::Stopwatch => self.timer(Timer::up(Duration::ZERO)),
            Act::TimerPause => {
                if let Some(t) = &mut self.st.timer {
                    if t.paused.is_some() {
                        t.go_on();
                    } else {
                        t.paused = Some(t.left());
                    }
                }
                self.timer_changed();
            }
            Act::TimerStop => {
                self.st.timer = None;
                self.timer_changed();
            }

            Act::Join(link) => {
                if self.st.toast.as_ref().is_some_and(|t| matches!(t.to, To::Event(_))) {
                    self.dismiss(0);
                }
                self.act(Act::Url(link), at);
            }
            Act::Snooze => {
                if let Some(Toast { to: To::Timer(focus), .. }) = self.st.toast {
                    self.dismiss(0);
                    self.timer(Timer::new(5 * 60, focus));
                }
            }
            Act::Tab(t) => {
                self.set_field(None);
                self.st.tab = t;
                if self.screen(at.monitor).is_some_and(|s| crate::views::crowded_out(&self.st, s.ctx)) {
                    self.st.month = false;
                }
                self.dirty |= topic::VIEW;
            }
            Act::Only(key) => {
                self.st.only = key;
                self.dirty |= topic::VIEW;
            }
            Act::Paste(id) => self.paste(id),
            Act::StashCopy(id) => self.copy_item(id),
            Act::Words(path) => {
                self.close(true);
                jobs::words(&self.link, path);
            }
            Act::Peek => self.peek(),
            Act::Sort(s) => self.sort_clips(s),
            Act::Edit(p) => self.draw_on(p),
            Act::StashPin(id) => {
                if let Some(i) = self.st.stash.items.iter_mut().find(|i| i.id == id) {
                    i.pinned ^= true;
                }
                self.forget_pictures(vec![]);
            }
            Act::StashDelete(id) => {
                let gone = self.st.stash.remove(id);
                self.forget_pictures(gone);
            }
            Act::StashClear => {
                let gone = self.st.stash.clear();
                self.forget_pictures(gone);
            }
            Act::TodoDone(i) => {
                if let Some(t) = self.st.todos.get_mut(i) {
                    t.done ^= true;
                }
                self.todos_changed();
            }
            Act::TodoDelete(i) => {
                if i < self.st.todos.len() {
                    self.st.todos.remove(i);
                }
                self.todos_changed();
            }
            Act::Agent(id) => {
                if self.st.toast.as_ref().is_some_and(|t| t.to == To::Thread(id.clone())) {
                    self.st.toast = None;
                    self.dirty |= topic::NOTES;
                }
                let session = self.st.agents.iter().flatten().find(|a| a.id == id && a.by != Maker::T3);
                let shows = self.st.app_by(Maker::OpenCode).filter(|_| session.is_some_and(|a| a.by == Maker::OpenCode));
                if let Some(app) = shows {
                    self.act(Act::Url(smooth_platform::opencode::link(&app.name, &id)), at);
                } else if let Some(a) = session {
                    let (window, title) = (self.st.window(a).map(|w| w.hwnd), a.title.clone());
                    match window {
                        Some(h) => self.act(Act::Window(h), at),
                        None => self.say(tr("Its window was not found"), &title),
                    }
                } else if let Some(link) = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::link(&r, &id)) {
                    self.act(Act::Url(link), at);
                }
            }
            Act::NoteOpen(id) => {
                let note = self.st.note(id).cloned();
                // After a while of focus: to the break that has begun, and to what came in the meantime.
                let home = self.st.toast.as_ref().is_some_and(|t| t.note.id == id && t.to == To::Timer(true));
                self.dismiss(id);
                match note {
                    _ if home => self.open(What::Home, Some(at.monitor), None),
                    Some(notify::Note { click: Some(Click::Open(l)), .. }) => self.act(Act::Url(l), at),
                    Some(notify::Note { click: Some(c @ Click::Tell(_)), aumid, app, .. }) if !aumid.is_empty() => self.hand_over(aumid, &app, c),
                    Some(n) if n.tray.as_ref().is_some_and(tray::balloon_clicked) => {
                        // Not every program listens. Then its window has to do.
                        let front = wins::foreground();
                        let there = n.tray.as_ref().is_some_and(|i| tray::owner_pid(i) == tray::window_pid(front));
                        if !n.aumid.is_empty() && !there {
                            self.unanswered = Some((self.st.sender(&n), front));
                            self.later(Tick::Answer, 1000);
                        }
                    }
                    Some(notify::Note { click: Some(c), aumid, app, .. }) if !aumid.is_empty() => self.hand_over(aumid, &app, c),
                    Some(n) if !n.aumid.is_empty() => self.show(&self.st.sender(&n)),
                    _ => {}
                }
            }
            Act::NoteDismiss(id) => self.dismiss(id),
            Act::NotesDismiss(ids) => ids.into_iter().for_each(|id| self.dismiss(id)),
            Act::Unfold(from) => {
                self.st.unfolded = Some(from).filter(|f| self.st.unfolded.as_ref() != Some(f));
                self.dirty |= topic::NOTES;
            }
            Act::NotesClear => {
                self.to.notes(notify::Cmd::Clear);
                self.st.notes.clear();
                self.st.toast = None;
                self.dirty |= topic::NOTES;
            }
            Act::CopyCode => {
                if let Some(c) = self.st.code.clone() {
                    if self.copy_code(&c.digits) {
                        self.st.code = Some(Code { copied: true, until: Instant::now() + Duration::from_millis(1800), ..c });
                        self.dirty |= topic::PILL;
                    }
                }
            }

            Act::Day(d) => {
                self.st.day = d;
                self.dirty |= topic::VIEW;
            }
            Act::Forecast(n) => {
                self.st.forecast = n;
                self.dirty |= topic::VIEW;
            }
            Act::Month => {
                // The one for a to-do may have to leave.
                self.set_field(None);
                self.st.month ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::EventDelete(i) => {
                if i < self.st.own.len() {
                    self.st.own.remove(i);
                }
                self.events_changed();
            }
            Act::Field(f) => self.set_field(Some(f)),
            Act::Submit(f) => self.submit(f),
            Act::Result(i) => {
                if let Some(h) = self.st.results.get(i).cloned() {
                    self.chose(&h);
                    self.act(h.act, at);
                }
            }

            Act::Session(s) => {
                // As in Windows, Shift with Restart leads to the recovery options.
                let shift = win::held(VK_SHIFT);
                self.close(false);
                self.save_now();
                match s {
                    Session::Lock => util::session::lock(),
                    Session::Sleep => util::session::sleep(),
                    Session::Hibernate => util::session::hibernate(),
                    Session::SignOut => util::session::sign_out(),
                    Session::Restart => util::session::restart(shift),
                    Session::ShutDown => util::session::shut_down(),
                }
            }

            Act::Wifi(on) => {
                self.st.net.wifi = Some(on);
                self.switch(net::Cmd::WifiPower(on));
                if on {
                    self.after(Tick::Rescan, 0);
                }
                self.dirty |= topic::NET;
            }
            Act::RefreshWifi => self.after(Tick::Rescan, 0),
            Act::Airplane(on) => {
                self.st.net.airplane = Some(on);
                if on {
                    for x in [&mut self.st.net.wifi, &mut self.st.net.bluetooth] {
                        *x = x.map(|_| false);
                    }
                }
                self.switch(net::Cmd::Airplane(on));
                self.dirty |= topic::NET;
            }
            Act::Hotspot(on) => {
                self.st.net.hotspot = Some(on);
                self.switch(net::Cmd::Hotspot(on));
                self.dirty |= topic::NET;
            }
            Act::Vpn(name, on) => {
                let _ = self.to.net.send(net::Cmd::Vpn(name, on));
            }
            Act::Night(on) => {
                self.st.night = Some(on);
                // Windows may miss one of two changes made at the same time.
                self.later(Tick::Night, 150);
                self.dirty |= topic::POWER;
            }
            Act::AllDark(on) => {
                self.st.all_dark = on;
                util::thread("dark mode", move || util::set_all_dark(on));
                self.dirty |= topic::POWER;
            }
            Act::Bluetooth(on) => {
                self.st.net.bluetooth = Some(on);
                self.switch(net::Cmd::BluetoothPower(on));
                self.dirty |= topic::NET;
            }
            Act::Device(id, connect) => {
                let _ = self.to.net.send(net::Cmd::Ask(id, connect));
            }
            Act::Connect(ssid, ask) => {
                (self.st.wifi_open, self.st.wifi_forget, self.st.wifi_show) = (None, None, false);
                if ask {
                    self.st.drafts.insert(Field::WifiPassword, TextBox::default());
                    self.st.wifi_ask = Some(ssid);
                    self.set_field(Some(Field::WifiPassword));
                    self.dirty |= topic::VIEW;
                } else {
                    self.st.wifi_ask = None;
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, None));
                }
            }
            Act::Network(ssid) => {
                let open = (self.st.wifi_open.as_ref() != Some(&ssid)).then_some(ssid);
                self.set_field(None);
                self.forget_password();
                self.st.wifi_open = open;
                self.dirty |= topic::VIEW;
            }
            Act::Disconnect => {
                self.st.wifi_open = None;
                self.dirty |= topic::VIEW;
                let _ = self.to.net.send(net::Cmd::Disconnect);
            }
            Act::ShowPassword => {
                self.st.wifi_show ^= true;
                self.dirty |= topic::VIEW | topic::EDIT;
            }
            Act::AskForget(ssid) => {
                self.st.wifi_forget = ssid;
                self.dirty |= topic::VIEW;
            }
            Act::Forget(ssid) => {
                (self.st.wifi_open, self.st.wifi_forget) = (None, None);
                self.dirty |= topic::VIEW;
                let _ = self.to.net.send(net::Cmd::Forget(ssid));
            }
            Act::Output(id) => {
                self.st.sound.device.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::Device(id));
                self.dirty |= topic::SOUND;
            }
            Act::Mixer => {
                self.st.mixer ^= true;
                self.dirty |= topic::SOUND;
            }
            Act::Mute => {
                self.st.sound.muted ^= true;
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.dirty |= topic::SOUND;
            }
            // Shown only once it is true: somebody relies on not being heard.
            Act::Quiet(on) => {
                let _ = self.to.audio.send(audio::Cmd::MuteMicrophones(on));
            }
            Act::MuteApp(exe, on) => {
                for s in self.st.sound.sessions.iter_mut().filter(|s| s.exe == exe) {
                    s.muted = on;
                }
                let _ = self.to.audio.send(audio::Cmd::SessionMute(exe, on));
                self.dirty |= topic::SOUND;
            }
            Act::Mode(m) => {
                self.st.mode = Some(m);
                let _ = self.to.power.send(power::Pick::Mode(m));
                self.dirty |= topic::POWER;
            }
            Act::Plan(id) => {
                self.st.plans.iter_mut().for_each(|p| p.active = p.id == id);
                let _ = self.to.power.send(power::Pick::Plan(id));
                self.dirty |= topic::POWER;
            }

            Act::Tray(i) => {
                let again = self.tray_click.take().is_some_and(|(k, t)| k == i && t.elapsed() < tray::double_click_time());
                if again {
                    self.cancel(Tick::TrayClick);
                } else {
                    self.tray_click = Some((i, Instant::now()));
                    self.later(Tick::TrayClick, tray::double_click_time().as_millis() as u64);
                }
                self.tray_icon(i, at, if again { tray::Click::Double } else { tray::Click::Left });
            }
            Act::TrayMenu(i) => {
                self.tray_click = None;
                self.cancel(Tick::TrayClick);
                self.tray_icon(i, at, tray::Click::Right);
            }

            Act::Wallpaper(p) => {
                if smooth_core::wallpaper_engine::is_project(&p) && smooth_platform::wallpaper_engine::is_elevated_mismatch() {
                    self.say(tr("Wallpaper Engine runs as administrator"), tr("Run Smooth as administrator or lower Wallpaper Engine priority"));
                    return;
                }
                let single = self.screens.len() <= 1;
                if single {
                    self.st.wall_active.clear();
                }
                self.st.mark_wall_used(&p);
                self.dirty |= topic::WALL;
                let (x, y) = self.screen(at.monitor).map_or((0, 0), |s| (s.m.x + s.m.w / 2, s.m.y + s.m.h / 2));
                let idx = (!single).then(|| self.screens.iter().position(|s| s.m.id == at.monitor).map(|i| i as u32)).flatten();
                util::thread("set wallpaper", move || {
                    wallpaper::set_on(&p, x, y, idx);
                });
                jobs::wallpapers(&self.link, self.st.cfg.bar.wallpaper_engine);
            }
            Act::WallTab(t) => {
                self.st.wall_tab = t;
                self.dirty |= topic::WALL;
            }
            Act::WallEngine(cmd) => match cmd {
                WallCmd::Pause => {
                    self.st.wall_paused = true;
                    self.dirty |= topic::WALL;
                    util::thread("we pause", || {
                        smooth_platform::wallpaper_engine::control("pause");
                    });
                }
                WallCmd::Play => {
                    self.st.wall_paused = false;
                    self.dirty |= topic::WALL;
                    util::thread("we play", || {
                        smooth_platform::wallpaper_engine::control("play");
                    });
                }
                WallCmd::Open => {
                    self.expect();
                    self.close(false);
                    util::thread("we open", || {
                        smooth_platform::wallpaper_engine::open_ui();
                    });
                }
            },
            Act::ScreenDay(d) => {
                self.st.screen_day = d.clamp(-59, 0);
                self.dirty |= topic::VIEW | topic::SCREEN;
            }
            Act::RunDialog => self.run_dialog(),
            Act::Terminal(admin) => {
                self.expect();
                self.close(false);
                util::thread("terminal", move || {
                    // Where Windows has no terminal of its own, there is PowerShell.
                    let own = std::env::var("LOCALAPPDATA").map(|d| d + r"\Microsoft\WindowsApps\wt.exe").ok().filter(|p| std::fs::symlink_metadata(p).is_ok());
                    util::run(&own.unwrap_or_else(|| util::system(r"WindowsPowerShell\v1.0\powershell.exe")), "", admin);
                });
            }
            Act::Url(u) => {
                self.expect();
                self.close(false);
                let shot = u.starts_with("ms-screenclip:");
                let tools = self.st.cfg.tools.clone();
                util::thread("open", move || {
                    if shot {
                        // Our own panel should not be in the picture.
                        std::thread::sleep(Duration::from_millis(350));
                    }
                    launch(&tools, &u);
                });
            }
            Act::Unlist(p) => {
                self.st.recent.retain(|r| !r.1.eq_ignore_ascii_case(&p));
                self.dirty |= topic::SEARCH;
                jobs::forget_recent(&self.link, p);
            }
            Act::Reveal(p) => {
                self.expect();
                self.close(false);
                let tools = self.st.cfg.tools.clone();
                // How to select a file is different in every program, so another one shows the folder.
                util::thread("open", move || {
                    vault::lend(&p);
                    match std::path::Path::new(&p).parent().and_then(|d| d.to_str()) {
                        Some(d) if tools.chosen(Tool::Files).is_some() => launch(&tools, d),
                        _ => util::reveal(&p),
                    }
                });
            }
            Act::Copy(t) => {
                if self.copy(&t) {
                    self.close(true);
                    self.say(tr("Copied"), &t);
                }
            }
            Act::Town(t) => {
                self.st.drafts.insert(Field::Town, TextBox::default());
                self.set_field(None);
                self.set(|c| c.weather.town = Some(t));
            }
            Act::Here => jobs::here(&self.link),
            Act::Set(f) => self.set(|c| f(c)),
            Act::EnableLiquidGlass => {
                self.close(false);
                self.set(|c| c.look.material = smooth_core::config::Material::Glass);
            }
            Act::ToggleGlassOptions => {
                self.st.glass_options = !self.st.glass_options;
                self.dirty |= topic::VIEW;
            }
            Act::ToggleAccentWheel => {
                self.st.accent_open = !self.st.accent_open;
                self.dirty |= topic::VIEW;
            }
            Act::AccentWheel => {}
            Act::CleanMemory => {
                if !self.st.cleaning_memory {
                    self.st.cleaning_memory = true;
                    self.dirty |= topic::STATS;
                    jobs::clean_memory(&self.link);
                }
            }
            Act::OpenSoundSettings => {
                self.expect();
                self.close(false);
                util::thread("open-sound", smooth_platform::notify::open_sound_settings);
            }
            Act::Steam => {
                let own = |w: &&wins::Win| w.title == "Steam" && ["\\steamwebhelper.exe", "\\steam.exe"].iter().any(|e| w.exe.to_lowercase().ends_with(e));
                let window = self.st.wins.iter().find(own).map(|w| w.hwnd);
                match window {
                    Some(h) => {
                        self.close(false);
                        wins::activate(h);
                    }
                    None => {
                        self.expect();
                        self.close(false);
                    }
                }
                util::thread("open", || {
                    util::open("steam://open/downloads");
                });
            }
            Act::Autostart(on) => {
                if let Err(e) = crate::install::set_autostart(on) {
                    self.say(tr("That did not work"), &e.message());
                }
                self.st.autostart = crate::install::autostart();
                self.dirty |= topic::VIEW;
            }
            Act::Install => {
                if let Err(e) = crate::install::begin() {
                    self.say(tr("That did not work"), &e.message());
                }
            }
            Act::ChooseTool(t) => {
                self.close(false);
                jobs::choose_tool(&self.link, t);
            }
            Act::KeepSettings => {
                self.close(false);
                jobs::keep_settings(&self.link, self.st.cfg.clone());
            }
            Act::LoadSettings => {
                self.close(false);
                jobs::load_settings(&self.link);
            }
            Act::Claude(to) => {
                let done = if to == Claude::Code { crate::install::claude_setup() } else { crate::install::claude_undo() };
                match &done {
                    Ok(()) if to == Claude::Code => self.say("Claude Code", tr("Connected. The limits appear after its next answer.")),
                    Ok(()) => {}
                    Err(e) => self.say(tr("That did not work"), e),
                }
                if done.is_ok() || to == Claude::Off {
                    self.set(|c| {
                        c.ai.claude = to != Claude::Off;
                        // Off is off: nothing is started either.
                        c.ai.ask_claude &= c.ai.claude;
                    });
                }
                self.after(Tick::Limits, 0);
                self.st.claude_ready = crate::install::claude_ready();
                self.dirty |= topic::VIEW | topic::LIMITS;
            }
            Act::LookForUpdate => self.look_for_update(),
            Act::Update => {
                if let (Some(r), false) = (self.st.update.newer().cloned(), self.st.update.busy()) {
                    self.st.update.stage = Stage::Fetching(0.0);
                    self.dirty |= topic::UPDATE;
                    crate::update::fetch(&self.link, r, self.run.trial);
                }
            }
            Act::ColorPicker => {
                self.close(false);
                crate::pick::colour(&self.link);
            }
            Act::Quit => self.quit(),
            Act::RestartExplorer => util::thread("explorer", smooth_platform::sys_utils::restart_explorer),
            Act::CleanTemp => jobs::clean_temp(&self.link),
            Act::RestartGraphics => jobs::restart_graphics(&self.link),
            Act::GetIpAddress => jobs::get_ip_address(&self.link),
            Act::RebuildIconCache => jobs::rebuild_icon_cache(&self.link),
            Act::FlushDns => jobs::flush_dns(&self.link),
            Act::HyperVSelect(name) => {
                self.st.hyperv.selected = Some(name);
                self.st.hyperv.disks = None;
                self.st.hyperv.creating = false;
                self.st.hyperv.deleting = None;
                self.dirty |= topic::HYPERV | topic::VIEW;
            }
            Act::HyperVConnect(name) => {
                let link = self.link.clone();
                util::thread("hyperv-connect", move || {
                    if let Err(e) = smooth_platform::hyperv::connect(&name) {
                        link.send(jobs::Msg::HyperVDone(Err(e)));
                    }
                });
            }
            Act::HyperVManager => {
                util::thread("hyperv-mgr", smooth_platform::hyperv::open_manager);
            }
            Act::HyperVAction(cmd, name) => {
                self.st.hyperv.busy = Some(name.clone());
                self.dirty |= topic::HYPERV | topic::VIEW;
                jobs::hyperv_action(&self.link, cmd, name);
            }
            Act::HyperVCreateToggle => {
                self.st.hyperv.creating = !self.st.hyperv.creating;
                self.st.hyperv.deleting = None;
                self.st.hyperv.disks = None;
                if self.st.hyperv.creating {
                    self.st.hyperv.create_opts = smooth_platform::hyperv::CreateOptions::default();
                    if let Some(first) = self.st.hyperv.status.switches.first() {
                        self.st.hyperv.create_opts.switch = first.clone();
                    }
                    self.st.drafts.insert(Field::HyperVName, TextBox::default());
                    self.set_field(Some(Field::HyperVName));
                } else if self.st.field == Some(Field::HyperVName) {
                    self.set_field(None);
                }
                self.dirty |= topic::HYPERV | topic::VIEW | topic::EDIT;
            }
            Act::HyperVCreateSubmit => {
                self.submit(Field::HyperVName);
            }
            Act::HyperVCreateGen(g) => {
                self.st.hyperv.create_opts.generation = if g == 1 { 1 } else { 2 };
                self.dirty |= topic::HYPERV | topic::VIEW;
            }
            Act::HyperVCreateCpu(delta) => {
                const STEPS: &[u32] = &[1, 2, 4, 6, 8, 12, 16];
                let cur = self.st.hyperv.create_opts.cpu_count;
                let idx = STEPS.iter().position(|&v| v >= cur).unwrap_or(1) as i32;
                let next = (idx + delta).clamp(0, STEPS.len() as i32 - 1) as usize;
                self.st.hyperv.create_opts.cpu_count = STEPS[next];
                self.dirty |= topic::HYPERV | topic::VIEW;
            }
            Act::HyperVCreateRam(delta) => {
                const STEPS: &[u64] = &[1024, 2048, 4096, 6144, 8192, 12288, 16384, 32768];
                let cur = self.st.hyperv.create_opts.ram_mb;
                let idx = STEPS.iter().position(|&v| v >= cur).unwrap_or(1) as i32;
                let next = (idx + delta).clamp(0, STEPS.len() as i32 - 1) as usize;
                self.st.hyperv.create_opts.ram_mb = STEPS[next];
                self.dirty |= topic::HYPERV | topic::VIEW;
            }
            Act::HyperVCreateDisk(delta) => {
                const STEPS: &[u64] = &[20, 40, 64, 80, 128, 256, 512];
                let cur = self.st.hyperv.create_opts.disk_gb;
                let idx = STEPS.iter().position(|&v| v >= cur).unwrap_or(0) as i32;
                let next = (idx + delta).clamp(0, STEPS.len() as i32 - 1) as usize;
                self.st.hyperv.create_opts.disk_gb = STEPS[next];
                self.dirty |= topic::HYPERV | topic::VIEW;
            }
            Act::HyperVCreateDyn => {
                self.st.hyperv.create_opts.dynamic_mem = !self.st.hyperv.create_opts.dynamic_mem;
                self.dirty |= topic::HYPERV | topic::VIEW;
            }
            Act::HyperVCreateSwitch => {
                let mut list = self.st.hyperv.status.switches.clone();
                if list.is_empty() {
                    list.push("Default Switch".into());
                }
                list.push("None".into());
                let cur = &self.st.hyperv.create_opts.switch;
                let idx = list.iter().position(|s| s == cur).map_or(0, |i| (i + 1) % list.len());
                self.st.hyperv.create_opts.switch = list[idx].clone();
                self.dirty |= topic::HYPERV | topic::VIEW;
            }
            Act::HyperVCreateIsoPick => {
                jobs::hyperv_pick_iso(&self.link);
            }
            Act::HyperVCreateIsoClear => {
                self.st.hyperv.create_opts.iso_path.clear();
                self.dirty |= topic::HYPERV | topic::VIEW;
            }
            Act::HyperVDelete(name) => {
                let typed = self.st.draft(Field::HyperVDeleteName).trim().to_string();
                if self.st.hyperv.deleting.as_deref() == Some(name.as_str()) && typed != name {
                    self.say(tr("Hyper-V"), tr("Type the exact VM name to delete."));
                    return;
                }
                self.st.hyperv.busy = Some(name.clone());
                self.st.hyperv.disks = None;
                self.st.drafts.remove(&Field::HyperVDeleteName);
                self.set_field(None);
                self.dirty |= topic::HYPERV | topic::VIEW | topic::EDIT;
                jobs::hyperv_delete(&self.link, name);
            }
            Act::HyperVDeleteAsk(name) => {
                self.st.hyperv.creating = false;
                self.st.hyperv.disks = None;
                self.st.hyperv.selected = Some(name.clone());
                self.st.hyperv.deleting = Some(name);
                self.st.drafts.insert(Field::HyperVDeleteName, TextBox::default());
                if self.panel() != Some(&What::Widget(Island::HyperV)) {
                    self.open(What::Widget(Island::HyperV), None, None);
                }
                self.set_field(Some(Field::HyperVDeleteName));
                self.dirty |= topic::HYPERV | topic::VIEW | topic::EDIT;
            }
            Act::HyperVDeleteCancel => {
                self.st.hyperv.deleting = None;
                self.st.drafts.remove(&Field::HyperVDeleteName);
                if self.st.field == Some(Field::HyperVDeleteName) {
                    self.set_field(None);
                }
                self.dirty |= topic::HYPERV | topic::VIEW | topic::EDIT;
            }
            Act::HyperVToggleSnaps => {
                self.st.hyperv.snaps_open = !self.st.hyperv.snaps_open;
                self.dirty |= topic::HYPERV | topic::VIEW;
            }
            Act::HyperVTogglePerf => {
                self.st.hyperv.perf_open = !self.st.hyperv.perf_open;
                self.dirty |= topic::HYPERV | topic::VIEW;
            }
            Act::HyperVMove(name, delta) => {
                let mut order: Vec<String> = self.st.hyperv.ordered_vms().into_iter().map(|v| v.name.clone()).collect();
                if let Some(pos) = order.iter().position(|n| *n == name) {
                    let target = (pos as i32 + delta).clamp(0, order.len() as i32 - 1) as usize;
                    if target != pos {
                        let item = order.remove(pos);
                        order.insert(target, item);
                        self.st.hyperv.order = order;
                        self.dirty |= topic::HYPERV | topic::VIEW;
                    }
                }
            }
            Act::HyperVInspect(name) => {
                self.st.hyperv.creating = false;
                self.st.hyperv.disks = None;
                if self.panel() != Some(&What::Widget(Island::HyperV)) {
                    self.st.hyperv.selected = Some(name.clone());
                    self.open(What::Widget(Island::HyperV), None, None);
                }
                self.dirty |= topic::HYPERV | topic::VIEW;
                jobs::hyperv_inspect(&self.link, name);
            }
            Act::HyperVCloseInspect => {
                self.st.hyperv.disks = None;
                self.dirty |= topic::HYPERV | topic::VIEW;
            }
            Act::HyperVRestore(vm, snap) => {
                self.st.hyperv.busy = Some(vm.clone());
                self.dirty |= topic::HYPERV | topic::VIEW;
                jobs::hyperv_restore(&self.link, vm, snap);
            }
            Act::HyperVRefresh => {
                jobs::hyperv_list(&self.link);
            }
            Act::MailOpen => {
                self.st.mail.error = None;
                self.st.mail.body = None;
                self.st.mail.screen = MailScreen::Inbox;
                self.st.mail.origin = match self.panel() {
                    Some(What::Quick(_)) => MailOrigin::Quick,
                    Some(What::Calendar) => MailOrigin::Calendar,
                    _ => MailOrigin::Home,
                };
                let (monitor, from) = self
                    .shown
                    .panel
                    .as_ref()
                    .map(|p| (Some(p.monitor), Some(p.from)))
                    .unwrap_or((None, None));
                self.open(What::Mail, monitor, from);
                if !self.st.mail.accounts.is_empty() {
                    self.st.mail.syncing = true;
                    jobs::mail_sync(&self.link, self.st.mail.accounts.clone());
                }
                self.dirty |= topic::MAIL | topic::VIEW;
            }
            Act::MailOpenAccounts => {
                self.st.mail.error = None;
                self.st.mail.google_opened = false;
                self.st.mail.app_pw_chars = 0;
                self.st.mail.screen = MailScreen::Accounts;
                self.set_field(Some(Field::MailEmail));
                self.dirty |= topic::MAIL | topic::VIEW | topic::EDIT;
            }
            Act::MailBack => {
                self.st.mail.error = None;
                match self.st.mail.screen.clone() {
                    MailScreen::Message(_) | MailScreen::Accounts => {
                        self.st.mail.body = None;
                        self.st.mail.screen = MailScreen::Inbox;
                        self.set_field(None);
                    }
                    MailScreen::GmailSteps(_) => {
                        self.st.mail.screen = MailScreen::Accounts;
                        self.set_field(Some(Field::MailEmail));
                    }
                    MailScreen::Compose { reply_to_id, .. } => {
                        self.st.mail.screen = match reply_to_id {
                            Some(id) if self.st.mail.message(&id).is_some() => MailScreen::Message(id),
                            _ => MailScreen::Inbox,
                        };
                        self.set_field(None);
                    }
                    MailScreen::Inbox => {
                        let (monitor, from) = self
                            .shown
                            .panel
                            .as_ref()
                            .map(|p| (Some(p.monitor), Some(p.from)))
                            .unwrap_or((None, None));
                        let back = match self.st.mail.origin {
                            MailOrigin::Quick => What::Quick(Quick::Main),
                            MailOrigin::Calendar => What::Calendar,
                            MailOrigin::Home => What::Home,
                        };
                        self.open(back, monitor, from);
                        return;
                    }
                }
                self.dirty |= topic::MAIL | topic::VIEW | topic::EDIT;
            }
            Act::MailFilter(f) => {
                self.st.mail.filter = f;
                self.dirty |= topic::MAIL | topic::VIEW;
            }
            Act::MailGoogleStart => {
                let raw = self.st.draft(Field::MailEmail).trim().to_ascii_lowercase();
                let email = if raw.contains('@') { raw } else { "your Gmail account".into() };
                self.st.mail.error = None;
                self.st.mail.google_opened = true;
                self.st.mail.app_pw_chars = 0;
                self.st.mail.screen = MailScreen::GmailSteps(email);
                self.st.drafts.insert(Field::MailPassword, TextBox::default());
                self.set_field(None);
                util::open(smooth_core::mail::GOOGLE_APP_PASSWORDS_URL);
                self.dirty |= topic::MAIL | topic::VIEW | topic::EDIT;
            }
            Act::MailGoogleReopen => {
                util::open(smooth_core::mail::GOOGLE_APP_PASSWORDS_URL);
            }
            Act::MailConnect => {
                self.submit(Field::MailPassword);
            }
            Act::MailToggleCustom => {
                self.st.mail.custom_server = !self.st.mail.custom_server;
                self.dirty |= topic::MAIL | topic::VIEW;
            }
            Act::MailRemove(id) => {
                smooth_platform::mail::vault_delete(&id);
                self.st.mail.accounts.retain(|a| a.id != id);
                self.st.mail.messages.retain(|m| m.account_id != id);
                self.unsaved.mail = true;
                self.after(Tick::Save, 400);
                self.dirty |= topic::MAIL | topic::VIEW;
            }
            Act::MailOpenMsg(id) => {
                if let Some(m) = self.st.mail.message(&id).cloned() {
                    if let Some(acct) = self.st.mail.account(&m.account_id).cloned() {
                        self.st.mail.body = None;
                        self.st.mail.screen = MailScreen::Message(id.clone());
                        jobs::mail_body(&self.link, acct.clone(), id.clone(), m.uid);
                        if m.unread {
                            if let Some(item) = self.st.mail.messages.iter_mut().find(|x| x.id == id) {
                                item.unread = false;
                            }
                            jobs::mail_set_seen(&self.link, acct, id, m.uid, true);
                        }
                        self.dirty |= topic::MAIL | topic::VIEW;
                    }
                }
            }
            Act::MailMarkSeen(id, seen) => {
                if let Some(m) = self.st.mail.message(&id).cloned() {
                    if let Some(acct) = self.st.mail.account(&m.account_id).cloned() {
                        if let Some(item) = self.st.mail.messages.iter_mut().find(|x| x.id == id) {
                            item.unread = !seen;
                        }
                        jobs::mail_set_seen(&self.link, acct, id, m.uid, seen);
                        self.dirty |= topic::MAIL | topic::VIEW;
                    }
                }
            }
            Act::MailDeleteMsg(id) => {
                if let Some(m) = self.st.mail.message(&id).cloned() {
                    if let Some(acct) = self.st.mail.account(&m.account_id).cloned() {
                        self.st.mail.messages.retain(|x| x.id != id);
                        if matches!(&self.st.mail.screen, MailScreen::Message(cur) if *cur == id) {
                            self.st.mail.screen = MailScreen::Inbox;
                            self.st.mail.body = None;
                        }
                        jobs::mail_delete(&self.link, acct, id, m.uid);
                        self.dirty |= topic::MAIL | topic::VIEW;
                    }
                }
            }
            Act::MailRefresh => {
                if !self.st.mail.accounts.is_empty() && !self.st.mail.syncing {
                    self.st.mail.syncing = true;
                    self.st.mail.error = None;
                    jobs::mail_sync(&self.link, self.st.mail.accounts.clone());
                    self.dirty |= topic::MAIL | topic::VIEW;
                }
            }
            Act::MailCompose => {
                self.st.mail.error = None;
                self.st.drafts.insert(Field::MailTo, TextBox::default());
                self.st.drafts.insert(Field::MailSubject, TextBox::default());
                self.st.drafts.insert(Field::MailBody, TextBox::default());
                self.st.mail.screen = MailScreen::Compose { draft_id: None, reply_to_id: None };
                self.set_field(Some(Field::MailTo));
                self.dirty |= topic::MAIL | topic::VIEW | topic::EDIT;
            }
            Act::MailReply(id) => {
                if let Some(m) = self.st.mail.message(&id).cloned() {
                    let reply_addr = match &self.st.mail.body {
                        Some((bid, Ok(detail))) if *bid == id => detail.reply_address(&m.from_addr),
                        _ => m.from_addr.clone(),
                    };
                    let subj = smooth_core::mail::reply_subject(&m.subject);
                    self.st.mail.error = None;
                    self.st.drafts.insert(Field::MailTo, TextBox::new(&reply_addr));
                    self.st.drafts.insert(Field::MailSubject, TextBox::new(&subj));
                    self.st.drafts.insert(Field::MailBody, TextBox::default());
                    self.st.mail.screen = MailScreen::Compose { draft_id: None, reply_to_id: Some(id) };
                    self.set_field(Some(Field::MailBody));
                    self.dirty |= topic::MAIL | topic::VIEW | topic::EDIT;
                }
            }
            Act::MailOpenDraft(id) => {
                if let Some(d) = self.st.mail.draft_item(&id).cloned() {
                    self.st.mail.error = None;
                    self.st.drafts.insert(Field::MailTo, TextBox::new(&d.to));
                    self.st.drafts.insert(Field::MailSubject, TextBox::new(&d.subject));
                    self.st.drafts.insert(Field::MailBody, TextBox::new(&d.body));
                    self.st.mail.screen = MailScreen::Compose { draft_id: Some(d.id), reply_to_id: None };
                    self.set_field(Some(Field::MailBody));
                    self.dirty |= topic::MAIL | topic::VIEW | topic::EDIT;
                }
            }
            Act::MailSaveDraft => {
                let to = self.st.draft(Field::MailTo).trim().to_string();
                let subject = self.st.draft(Field::MailSubject).trim().to_string();
                let body = self.st.draft(Field::MailBody).to_string();
                if to.is_empty() && subject.is_empty() && body.trim().is_empty() {
                    self.st.mail.error = Some("Write something before saving a draft.".into());
                    self.dirty |= topic::MAIL | topic::VIEW;
                    return;
                }
                let (existing_id, reply_to_id) = match &self.st.mail.screen {
                    MailScreen::Compose { draft_id, reply_to_id } => (draft_id.clone(), reply_to_id.clone()),
                    _ => return,
                };
                let in_reply_to = reply_to_id
                    .as_deref()
                    .and_then(|rid| match &self.st.mail.body {
                        Some((bid, Ok(detail))) if bid == rid => Some(detail.message_id.clone()),
                        _ => None,
                    })
                    .unwrap_or_default();
                let account_id = reply_to_id
                    .as_deref()
                    .and_then(|rid| self.st.mail.message(rid))
                    .map(|m| m.account_id.clone())
                    .or_else(|| self.st.mail.accounts.first().map(|a| a.id.clone()))
                    .unwrap_or_default();
                let id = existing_id.unwrap_or_else(|| format!("draft-{}", self.st.now));
                let draft = smooth_core::mail::Draft {
                    id: id.clone(),
                    account_id,
                    to,
                    subject,
                    body,
                    in_reply_to,
                    updated_at: self.st.now,
                };
                self.st.mail.drafts.retain(|d| d.id != id);
                self.st.mail.drafts.insert(0, draft);
                self.st.mail.screen = MailScreen::Compose { draft_id: Some(id), reply_to_id };
                self.st.mail.error = None;
                self.unsaved.mail_drafts = true;
                self.after(Tick::Save, 400);
                self.say(tr("Mail"), tr("Draft saved"));
                self.dirty |= topic::MAIL | topic::VIEW;
            }
            Act::MailDeleteDraft(id) => {
                self.st.mail.drafts.retain(|d| d.id != id);
                self.unsaved.mail_drafts = true;
                self.after(Tick::Save, 400);
                if matches!(&self.st.mail.screen, MailScreen::Compose { draft_id: Some(cur), .. } if cur == &id) {
                    self.st.drafts.remove(&Field::MailTo);
                    self.st.drafts.remove(&Field::MailSubject);
                    self.st.drafts.remove(&Field::MailBody);
                    self.st.mail.screen = MailScreen::Inbox;
                    self.set_field(None);
                }
                if self.st.mail.filter == smooth_core::mail::MailFilter::Drafts && self.st.mail.drafts.is_empty() {
                    self.st.mail.filter = smooth_core::mail::MailFilter::All;
                }
                self.dirty |= topic::MAIL | topic::VIEW | topic::EDIT;
            }
            Act::MailSend => {
                if self.st.mail.sending {
                    return;
                }
                let to = self.st.draft(Field::MailTo).trim().to_string();
                let subject = self.st.draft(Field::MailSubject).trim().to_string();
                let body = self.st.draft(Field::MailBody).to_string();
                if smooth_core::mail::parse_recipients(&to).is_empty() {
                    self.st.mail.error = Some("Enter a valid recipient email address.".into());
                    self.set_field(Some(Field::MailTo));
                    self.dirty |= topic::MAIL | topic::VIEW;
                    return;
                }
                let (draft_id, reply_to_id) = match &self.st.mail.screen {
                    MailScreen::Compose { draft_id, reply_to_id } => (draft_id.clone(), reply_to_id.clone()),
                    _ => return,
                };
                let existing_draft_reply = draft_id
                    .as_deref()
                    .and_then(|did| self.st.mail.draft_item(did))
                    .map(|d| d.in_reply_to.clone())
                    .unwrap_or_default();
                let in_reply_to = reply_to_id
                    .as_deref()
                    .and_then(|rid| match &self.st.mail.body {
                        Some((bid, Ok(detail))) if bid == rid => Some(detail.message_id.clone()),
                        _ => None,
                    })
                    .unwrap_or(existing_draft_reply);
                let acct = reply_to_id
                    .as_deref()
                    .and_then(|rid| self.st.mail.message(rid))
                    .and_then(|m| self.st.mail.account(&m.account_id))
                    .or_else(|| {
                        draft_id
                            .as_deref()
                            .and_then(|did| self.st.mail.draft_item(did))
                            .and_then(|d| self.st.mail.account(&d.account_id))
                    })
                    .or_else(|| self.st.mail.accounts.first())
                    .cloned();
                let Some(acct) = acct else {
                    self.st.mail.error = Some("Connect a mailbox before sending email.".into());
                    self.dirty |= topic::MAIL | topic::VIEW;
                    return;
                };
                self.st.mail.error = None;
                self.st.mail.sending = true;
                self.dirty |= topic::MAIL | topic::VIEW;
                jobs::mail_send(&self.link, acct, draft_id, to, subject, body, in_reply_to);
            }
        }
        if done {
            self.leave_menu();
        }
    }

    pub fn windows_of(&self, id: &str, monitor: isize) -> Vec<isize> {
        self.st.windows_on(id, monitor).iter().map(|w| w.hwnd).collect()
    }
    /// A click on an app: start it, bring it forward, put it away, or go to its next window.
    fn app(&mut self, id: &str, monitor: isize) {
        let w = self.windows_of(id, monitor);
        if w.is_empty() {
            let own = self.st.cfg.bar.by_tray.iter().any(|x| x == id);
            let icon = self.st.blinking.get(id).cloned().or_else(|| own.then(|| self.icon_behind(id)).flatten());
            return match icon {
                Some(i) if self.windows_behind(id).is_empty() => self.call_back(id, &i),
                _ => self.launch(id.to_string(), false),
            };
        }
        self.turn_to(id, &w);
    }
    /// The same for some windows, front to back, and the picture they share.
    fn turn_to(&mut self, id: &str, w: &[isize]) {
        let front = w.iter().position(|h| *h == self.st.active);
        let away = front.is_some_and(|i| wins::minimized(w[i]));
        match front.filter(|_| !away) {
            Some(i) if w.len() == 1 => {
                self.close(false);
                self.poke(id, Poke::Dip);
                wins::minimize(w[i]);
            }
            Some(_) => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                // The one at the very back comes next, so clicking again goes through all of them.
                wins::activate(*w.last().unwrap());
            }
            None => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                wins::activate(w[0]);
            }
        }
    }
    /// A click on a notification whose program finds the right place by itself, and comes to the front there.
    fn hand_over(&mut self, aumid: String, app: &str, click: Click) {
        let id = self.st.sender_of(&aumid, app);
        let front = wins::foreground();
        self.expect();
        self.close(false);
        // A window that stays where it is has to be brought. A program that is only starting would open two.
        if !self.windows_behind(&id).is_empty() {
            self.unanswered = Some((id.clone(), front));
            self.later(Tick::Answer, 1000);
        }
        let link = self.link.clone();
        util::thread("click", move || {
            if !notify::clicked(&aumid, &click) {
                link.send(crate::jobs::Msg::Unheard(id));
            }
        });
    }
    /// A click on something an app said: bring it forward. Unlike a click on its icon, this never puts it away.
    pub fn show(&mut self, id: &str) {
        match self.st.blinking.get(id).cloned() {
            Some(i) if self.windows_behind(id).is_empty() => self.call_back(id, &i),
            _ => self.bring_any(id),
        }
    }
    /// The window of it that comes first, or a new one.
    pub fn bring_any(&mut self, id: &str) {
        self.bring(id, smooth_core::tasks::to_show(&self.windows_behind(id), self.st.active));
    }
    /// Bring back a program that runs without a window: a click on its icon in the notification area. If nothing comes of
    /// it, it is started like any other.
    fn call_back(&mut self, id: &str, i: &tray::Icon) {
        let front = wins::foreground();
        self.expect();
        self.close(false);
        self.starts(id);
        let (x, y) = self.pointer();
        tray::click(i, tray::Click::Left, x, y, windows::Win32::Foundation::RECT { left: x, top: y, right: x + 1, bottom: y + 1 });
        self.unanswered = Some((id.into(), front));
        self.later(Tick::Answer, 1000);
    }
    /// The windows of whoever said something, on whatever screen they are.
    pub fn windows_behind(&self, id: &str) -> Vec<isize> {
        // A program that is not in the app list goes by its path, but its messages have the name it gives itself.
        let of = |mine: &dyn Fn(&str) -> bool| self.st.wins.iter().filter(|w| mine(&w.aumid) || self.st.owner.get(&w.hwnd).is_some_and(|o| mine(o))).map(|w| w.hwnd).collect::<Vec<_>>();
        let all = of(&|o| o == id);
        if all.is_empty() {
            // A browser does not say which of its profiles it was.
            return of(&|o| smooth_core::tasks::is_profile(o, id));
        }
        all
    }
    fn bring(&mut self, id: &str, window: Option<isize>) {
        let Some(w) = window else {
            return self.launch(id.to_string(), false);
        };
        self.close(false);
        self.poke(&self.st.icon_of(id, w), Poke::Hop(STEP));
        wins::activate(w);
    }
    fn launch(&mut self, id: String, admin: bool) {
        self.expect();
        self.close(false);
        self.starts(&id);
        let profile = self.st.profile(&id).cloned();
        util::thread("launch", move || {
            if let Some(p) = profile {
                let (program, args) = p.start();
                util::run(&program, &args, admin);
            } else {
                apps::launch(&id, admin);
            }
        });
    }
    /// Files were dropped on an app: it opens them.
    pub fn open_files(&mut self, id: String, files: Vec<String>) {
        self.expect();
        self.close(false);
        self.starts(&id);
        let exe = self.st.wins.iter().find(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.exe.clone()).unwrap_or_default();
        let (link, name, profile) = (self.link.clone(), self.st.app_name(&id), self.st.profile(&id).cloned());
        util::thread("open", move || {
            let opened =
                if let Some((program, own)) = profile.map(|p| p.start()) { util::run(&program, &smooth_core::tasks::arguments(&own, &files), false) } else { apps::open_files(&id, &exe, &files) };
            if !opened {
                link.send(crate::jobs::Msg::NotOpened(name));
            }
        });
    }
    fn timer(&mut self, t: Timer) {
        self.st.timer = Some(t);
        self.timer_changed();
        if self.panel() == Some(&What::Start) {
            self.close(true);
        }
    }
    fn dismiss(&mut self, id: u32) {
        // Windows may have filed the message of a tray icon under a number of its own.
        let shown = self.st.toast.as_ref().map(|t| &t.note).filter(|n| n.id == 0 && id == 0);
        if let Some(filed) = shown.and_then(|c| self.st.notes.iter().find(|n| self.st.same_message(c, n))).map(|n| n.id) {
            self.to.notes(notify::Cmd::Remove(filed));
            self.st.notes.retain(|n| n.id != filed);
        }
        if id != 0 {
            self.to.notes(notify::Cmd::Remove(id));
            self.st.notes.retain(|n| n.id != id);
        }
        if let Some(Toast { to: To::Timer(_), .. }) = self.st.toast.take_if(|t| t.note.id == id) {
            audio::ring(false);
        }
        self.dirty |= topic::NOTES;
    }
    fn tray_icon(&mut self, i: usize, at: At, c: tray::Click) {
        // Keyboard users can have their pointer on an entirely different monitor.
        if let (Some(t), Some(screen)) = (self.st.tray.get(i).cloned(), self.screen(at.monitor)) {
            let mut point = (at.x, at.y);
            if screen.edge.upright() && matches!(at.slot, Slot::Bar(_)) {
                // Programs open their menus at that point, above or below it. This way it is beside the bar.
                let s = Seat { off: crate::layout::strip(&self.st), ..screen.seat(rect(at.x, at.y, 0.0, 0.0)) };
                let r = screen.edge.place((screen.ctx.w, screen.ctx.h), s);
                point = (r.x, r.y);
            }
            let (x, y, place) = screen.on_desktop(point, at.from);
            // Some programs open their menu with the left button too, from the bar or a panel.
            if matches!(c, tray::Click::Left | tray::Click::Right) || self.shown.panel.is_none() {
                self.begin_tray_menu(screen.input, t.hwnd, tray::owner_pid(&t));
            } else {
                self.prepare_tray_click(screen.input);
            }
            tray::click(&t, c, x, y, place);
        }
    }
    pub fn copy(&self, t: &str) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        clipboard::write(self.link_host(), &clipboard::Clip::Text(t.into()))
    }
    fn copy_code(&self, t: &str) -> bool {
        self.run.hands_off || clipboard::write_secret(self.link_host(), t)
    }
    /// Remember what was picked for what was typed.
    pub fn chose(&mut self, h: &Hit) {
        if let Some(what) = crate::search::habit(h) {
            let typed = self.st.draft(Field::Search).to_string();
            self.st.habits.learn(&typed, what, util::now());
            self.unsaved.habits = true;
            self.after(Tick::Save, 500);
        }
    }
    fn todos_changed(&mut self) {
        self.unsaved.todos = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    fn events_changed(&mut self) {
        self.unsaved.own = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::AGENDA;
    }

    /// Change what is pinned in Start. From the first change on it has pins of its own.
    pub fn arrange(&mut self, f: impl FnOnce(&mut StartPins)) {
        let mut pins = self.st.start_pins();
        f(&mut pins);
        self.set(|c| c.bar.start_pins = Some(pins));
        if self.st.start_folder.is_some() && self.st.start_folder().is_none() {
            self.show_folder(None);
        }
    }
    pub fn show_folder(&mut self, id: Option<u32>) {
        self.show_focus(None);
        self.set_field(id.is_none().then_some(Field::Search));
        self.st.start_folder = id;
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.dirty |= topic::VIEW;
    }

    /// Enter in a field, or the button next to it.
    pub fn submit(&mut self, f: Field) {
        let text = self.st.draft(f).trim().to_string();
        let clear = |a: &mut App| {
            a.st.drafts.insert(f, TextBox::default());
            a.dirty |= topic::EDIT;
        };
        match f {
            Field::Search | Field::Filter | Field::Clips | Field::Find => {}
            Field::FolderName => self.set_field(None),
            Field::Todo | Field::Agenda => {
                let today = self.st.today();
                // On another day's page a day has to be named only to mean a different one.
                let page = if f == Field::Agenda { self.st.day } else { today };
                let Some(e) = quickadd::parse(&text, today, page) else { return };
                let day = e.day;
                match (f, e.minutes) {
                    (Field::Todo, None) => {
                        self.st.todos.push(Todo { text: e.title, done: false, day });
                        self.todos_changed();
                    }
                    (_, m) => {
                        self.st.own.push(OwnEvent { title: e.title, start: day.at(m.unwrap_or(0)) });
                        self.events_changed();
                        if f == Field::Todo {
                            self.st.day = day;
                        }
                        self.written = Some(self.st.own.len() - 1);
                    }
                }
                clear(self);
            }
            Field::Timer => {
                if let Some(s) = quickadd::duration(&text) {
                    clear(self);
                    self.set_field(None);
                    self.timer(Timer::new(s, false));
                }
            }
            Field::WifiPassword => {
                if let Some(ssid) = self.st.wifi_ask.take() {
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, Some(self.st.draft(f).to_string())));
                }
                clear(self);
                self.st.wifi_show = false;
                self.set_field(None);
                self.dirty |= topic::VIEW;
            }
            Field::Town => {
                if let Some(t) = self.st.towns.first().cloned() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.weather.town = Some(t));
                }
            }
            Field::Calendar => {
                let from = text.trim().trim_matches('"').to_string();
                if let Some(url) = smooth_core::feeds::calendar(&from).or_else(|| smooth_core::feeds::calendar_file(&from)) {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.feeds.calendars.contains(&url) {
                            c.feeds.calendars.push(url)
                        }
                    });
                } else if !from.is_empty() {
                    let path = from.contains('\\') || from.starts_with("file://") || (!from.contains("://") && from.contains('/'));
                    self.say(tr(if path { "There is no such file" } else { "Only addresses that start with https:// work" }), "");
                }
            }
            Field::Limits => {
                // Explorer copies paths in quotes.
                let from = text.trim().trim_matches('"').to_string();
                if from.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if from.starts_with("https://") || std::path::Path::new(&from).is_file() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.ai.sources.contains(&from) {
                            c.ai.sources.push(from)
                        }
                    });
                } else if !from.is_empty() {
                    self.say(tr("There is no such file"), &from);
                }
            }
            Field::AccentHex => {
                if let Some(col) = smooth_core::color::Color::parse(self.st.draft(f)) {
                    let hex = col.hex();
                    self.st.drafts.insert(Field::AccentHex, TextBox::new(&hex.to_uppercase()));
                    self.set(|c| c.look.accent = hex);
                }
                self.set_field(None);
            }
            Field::Name | Field::Words | Field::Engine | Field::Github => self.set_field(None),
            Field::MailEmail => {
                let provider = smooth_core::mail::Provider::detect(&text);
                if provider.is_google() {
                    let email = text.to_ascii_lowercase();
                    self.st.mail.error = None;
                    self.st.mail.google_opened = true;
                    self.st.mail.app_pw_chars = 0;
                    self.st.mail.screen = MailScreen::GmailSteps(email);
                    self.st.drafts.insert(Field::MailPassword, TextBox::default());
                    self.set_field(None);
                    util::open(smooth_core::mail::GOOGLE_APP_PASSWORDS_URL);
                    self.dirty |= topic::MAIL | topic::VIEW | topic::EDIT;
                } else {
                    self.set_field(Some(Field::MailPassword));
                }
            }
            Field::MailPassword | Field::MailHost | Field::MailPort => {
                let email = match &self.st.mail.screen {
                    MailScreen::GmailSteps(e) => e.clone(),
                    _ => self.st.draft(Field::MailEmail).trim().to_string(),
                };
                let pw = self.st.draft(Field::MailPassword).trim().to_string();
                let clean_pw = smooth_core::mail::extract_app_password(&pw).unwrap_or(pw);
                self.mail_connect_with(email, clean_pw);
            }
            Field::MailTo => self.set_field(Some(Field::MailSubject)),
            Field::MailSubject => self.set_field(Some(Field::MailBody)),
            Field::MailBody => {
                self.st.drafts.entry(Field::MailBody).or_default().insert_multiline("\n");
                self.dirty |= topic::EDIT | topic::MAIL;
            }
            Field::HyperVName => {
                if text.is_empty() {
                    self.say(tr("Hyper-V"), tr("Enter a name for the virtual machine."));
                    return;
                }
                let mut opts = self.st.hyperv.create_opts.clone();
                opts.name = text;
                self.st.hyperv.busy = Some("__create__".into());
                self.set_field(None);
                self.dirty |= topic::HYPERV | topic::VIEW | topic::EDIT;
                jobs::hyperv_create(&self.link, opts);
            }
            Field::HyperVDeleteName => {
                let Some(target) = self.st.hyperv.deleting.clone() else { return };
                if text != target {
                    self.say(tr("Hyper-V"), tr("Type the exact VM name to delete."));
                    return;
                }
                self.st.hyperv.busy = Some(target.clone());
                self.st.hyperv.disks = None;
                self.st.drafts.remove(&Field::HyperVDeleteName);
                self.set_field(None);
                self.dirty |= topic::HYPERV | topic::VIEW | topic::EDIT;
                jobs::hyperv_delete(&self.link, target);
            }
        }
    }
    pub fn mail_connect_with(&mut self, email: String, password: String) {
        if password.trim().is_empty() {
            self.st.mail.error = Some("Enter your password or app password.".into());
            self.dirty |= topic::MAIL | topic::VIEW;
            return;
        }
        let host = self.st.draft(Field::MailHost);
        let port = self.st.draft(Field::MailPort);
        match smooth_core::mail::Account::from_input(&email, &host, &port) {
            Ok(acct) => {
                self.st.mail.error = None;
                self.st.mail.connecting = true;
                self.dirty |= topic::MAIL | topic::VIEW;
                jobs::mail_connect(&self.link, acct, password);
            }
            Err(err) => {
                self.st.mail.error = Some(err);
                self.dirty |= topic::MAIL | topic::VIEW;
            }
        }
    }
    /// Fields that hold a setting take effect when they are left.
    pub fn commit_field(&mut self) {
        let Some(f) = self.st.field else { return };
        let t = self.st.draft(f).trim().to_string();
        match f {
            Field::FolderName => {
                if let Some(id) = self.st.start_folder().map(|f| f.id) {
                    self.arrange(|p| p.rename(id, &t));
                }
            }
            Field::Name => self.set(|c| c.general.name = t),
            Field::Words => self.set(|c| c.pill.words = t),
            Field::Engine => {
                let own = if t.is_empty() || t.contains("://") { t } else { format!("https://{t}") };
                self.set(|c| c.search.own = own)
            }
            Field::Github => {
                let name = feeds::github_user(&t).to_string();
                self.set(|c| c.feeds.github = name)
            }
            _ => {}
        }
    }

    /// The colour under the pointer, and the click that takes it.
    pub fn picked(&mut self, p: Option<(smooth_core::color::Color, i32, i32, bool)>) {
        self.shown.picker = None;
        self.dirty |= topic::VIEW;
        let Some((c, x, y, taken)) = p else { return };
        let hex = c.hex();
        if taken {
            self.copy(&hex);
            // Our own copies do not come by like those of others.
            if self.st.cfg.feeds.clipboard {
                self.keep(StashKind::Text(hex.clone()));
            }
            self.say(tr("Copied"), &hex);
        } else {
            self.cursor_tip(hex, x, y);
        }
    }

    /// To-dos ticked off before today have done their duty.
    pub fn tidy(&mut self) {
        let today = self.st.today();
        self.st.todos.retain(|t| !(t.done && t.day < today));
        let old = self.st.now - 90 * 86400;
        self.st.own.retain(|e| e.start > old);
    }
}
