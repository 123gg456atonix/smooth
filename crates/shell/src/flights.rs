//! Windows on their way into their icon and out of it, instead of the animation of Windows.
//!
//! A window of ours over all screens shows live pictures of them (`compose/flight.rs`), only while one is moving.
//! Going away, the picture lies over its window as soon as the button is held down, so nothing blinks when the window
//! goes. Coming back, the last picture comes first. The window itself follows when the picture is as good as there.
//! Where neither is possible Windows does it, and hears from here where the icon is.
use crate::win;
use smooth_compose::flight::{Flights, Place};
use smooth_core::Rect;
use smooth_motion::Motion;
use smooth_platform::wins;
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;

/// What is known of a window: its icon on the desktop, and itself, when it was last to be seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    pub icon: Rect,
    pub home: Option<Rect>,
    pub maximized: bool,
    pub scale: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Did {
    /// The picture is in the icon.
    Landed(isize),
    /// It is as large as the window, which can come now.
    Opened(isize),
}

/// A window whose button was pressed goes within this time, or it stays.
const PRESSED: Duration = Duration::from_millis(1500);
/// A window that has come back is left to Windows again after this time.
const SHOWN: Duration = Duration::from_millis(500);
/// What a program needs to paint itself after it has come back, and the longest anybody waits for that.
const PAINTS: Duration = Duration::from_millis(70);
const PATIENCE: Duration = Duration::from_millis(1200);

#[derive(Default)]
struct Air {
    motion: Option<Motion>,
    sky: Option<(isize, Flights)>,
    seats: HashMap<isize, Seat>,
    /// Windows that go without the animation of Windows, until then.
    armed: Vec<(isize, Instant)>,
    /// Windows that were called back, and when.
    called: Vec<(isize, Instant)>,
}
thread_local! {
    static AIR: RefCell<Air> = RefCell::default();
}

/// How windows move from now on. `None` leaves it to Windows.
pub fn set(motion: Option<Motion>) {
    AIR.with_borrow_mut(|a| {
        a.motion = motion.filter(|m| !m.reduced);
        if a.motion.is_none() {
            a.stop();
        }
    });
}
/// Everything about where windows are has changed.
pub fn forget() {
    AIR.with_borrow_mut(|a| {
        a.stop();
        a.seats.clear();
    });
}
pub fn end() {
    AIR.with_borrow_mut(|a| {
        a.stop();
        if let Some((h, f)) = a.sky.take() {
            drop(f);
            win::destroy(h);
        }
    });
}
/// These are the windows there are. One that is minimised is where it was before.
pub fn seat(list: impl Iterator<Item = (isize, Rect, f32)>) {
    AIR.with_borrow_mut(|a| {
        let old = std::mem::take(&mut a.seats);
        a.seats = list
            .map(|(h, icon, scale)| {
                let was = old.get(&h).and_then(|s| Some((s.home?, s.maximized)));
                let now = wins::frame(h).or(was);
                (h, Seat { icon, home: now.map(|n| n.0), maximized: now.is_some_and(|n| n.1), scale })
            })
            .collect();
    });
}
/// The answer to Windows, which waits for it: may it have the place of the icon?
pub fn answer(info: isize) -> bool {
    // Not what the headers of Windows say it is: the place is four short numbers.
    #[repr(C)]
    struct Info {
        window: HWND,
        place: [i16; 4],
    }
    AIR.with(|a| {
        let Ok(a) = a.try_borrow() else { return false };
        if info == 0 {
            return false;
        }
        // Windows copies this over for the time of the message.
        let info = unsafe { &mut *(info as *mut Info) };
        let Some(s) = a.seats.get(&(info.window.0 as isize)) else { return false };
        info.place = [s.icon.x, s.icon.y, s.icon.right(), s.icon.bottom()].map(|v| v as i16);
        true
    })
}

/// This window is about to be minimised.
pub fn ready(h: isize) {
    AIR.with_borrow_mut(|a| {
        if a.motion.is_none() || a.armed.iter().any(|w| w.0 == h) || !a.seats.contains_key(&h) || !wins::still(h, true) {
            return;
        }
        a.armed.push((h, Instant::now() + PRESSED));
        // It may have moved a moment ago.
        if let (Some(s), Some((r, max))) = (a.seats.get_mut(&h), wins::frame(h)) {
            (s.home, s.maximized) = (Some(r), max);
        }
        a.fly(h, |f, s, _| f.hold(h, s.window()));
    })
}
/// It has been. `false` when Windows shows that itself.
pub fn leaves(h: isize) -> bool {
    AIR.with_borrow_mut(|a| {
        let Some(i) = a.armed.iter().position(|w| w.0 == h) else { return false };
        a.armed.swap_remove(i);
        a.called.retain(|c| c.0 != h);
        let ok = a.fly(h, |f, s, m| f.shrink(h, s.window(), s.icon(), s.scale, m));
        if !ok {
            wins::still(h, false);
        }
        ok
    })
}
/// Bring a minimised window back. `false` when Windows has to.
pub fn opens(h: isize) -> bool {
    AIR.with_borrow_mut(|a| wins::minimized(h) && a.fly(h, |f, s, m| s.home.is_some() && f.grow(h, s.icon(), s.window(), s.scale, m)))
}
/// It was on its way back and is not wanted any more. `false` when it is there already.
pub fn back(h: isize) -> bool {
    AIR.with_borrow_mut(|a| {
        let coming = a.sky.as_ref().is_some_and(|s| s.1.coming(h));
        coming && a.fly(h, |f, s, m| f.shrink(h, s.window(), s.icon(), s.scale, m))
    })
}
/// What has happened since, and when to ask again.
pub fn tick(now: Instant) -> (Vec<Did>, Option<Instant>) {
    AIR.with_borrow_mut(|a| {
        let Air { sky, armed, called, .. } = a;
        let Some((h, f)) = sky.as_mut() else { return (vec![], None) };
        armed.retain(|(w, until)| {
            if now >= *until {
                wins::still(*w, false);
                f.let_go(*w);
            }
            now < *until
        });
        let flew = !f.is_empty();
        let (there, mut next) = f.tick(now);
        for (w, opened) in &there {
            if *opened {
                wins::still(*w, true);
                called.push((*w, now));
            } else {
                wins::still(*w, false);
            }
        }
        // The window comes when its program gets round to it.
        called.retain(|(w, since)| {
            let there = !wins::minimized(*w);
            let late = now >= *since + PATIENCE;
            if there || late {
                // It may stay above others itself, and the picture still swings.
                win::raise(*h);
                f.uncover(*w, if there { PAINTS } else { Duration::ZERO });
                // Windows may still be about to show how it opens.
                armed.push((*w, now + SHOWN));
            }
            !there && !late
        });
        if flew && f.is_empty() {
            win::visible(*h, false);
        }
        let mut soon = |t: Instant| next = Some(next.map_or(t, |n| n.min(t)));
        armed.iter().for_each(|w| soon(w.1));
        if !called.is_empty() {
            soon(now + Duration::from_millis(8));
        }
        (there.into_iter().map(|(w, opened)| if opened { Did::Opened(w) } else { Did::Landed(w) }).collect(), next)
    })
}

impl Seat {
    /// In pixels of the desktop.
    fn window(&self) -> Place {
        let round = if self.maximized { 0.0 } else { 8.0 * self.scale };
        Place { rect: self.home.unwrap_or(self.icon), radius: round }
    }
    fn icon(&self) -> Place {
        Place { rect: self.icon, radius: self.icon.w * 0.24 }
    }
    fn within(mut self, (x, y): (i32, i32)) -> Seat {
        let (dx, dy) = (-x as f32, -y as f32);
        self.icon = self.icon.offset(dx, dy);
        self.home = self.home.map(|r| r.offset(dx, dy));
        self
    }
}
impl Air {
    /// Do something with the pictures, and have them on show if there are any then.
    fn fly(&mut self, h: isize, f: impl FnOnce(&mut Flights, Seat, Motion) -> bool) -> bool {
        let (Some(m), Some(seat)) = (self.motion, self.seats.get(&h).copied()) else { return false };
        if self.sky.is_none() {
            self.sky = win::sky().ok().map(|h| (h, Flights::new(h)));
        }
        let Some((sky, flights)) = &mut self.sky else { return false };
        let corner = win::cover_all(*sky);
        let ok = f(flights, seat.within(corner), m);
        win::visible(*sky, !flights.is_empty());
        ok
    }
    fn stop(&mut self) {
        for (h, _) in self.armed.drain(..).chain(self.called.drain(..)) {
            wins::still(h, false);
        }
        if let Some((h, f)) = &mut self.sky {
            f.clear();
            win::visible(*h, false);
        }
    }
}
