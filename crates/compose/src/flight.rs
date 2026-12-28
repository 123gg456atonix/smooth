//! Live pictures of windows on their way into an icon and out of it. The window manager moves them; nothing is
//! drawn here, and there is nothing at all while none is on its way.
use crate::thumbs::{live, sized, Tree};
use smooth_motion::{points, Motion, Moving, Path, STEP};
use smooth_shapes::{rect, Rect};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dwm::*;

/// A place for it and how round it is there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub rect: Rect,
    pub radius: f32,
    /// What the picture of a window has to the left of it and above it, although nothing is to be seen there.
    pub edge: (f32, f32),
}
impl Place {
    fn numbers(&self) -> [f32; 5] {
        [self.rect.cx(), self.rect.cy(), self.rect.w, self.rect.h, self.radius]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// It lies over its window, which looks just the same, and waits.
    Still,
    In,
    Out,
}

/// How long it takes to show and to go.
const SHOWS: f32 = 0.05;
const GOES: f32 = 0.11;
/// It speaks of having arrived when it is not larger than this, compared to the icon, or when so many units of the
/// window are missing.
const AS_ICON: f32 = 1.7;
const MISSING: f32 = 5.0;
struct Flight {
    source: isize,
    id: isize,
    /// The size of the window it is of, and where that begins in the picture.
    full: (f32, f32),
    edge: (f32, f32),
    page: IDCompositionVisual3,
    clip: IDCompositionRectangleClip,
    scale: IDCompositionScaleTransform,
    shift: IDCompositionTranslateTransform,
    vals: [Moving; 5],
    way: Way,
    /// How much of it is to be seen, from a moment on.
    veil: (Instant, Vec<(f32, f32)>),
    /// When it arrives, until it has said so.
    near: Option<Instant>,
    gone: Option<Instant>,
}

/// What is to be seen of a picture of that size, at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    seen: Rect,
    radius: f32,
    scale: f32,
    at: (f32, f32),
}
/// The picture fills the shape and what is over is cut off, at both sides or at the bottom: a window is known by its
/// top. So it is never squeezed.
fn look(v: [f32; 5], full: (f32, f32), edge: (f32, f32)) -> Look {
    let [cx, cy, w, h, r] = v;
    let (w, h) = (w.max(1.0), h.max(1.0));
    let k = (w / full.0).max(h / full.1);
    let seen = rect(cx - w / 2.0, cy - h / 2.0, w, h);
    Look { seen, radius: r.clamp(0.0, w.min(h) / 2.0), scale: k, at: (cx - (full.0 / 2.0 + edge.0) * k, seen.y - edge.1 * k) }
}

/// The middle of something that is so much larger than what lies under it that it covers that.
fn covering(at: f32, under: f32, larger: f32) -> f32 {
    if larger < 0.0 {
        return at;
    }
    at.clamp(under - larger / 2.0, under + larger / 2.0)
}

fn between(v: &[(f32, f32)], t: f32) -> f32 {
    let i = v.iter().rposition(|p| p.0 <= t).unwrap_or(0);
    match v.get(i + 1) {
        Some(b) if t > v[i].0 => v[i].1 + (b.1 - v[i].1) * (t - v[i].0) / (b.0 - v[i].0),
        _ => v[i].1,
    }
}

impl Flight {
    fn at(&self, now: Instant) -> [f32; 5] {
        let mut v = [0, 1, 2, 3, 4].map(|i| self.vals[i].value(now));
        if self.way == Way::Out {
            // While it swings it is larger than its window, which is there already. It must not lay bare an edge of it.
            for i in 0..2 {
                v[i] = covering(v[i], self.vals[i].target(), v[i + 2] - self.vals[i + 2].target());
            }
        }
        v
    }
    fn seen(&self, now: Instant) -> f32 {
        between(&self.veil.1, now.saturating_duration_since(self.veil.0).as_secs_f32())
    }
    /// Every step from now on until all of it has settled.
    fn steps(&self, now: Instant) -> Vec<[f32; 5]> {
        let long = self.vals.iter().map(|v| v.left(now, 0.0)).max().unwrap_or_default().as_secs_f32();
        (0..=(long / STEP).ceil() as usize).map(|i| self.at(now + Duration::from_secs_f32(i as f32 * STEP))).collect()
    }
    /// Have the window manager play all of it.
    fn play(&self, t: &Tree, now: Instant, steps: &[[f32; 5]]) -> Result<()> {
        let looks: Vec<Look> = steps.iter().map(|v| look(*v, self.full, self.edge)).collect();
        let line = |f: fn(&Look) -> f32, eps: f32| points(&looks.iter().map(f).collect::<Vec<_>>(), eps);
        let (dev, c) = (&t.dev, &self.clip);
        unsafe {
            run(dev, &line(|l| l.seen.x, 0.1), |a| c.SetLeft(a), |v| c.SetLeft2(v))?;
            run(dev, &line(|l| l.seen.y, 0.1), |a| c.SetTop(a), |v| c.SetTop2(v))?;
            run(dev, &line(|l| l.seen.right(), 0.1), |a| c.SetRight(a), |v| c.SetRight2(v))?;
            run(dev, &line(|l| l.seen.bottom(), 0.1), |a| c.SetBottom(a), |v| c.SetBottom2(v))?;
            let round = line(|l| l.radius, 0.1);
            run(dev, &round, |a| c.SetTopLeftRadiusX(a), |v| c.SetTopLeftRadiusX2(v))?;
            run(dev, &round, |a| c.SetTopLeftRadiusY(a), |v| c.SetTopLeftRadiusY2(v))?;
            run(dev, &round, |a| c.SetTopRightRadiusX(a), |v| c.SetTopRightRadiusX2(v))?;
            run(dev, &round, |a| c.SetTopRightRadiusY(a), |v| c.SetTopRightRadiusY2(v))?;
            run(dev, &round, |a| c.SetBottomLeftRadiusX(a), |v| c.SetBottomLeftRadiusX2(v))?;
            run(dev, &round, |a| c.SetBottomLeftRadiusY(a), |v| c.SetBottomLeftRadiusY2(v))?;
            run(dev, &round, |a| c.SetBottomRightRadiusX(a), |v| c.SetBottomRightRadiusX2(v))?;
            run(dev, &round, |a| c.SetBottomRightRadiusY(a), |v| c.SetBottomRightRadiusY2(v))?;
            let k = line(|l| l.scale, 0.1 / self.full.0.max(self.full.1));
            run(dev, &k, |a| self.scale.SetScaleX(a), |v| self.scale.SetScaleX2(v))?;
            run(dev, &k, |a| self.scale.SetScaleY(a), |v| self.scale.SetScaleY2(v))?;
            run(dev, &line(|l| l.at.0, 0.1), |a| self.shift.SetOffsetX(a), |v| self.shift.SetOffsetX2(v))?;
            run(dev, &line(|l| l.at.1, 0.1), |a| self.shift.SetOffsetY(a), |v| self.shift.SetOffsetY2(v))?;
        }
        self.unveil(t, now)
    }
    fn unveil(&self, t: &Tree, now: Instant) -> Result<()> {
        let past = now.saturating_duration_since(self.veil.0).as_secs_f32();
        let rest = self.veil.1.iter().filter(|p| p.0 > past).map(|p| (p.0 - past, p.1));
        let line: Vec<(f32, f32)> = std::iter::once((0.0, self.seen(now))).chain(rest).collect();
        unsafe { run(&t.dev, &line, |a| self.page.SetOpacity(a), |v| self.page.SetOpacity2(v)) }
    }
}

/// Give one number of the window manager its way: through these points, seconds and value.
fn run(dev: &IDCompositionDesktopDevice, line: &[(f32, f32)], moves: impl FnOnce(&IDCompositionAnimation) -> Result<()>, stays: impl FnOnce(f32) -> Result<()>) -> Result<()> {
    let last = line[line.len() - 1];
    if line.iter().all(|p| p.1 == last.1) {
        return stays(last.1);
    }
    unsafe {
        let a = dev.CreateAnimation()?;
        for p in line.windows(2) {
            a.AddCubic(p[0].0 as f64, p[0].1, (p[1].1 - p[0].1) / (p[1].0 - p[0].0), 0.0, 0.0)?;
        }
        a.End(last.0 as f64, last.1)?;
        moves(&a)
    }
}

pub struct Flights {
    win: HWND,
    tree: Option<Tree>,
    list: Vec<Flight>,
}

impl Flights {
    /// `win` shows nothing else.
    pub fn new(win: isize) -> Flights {
        Flights { win: HWND(win as _), tree: None, list: vec![] }
    }
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
    /// On its way out of its icon, and the window is not there yet.
    pub fn coming(&self, source: isize) -> bool {
        self.list.iter().any(|f| f.source == source && f.way == Way::Out && f.near.is_some())
    }
    /// Lay the picture over its window, so that it is there when the window goes.
    pub fn hold(&mut self, source: isize, window: Place) -> bool {
        self.list.iter().any(|f| f.source == source) || self.add(source, window, window, 1.0).is_some_and(|i| self.send(i, Instant::now()))
    }
    /// The window has gone: its picture goes into the icon, from wherever it is.
    pub fn shrink(&mut self, source: isize, window: Place, icon: Place, scale: f32, m: Motion) -> bool {
        let Some(i) = self.find(source).or_else(|| self.add(source, window, window, 1.0)) else { return false };
        let now = Instant::now();
        let f = &mut self.list[i];
        let [_, _, w, h, _] = f.at(now);
        let (to, k) = (icon.rect, scale);
        head(f, now, icon, m.shrink(((to.w - w) / k, to.w / k), ((to.h - h) / k, to.h / k)), scale);
        f.way = Way::In;
        let steps = f.steps(now);
        let near = steps.iter().position(|v| v[2] <= to.w * AS_ICON && v[3] <= to.h * AS_ICON).unwrap_or(0) as f32 * STEP;
        f.near = Some(now + Duration::from_secs_f32(near));
        f.gone = Some(now + Duration::from_secs_f32(near + GOES));
        f.veil = (now, vec![(0.0, f.seen(now)), (SHOWS.min(near) + 0.001, 1.0), (near + 0.002, 1.0), (near + GOES, 0.0)]);
        self.send(i, now)
    }
    /// The last picture of a window comes out of the icon and becomes as large as the window will be.
    pub fn grow(&mut self, source: isize, icon: Place, window: Place, scale: f32, m: Motion) -> bool {
        let Some(i) = self.find(source).or_else(|| self.add(source, icon, window, 0.0)) else { return false };
        let now = Instant::now();
        let f = &mut self.list[i];
        let [_, _, w, h, _] = f.at(now);
        let (to, k) = (window.rect, scale);
        head(f, now, window, m.grow((to.w - w) / k, (to.h - h) / k), scale);
        f.way = Way::Out;
        let steps = f.steps(now);
        let near = steps.iter().position(|v| v[2] >= to.w - MISSING * k && v[3] >= to.h - MISSING * k).unwrap_or(0) as f32 * STEP;
        f.near = Some(now + Duration::from_secs_f32(near));
        f.gone = None;
        f.veil = (now, vec![(0.0, f.seen(now)), (SHOWS, 1.0)]);
        self.send(i, now)
    }
    /// The window itself is there. When the picture has come to rest on it, it goes.
    pub fn uncover(&mut self, source: isize, soonest: Duration) {
        let now = Instant::now();
        let Some(i) = self.find(source) else { return };
        let f = &mut self.list[i];
        if f.gone.is_some() || f.way == Way::In {
            return;
        }
        let rest = f.vals.iter().map(|v| v.left(now, 0.5)).max().unwrap_or_default().max(soonest).as_secs_f32();
        f.gone = Some(now + Duration::from_secs_f32(rest + GOES));
        f.veil = (now, vec![(0.0, f.seen(now)), (rest.max(0.001), 1.0), (rest + GOES, 0.0)]);
        if let Some(t) = &self.tree {
            let _ = f.unveil(t, now).and_then(|_| unsafe { t.dev.Commit() });
        }
    }
    /// Drop it at once, whatever it does.
    pub fn drop(&mut self, source: isize) {
        while let Some(i) = self.find(source) {
            self.end(i);
        }
        self.commit();
    }
    /// One that only lies there is not needed after all.
    pub fn let_go(&mut self, source: isize) {
        if self.list.iter().any(|f| f.source == source && f.way == Way::Still) {
            self.drop(source);
        }
    }
    pub fn clear(&mut self) {
        while !self.list.is_empty() {
            self.end(0);
        }
        self.commit();
    }
    /// Which have arrived, and whether at their window, and when to look again.
    pub fn tick(&mut self, now: Instant) -> (Vec<(isize, bool)>, Option<Instant>) {
        let mut there = vec![];
        for f in &mut self.list {
            if f.near.is_some_and(|t| now >= t) {
                f.near = None;
                there.push((f.source, f.way == Way::Out));
            }
        }
        let old = self.list.len();
        while let Some(i) = self.list.iter().position(|f| f.gone.is_some_and(|t| now >= t)) {
            self.end(i);
        }
        if self.list.len() != old {
            self.commit();
        }
        (there, self.list.iter().flat_map(|f| [f.near, f.gone]).flatten().min())
    }

    fn find(&self, source: isize) -> Option<usize> {
        self.list.iter().position(|f| f.source == source)
    }
    fn commit(&mut self) -> bool {
        let ok = self.tree.as_ref().is_none_or(|t| unsafe { t.dev.Commit() }.is_ok());
        if !ok {
            self.list.clear();
            self.tree = None;
        }
        ok
    }
    fn send(&mut self, i: usize, now: Instant) -> bool {
        let f = &self.list[i];
        let ok = self.tree.as_ref().is_some_and(|t| f.play(t, now, &f.steps(now)).is_ok());
        if !ok {
            self.end(i);
        }
        self.commit() && ok
    }
    fn end(&mut self, i: usize) {
        let f = self.list.swap_remove(i);
        unsafe {
            let _ = DwmUnregisterThumbnail(f.id);
            if let Some(t) = &self.tree {
                let _ = t.host.RemoveVisual(&f.page);
            }
        }
    }
    fn add(&mut self, source: isize, at: Place, window: Place, seen: f32) -> Option<usize> {
        if self.tree.as_ref().is_none_or(|t| !t.valid()) {
            self.list.clear();
            self.tree = Tree::new(self.win);
        }
        let (win, from, t) = (self.win, HWND(source as _), self.tree.as_ref()?);
        let (plain, size) = sized(win, from)?;
        let picture = live(win, from, size, t);
        let made = picture.and_then(|(v, id)| {
            let made = || -> Result<_> {
                unsafe {
                    let page: IDCompositionVisual3 = t.dev.CreateVisual()?.cast()?;
                    let clip = t.dev.CreateRectangleClip()?;
                    let (scale, shift) = (t.dev.CreateScaleTransform()?, t.dev.CreateTranslateTransform()?);
                    let v: IDCompositionVisual2 = v.cast()?;
                    // The cut is on the outside, so it is in pixels of the screen however small the picture is.
                    let inner = t.dev.CreateVisual()?;
                    let both = t.dev.CreateTransformGroup(&[Some(scale.cast()?), Some(shift.cast()?)])?;
                    inner.SetTransform(&both)?;
                    inner.AddVisual(&v, false, None)?;
                    page.SetClip(&clip)?;
                    page.AddVisual(&inner, false, None)?;
                    t.host.AddVisual(&page, false, None)?;
                    Ok((page, clip, scale, shift))
                }
            };
            made()
                .inspect_err(|_| unsafe {
                    let _ = DwmUnregisterThumbnail(id);
                })
                .ok()
                .map(|m| (m, id))
        });
        unsafe {
            let _ = DwmUnregisterThumbnail(plain);
        }
        let ((page, clip, scale, shift), id) = made?;
        let now = Instant::now();
        self.list.push(Flight {
            source,
            id,
            full: (size.cx as f32, size.cy as f32),
            edge: window.edge,
            page,
            clip,
            scale,
            shift,
            vals: at.numbers().map(Moving::new),
            way: Way::Still,
            veil: (now, vec![(0.0, seen)]),
            near: None,
            gone: None,
        });
        Some(self.list.len() - 1)
    }
}
impl Drop for Flights {
    fn drop(&mut self) {
        self.clear();
    }
}

/// Send all five numbers off, the place with the size on the same side, or the edges would wobble.
fn head(f: &mut Flight, now: Instant, to: Place, how: smooth_motion::Pair, scale: f32) {
    let to = to.numbers();
    let turns = [2, 3].map(|i| f.vals[i].turning(now, to[i], 12.0 * scale));
    for (i, a) in f.vals.iter_mut().enumerate() {
        let (path, turn): (Path, _) = if matches!(i, 1 | 3) { (how.down, turns[1]) } else { (how.across, turns[0]) };
        a.go(now, to[i], path, turn, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_fills_the_shape_and_is_never_squeezed() {
        let (size, none) = ((1600.0, 900.0), (0.0, 0.0));
        let all = look([800.0, 450.0, 1600.0, 900.0, 8.0], size, none);
        assert_eq!((all.scale, all.at, all.seen), (1.0, (0.0, 0.0), rect(0.0, 0.0, 1600.0, 900.0)));
        let icon = look([500.0, 1000.0, 30.0, 30.0, 60.0], size, none);
        assert_eq!(icon.scale, 30.0 / 900.0);
        assert_eq!(icon.radius, 15.0, "not rounder than a circle");
        assert!((icon.at.0 + size.0 * icon.scale / 2.0 - 500.0).abs() < 1e-3, "the middle of it stays the middle");
        assert_eq!(look([800.0, 450.0, 1600.0, 500.0, 8.0], size, none).at.1, 200.0, "its top is always to be seen");
        // The edges to grab a window by are in the picture as well.
        let over = look([800.0, 450.0, 1600.0, 900.0, 0.0], size, (11.0, 11.0));
        assert_eq!((over.scale, over.at), (1.0, (-11.0, -11.0)));
    }
    #[test]
    fn it_never_lays_bare_what_it_covers() {
        assert_eq!(covering(520.0, 500.0, 10.0), 505.0);
        assert_eq!(covering(498.0, 500.0, 10.0), 498.0);
        assert_eq!(covering(300.0, 500.0, -400.0), 300.0, "still on its way");
    }
    #[test]
    fn it_shows_as_much_as_it_should() {
        let v = [(0.0, 1.0), (0.2, 1.0), (0.3, 0.0)];
        for (t, want) in [(0.0, 1.0), (0.1, 1.0), (0.25, 0.5), (0.3, 0.0), (9.0, 0.0)] {
            assert!((between(&v, t) - want).abs() < 1e-4, "{t}");
        }
    }
}
