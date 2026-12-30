//! Live pictures of other windows, drawn by the window manager on top of everything else in ours.
use smooth_shapes::{rect, Rect};
use std::ffi::c_void;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::WindowsAndMessaging::IsWindow;
use windows_numerics::Matrix3x2;

const MAX_PARKED: usize = 64;

type Shared = unsafe extern "system" fn(HWND, HWND, u32, *const DWM_THUMBNAIL_PROPERTIES, *mut c_void, *mut *mut c_void, *mut isize) -> HRESULT;

/// Not in the documentation, but what the system's own window switcher is made of. Without it
/// the pictures still work, only their corners are square.
fn shared() -> Option<Shared> {
    unsafe {
        let f = GetProcAddress(GetModuleHandleW(w!("dwmapi.dll")).ok()?, PCSTR(147 as _))?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, Shared>(f))
    }
}

struct Tree {
    dev: IDCompositionDesktopDevice,
    host: IDCompositionVisual2,
    _target: IDCompositionTarget,
}

impl Tree {
    fn new(win: HWND) -> Option<Tree> {
        unsafe {
            (|| -> Result<Tree> {
                let dev: IDCompositionDesktopDevice = DCompositionCreateDevice2(None)?;
                let _target = dev.CreateTargetForHwnd(win, true)?;
                let host = dev.CreateVisual()?;
                _target.SetRoot(&host)?;
                Ok(Tree { dev, host, _target })
            })()
            .ok()
        }
    }
    fn valid(&self) -> bool {
        unsafe {
            match self.dev.cast::<IDCompositionDevice>() {
                Ok(d) => d.CheckDeviceState().is_ok_and(|ok| ok.as_bool()),
                Err(_) => true,
            }
        }
    }
}

pub struct Thumbs {
    win: HWND,
    tree: Option<Tree>,
    shown: Vec<Pic>,
    /// Warm hidden thumbnails kept alive across closes/hovers so previews do not reload every time.
    parked: Vec<Pic>,
    /// The last list applied on the current tree, including windows DWM refused to register.
    wanted: Vec<(isize, Rect)>,
    last_bounds: Option<Rect>,
}

struct Pic {
    source: isize,
    /// Original source window dimensions when this thumbnail was registered.
    src_size: (i32, i32),
    /// The place it was given, and the part of it that it fills.
    at: Rect,
    fills: Rect,
    /// Last applied local clip rect `[left, top, right, bottom]` inside `fills`.
    clip_rect: (f32, f32, f32, f32),
    id: isize,
    /// Only with rounded corners.
    page: Option<IDCompositionVisual2>,
    clip: Option<IDCompositionRectangleClip>,
}

#[derive(Debug, PartialEq)]
enum Recovery {
    /// Committed cleanly, or nothing needed DirectComposition.
    Done,
    /// Device failed on first try: drop it, build a fresh one, and try rounded thumbnails again.
    Rebuild,
    /// Still failing after a rebuild: drop it and fall back to plain DWM thumbnails.
    Plain,
}

fn after_commit(ok: bool, rebuilt: bool) -> Recovery {
    if ok {
        Recovery::Done
    } else if !rebuilt {
        Recovery::Rebuild
    } else {
        Recovery::Plain
    }
}

fn same_rect(a: Rect, b: Rect) -> bool {
    (a.x - b.x).abs() < 0.5 && (a.y - b.y).abs() < 0.5 && (a.w - b.w).abs() < 0.5 && (a.h - b.h).abs() < 0.5
}

fn same_list(a: &[(isize, Rect)], b: &[(isize, Rect)]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|((ha, ra), (hb, rb))| ha == hb && same_rect(*ra, *rb))
}

fn same_bounds(a: Option<Rect>, b: Option<Rect>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => same_rect(a, b),
        (None, None) => true,
        _ => false,
    }
}

fn settled(tree_valid: bool, wanted: &[(isize, Rect)], list: &[(isize, Rect)]) -> bool {
    tree_valid && same_list(wanted, list)
}

impl Thumbs {
    pub fn new(win: isize) -> Thumbs {
        Thumbs { win: HWND(win as _), tree: None, shown: vec![], parked: vec![], wanted: vec![], last_bounds: None }
    }
    /// Whether the composition device, if created, is still valid.
    pub fn healthy(&self) -> bool {
        self.tree.as_ref().is_none_or(Tree::valid)
    }
    fn tree(&mut self) -> Option<&Tree> {
        if !self.healthy() {
            self.tree = None;
        }
        if self.tree.is_none() {
            self.tree = Tree::new(self.win);
        }
        self.tree.as_ref()
    }
    /// Whether this exact list has already been applied on a healthy device.
    pub fn shows(&self, list: &[(isize, Rect)]) -> bool {
        settled(self.healthy(), &self.wanted, list)
    }
    /// Whether this exact list and clip bounds have already been applied on a healthy device.
    pub fn shows_in(&self, list: &[(isize, Rect)], bounds: Option<Rect>) -> bool {
        settled(self.healthy(), &self.wanted, list) && same_bounds(self.last_bounds, bounds)
    }
    /// Whether all requested windows already have a warm thumbnail cached on a healthy device.
    pub fn warm(&self, list: &[(isize, Rect)]) -> bool {
        !list.is_empty() && self.healthy() && list.iter().all(|(src, _)| self.shown.iter().chain(&self.parked).any(|p| p.source == *src && self.alive_same_size(p)))
    }
    /// Pre-registers live DWM thumbnails for all open windows into `parked` (hidden until needed)
    /// so hovering the bar or pressing Alt+Tab displays them instantly with zero reload flash.
    pub fn preload(&mut self, sources: &[isize], hint: (f32, f32), radius: f32) {
        if !self.healthy() {
            self.recover();
        }
        // Prune dead parked entries first.
        let mut parked = std::mem::take(&mut self.parked);
        let mut keep = Vec::with_capacity(parked.len());
        for p in parked.drain(..) {
            if self.alive_same_size(&p) && keep.len() < MAX_PARKED {
                keep.push(p);
            } else {
                self.drop_pic(p);
            }
        }
        self.parked = keep;

        let hint_rect = rect(0.0, 0.0, hint.0.max(32.0), hint.1.max(32.0));
        let mut added = false;
        for &src in sources.iter().take(MAX_PARKED) {
            if self.shown.iter().chain(&self.parked).any(|p| p.source == src) {
                continue;
            }
            if self.parked.len() >= MAX_PARKED {
                break;
            }
            if let Some(p) = self.add(src, hint_rect, radius, true) {
                self.set_visible(&p, false);
                self.parked.push(p);
                added = true;
            }
        }
        if added {
            if let Some(t) = &self.tree {
                if unsafe { t.dev.Commit() }.is_err() {
                    self.recover();
                }
            }
        }
    }
    /// Drop the composition device so the next preview builds a fresh one after a display or DWM reset.
    pub fn recover(&mut self) {
        self.wanted.clear();
        self.last_bounds = None;
        for p in std::mem::take(&mut self.shown).into_iter().chain(std::mem::take(&mut self.parked)) {
            self.drop_pic(p);
        }
        self.tree = None;
    }
    /// Show exactly these windows at these places, in pixels of our window. Each is fitted inside its place.
    pub fn show(&mut self, list: &[(isize, Rect)], radius: f32) {
        self.show_in(list, radius, None);
    }
    /// Show exactly these windows at these places, optionally clipped to the live glass panel bounds so
    /// thumbnails never spill outside a moving or resizing frame.
    pub fn show_in(&mut self, list: &[(isize, Rect)], radius: f32, bounds: Option<Rect>) {
        if !self.healthy() {
            self.recover();
        }
        if same_list(&self.wanted, list) && same_bounds(self.last_bounds, bounds) {
            return;
        }
        self.apply(list, radius, true, bounds);
        let mut rebuilt = false;
        loop {
            let ok = self.tree.as_ref().is_none_or(|t| unsafe { t.dev.Commit() }.is_ok());
            match after_commit(ok, rebuilt) {
                Recovery::Done => break,
                Recovery::Rebuild => {
                    rebuilt = true;
                    self.recover();
                    self.apply(list, radius, true, bounds);
                }
                Recovery::Plain => {
                    self.recover();
                    self.apply(list, radius, false, bounds);
                    break;
                }
            }
        }
        self.wanted.clear();
        self.wanted.extend_from_slice(list);
        self.last_bounds = bounds;
    }
    fn alive_same_size(&self, p: &Pic) -> bool {
        unsafe {
            if !IsWindow(Some(HWND(p.source as _))).as_bool() {
                return false;
            }
            let size = DwmQueryThumbnailSourceSize(p.id).unwrap_or_default();
            size.cx > 0 && size.cy > 0 && (size.cx - p.src_size.0).abs() <= 2 && (size.cy - p.src_size.1).abs() <= 2
        }
    }
    fn reusable(&self, p: &Pic, source: isize, rounded: bool) -> bool {
        p.source == source && p.page.is_some() == rounded && self.alive_same_size(p)
    }
    fn apply(&mut self, list: &[(isize, Rect)], radius: f32, rounded: bool, bounds: Option<Rect>) {
        let mut old = std::mem::take(&mut self.shown);
        let mut parked = std::mem::take(&mut self.parked);
        // Attach/update everything needed first before hiding stale entries so one Commit() swaps atomically with no blink.
        for (source, at) in list {
            let reused = if let Some(i) = old.iter().position(|p| self.reusable(p, *source, rounded)) {
                Some(old.remove(i).fit_in(*at, radius, bounds))
            } else if let Some(i) = parked.iter().position(|p| self.reusable(p, *source, rounded)) {
                let pic = parked.remove(i).fit_in(*at, radius, bounds);
                self.set_visible(&pic, true);
                Some(pic)
            } else {
                None
            };
            let pic = reused.or_else(|| self.add(*source, *at, radius, rounded).map(|p| p.fit_in(*at, radius, bounds)));
            self.shown.extend(pic);
        }
        // Keep still-alive old thumbnails warm in `parked`; unregister dead ones or overflow past MAX_PARKED.
        for p in old {
            if unsafe { IsWindow(Some(HWND(p.source as _))).as_bool() } {
                self.set_visible(&p, false);
                parked.insert(0, p);
            } else {
                self.drop_pic(p);
            }
        }
        let mut keep = Vec::with_capacity(parked.len().min(MAX_PARKED));
        for p in parked {
            let alive = unsafe { IsWindow(Some(HWND(p.source as _))).as_bool() };
            if alive && keep.len() < MAX_PARKED {
                keep.push(p);
            } else {
                self.drop_pic(p);
            }
        }
        self.parked = keep;
    }
    fn set_visible(&self, p: &Pic, visible: bool) {
        unsafe {
            match (&p.page, &self.tree) {
                (Some(v), Some(t)) => {
                    if visible {
                        let _ = t.host.AddVisual(v, false, None);
                    } else {
                        let _ = t.host.RemoveVisual(v);
                    }
                }
                (None, _) => {
                    let props = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_VISIBLE, fVisible: visible.into(), ..Default::default() };
                    let _ = DwmUpdateThumbnailProperties(p.id, &props);
                }
                _ => {}
            }
        }
    }
    /// Whether any of these windows is on show.
    pub fn any(&self, list: &[(isize, Rect)]) -> bool {
        self.shown.iter().any(|p| list.iter().any(|l| l.0 == p.source))
    }
    pub fn clear(&mut self) {
        self.wanted.clear();
        self.last_bounds = None;
        if self.shown.is_empty() {
            if !self.healthy() {
                self.recover();
            }
            return;
        }
        let old = std::mem::take(&mut self.shown);
        let mut parked = std::mem::take(&mut self.parked);
        for p in old {
            if unsafe { IsWindow(Some(HWND(p.source as _))).as_bool() } {
                self.set_visible(&p, false);
                parked.insert(0, p);
            } else {
                self.drop_pic(p);
            }
        }
        let mut keep = Vec::with_capacity(parked.len().min(MAX_PARKED));
        for p in parked {
            let alive = unsafe { IsWindow(Some(HWND(p.source as _))).as_bool() };
            if alive && keep.len() < MAX_PARKED {
                keep.push(p);
            } else {
                self.drop_pic(p);
            }
        }
        self.parked = keep;
        if let Some(t) = &self.tree {
            if !t.valid() || unsafe { t.dev.Commit() }.is_err() {
                self.recover();
            }
        }
    }
    fn drop_pic(&self, p: Pic) {
        unsafe {
            let _ = DwmUnregisterThumbnail(p.id);
            if let (Some(v), Some(t)) = (p.page, &self.tree) {
                let _ = t.host.RemoveVisual(&v);
            }
        }
    }
    fn add(&mut self, src: isize, at: Rect, radius: f32, rounded: bool) -> Option<Pic> {
        let win = self.win;
        let source = HWND(src as _);
        unsafe {
            let plain = DwmRegisterThumbnail(win, source).ok()?;
            let size = DwmQueryThumbnailSourceSize(plain).unwrap_or_default();
            if size.cx <= 0 || size.cy <= 0 {
                let _ = DwmUnregisterThumbnail(plain);
                return None;
            }
            let (w, h) = (size.cx as f32, size.cy as f32);
            let k = (at.w / w).min(at.h / h).min(1.0);
            let q = at.center((w * k).round().max(1.0), (h * k).round().max(1.0));
            let q = rect(q.x.round(), q.y.round(), q.w, q.h);
            let whole = RECT { left: 0, top: 0, right: size.cx, bottom: size.cy };
            if rounded {
                if let (Some(f), Some(t)) = (shared(), self.tree()) {
                    const ENABLE_3D: u32 = 0x400_0000;
                    // Windows makes it small. Shrunk by the compositor, text loses whole rows of pixels.
                    let p = DWM_THUMBNAIL_PROPERTIES {
                        dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY | ENABLE_3D,
                        rcDestination: RECT { left: 0, top: 0, right: q.w as i32, bottom: q.h as i32 },
                        rcSource: whole,
                        opacity: 255,
                        fVisible: true.into(),
                        ..Default::default()
                    };
                    let (mut v, mut id) = (std::ptr::null_mut(), 0isize);
                    if f(win, source, 2, &p, t.dev.as_raw(), &mut v, &mut id).is_ok() && !v.is_null() {
                        let v = IUnknown::from_raw(v);
                        if let Ok((page, clip)) = place(t, &v, q, radius) {
                            let _ = DwmUnregisterThumbnail(plain);
                            return Some(Pic { source: src, src_size: (size.cx, size.cy), at, fills: q, clip_rect: (0.0, 0.0, q.w, q.h), id, page: Some(page), clip: Some(clip) });
                        }
                        let _ = DwmUnregisterThumbnail(id);
                    }
                }
            }
            let p = Pic { source: src, src_size: (size.cx, size.cy), at, fills: q, clip_rect: (0.0, 0.0, q.w, q.h), id: plain, page: None, clip: None };
            p.put();
            Some(p)
        }
    }
}

impl Pic {
    /// Repositions, resizes, and optionally clips an existing live DWM thumbnail in place
    /// (no unregister/reload flash). When only position changes, skips `DwmUpdateThumbnailProperties`
    /// and clip updates so moving previews stay locked to the glass frame at full compositor rate.
    fn fit_in(mut self, at: Rect, radius: f32, bounds: Option<Rect>) -> Pic {
        let (sw, sh) = (self.src_size.0 as f32, self.src_size.1 as f32);
        let k = (at.w / sw).min(at.h / sh).min(1.0);
        let q = at.center((sw * k).round().max(1.0), (sh * k).round().max(1.0));
        let q = rect(q.x.round(), q.y.round(), q.w, q.h);
        let size_changed = (self.fills.w - q.w).abs() >= 1.0 || (self.fills.h - q.h).abs() >= 1.0;
        let next_clip = match bounds {
            Some(b) => ((b.x - q.x).clamp(0.0, q.w), (b.y - q.y).clamp(0.0, q.h), (b.right() - q.x).clamp(0.0, q.w), (b.bottom() - q.y).clamp(0.0, q.h)),
            None => (0.0, 0.0, q.w, q.h),
        };
        let clip_changed = size_changed
            || (self.clip_rect.0 - next_clip.0).abs() >= 0.5
            || (self.clip_rect.1 - next_clip.1).abs() >= 0.5
            || (self.clip_rect.2 - next_clip.2).abs() >= 0.5
            || (self.clip_rect.3 - next_clip.3).abs() >= 0.5;
        self.fills = q;
        self.at = at;
        self.clip_rect = next_clip;
        unsafe {
            match (&self.page, &self.clip) {
                (Some(v), Some(clip)) => {
                    if size_changed {
                        let p = DWM_THUMBNAIL_PROPERTIES {
                            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE,
                            rcDestination: RECT { left: 0, top: 0, right: q.w as i32, bottom: q.h as i32 },
                            fVisible: true.into(),
                            ..Default::default()
                        };
                        let _ = DwmUpdateThumbnailProperties(self.id, &p);
                        let _ = clip.SetTopLeftRadiusX2(radius);
                        let _ = clip.SetTopLeftRadiusY2(radius);
                        let _ = clip.SetTopRightRadiusX2(radius);
                        let _ = clip.SetTopRightRadiusY2(radius);
                        let _ = clip.SetBottomLeftRadiusX2(radius);
                        let _ = clip.SetBottomLeftRadiusY2(radius);
                        let _ = clip.SetBottomRightRadiusX2(radius);
                        let _ = clip.SetBottomRightRadiusY2(radius);
                    }
                    if clip_changed {
                        let _ = clip.SetLeft2(next_clip.0);
                        let _ = clip.SetTop2(next_clip.1);
                        let _ = clip.SetRight2(next_clip.2);
                        let _ = clip.SetBottom2(next_clip.3);
                    }
                    let _ = v.SetTransform2(&Matrix3x2::translation(q.x, q.y));
                }
                _ => self.put(),
            }
        }
        self
    }
    fn put(&self) {
        let q = self.fills;
        unsafe {
            let _ = match &self.page {
                Some(v) => v.SetTransform2(&Matrix3x2::translation(q.x, q.y)),
                None => {
                    let to = RECT { left: q.x as i32, top: q.y as i32, right: q.right() as i32, bottom: q.bottom() as i32 };
                    let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION, rcDestination: to, fVisible: true.into(), ..Default::default() };
                    DwmUpdateThumbnailProperties(self.id, &p)
                }
            };
        }
    }
}

fn place(t: &Tree, v: &IUnknown, at: Rect, radius: f32) -> Result<(IDCompositionVisual2, IDCompositionRectangleClip)> {
    unsafe {
        let v: IDCompositionVisual2 = v.cast()?;
        let clip = t.dev.CreateRectangleClip()?;
        clip.SetLeft2(0.0)?;
        clip.SetTop2(0.0)?;
        clip.SetRight2(at.w)?;
        clip.SetBottom2(at.h)?;
        clip.SetTopLeftRadiusX2(radius)?;
        clip.SetTopLeftRadiusY2(radius)?;
        clip.SetTopRightRadiusX2(radius)?;
        clip.SetTopRightRadiusY2(radius)?;
        clip.SetBottomLeftRadiusX2(radius)?;
        clip.SetBottomLeftRadiusY2(radius)?;
        clip.SetBottomRightRadiusX2(radius)?;
        clip.SetBottomRightRadiusY2(radius)?;
        let page = t.dev.CreateVisual()?;
        page.SetTransform2(&Matrix3x2::translation(at.x, at.y))?;
        page.SetClip(&clip)?;
        page.AddVisual(&v, false, None)?;
        t.host.AddVisual(&page, false, None)?;
        Ok((page, clip))
    }
}

impl Drop for Thumbs {
    fn drop(&mut self) {
        self.recover();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commit_failure_rebuilds_once_then_falls_back_to_plain() {
        assert_eq!(after_commit(true, false), Recovery::Done);
        assert_eq!(after_commit(true, true), Recovery::Done);
        assert_eq!(after_commit(false, false), Recovery::Rebuild);
        assert_eq!(after_commit(false, true), Recovery::Plain);
    }

    #[test]
    fn settled_list_requires_a_healthy_device_and_matching_targets() {
        let a = [(1, rect(0.0, 0.0, 100.0, 60.0))];
        let jitter = [(1, rect(0.2, -0.3, 100.2, 59.8))];
        let b = [(2, rect(0.0, 0.0, 100.0, 60.0))];
        assert!(settled(true, &a, &a));
        assert!(settled(true, &a, &jitter), "sub-pixel jitter must not trigger a reload");
        assert!(!settled(false, &a, &a), "a lost device must rebuild even for the same list");
        assert!(!settled(true, &a, &b));
        assert!(!settled(true, &[], &a));
    }
}
