use crate::{native::*, settings::*, ui::dock_size};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Show(usize),
    Hide,
    None,
}

pub fn edge_at(p: POINT, r: RECT, setting: usize) -> usize {
    let near = [
        p.y - r.top,
        r.right - 1 - p.x,
        r.bottom - 1 - p.y,
        p.x - r.left,
    ];
    for (i, distance) in near.iter().enumerate() {
        if (setting == 0 || setting == i + 1) && (0..3).contains(distance) {
            return i + 1;
        }
    }
    0
}

pub fn nearest(p: POINT, r: RECT) -> usize {
    [p.y - r.top, r.right - p.x, r.bottom - p.y, p.x - r.left]
        .into_iter()
        .enumerate()
        .min_by_key(|(_, d)| *d)
        .unwrap()
        .0
        + 1
}

pub fn place(win: &mut Window, pt: POINT, edge: usize) {
    let size = dock_size(edge);
    let r = bounds(pt);
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    win.scale = monitor(pt)
        .1
        .min(w as f32 / size.0 as f32)
        .min(h as f32 / size.1 as f32);
    let dx = w - (size.0 as f32 * win.scale).round() as i32;
    let dy = h - (size.1 as f32 * win.scale).round() as i32;
    let (x, y) = match edge {
        1 => (dx / 2, 0),
        2 => (dx, dy / 2),
        4 => (0, dy / 2),
        _ => (dx / 2, dy),
    };
    win.x = r.left + x;
    win.y = r.top + y;
}
pub fn over(win: &Window, pt: POINT, side: usize) -> bool {
    let x = (pt.x - win.x) as f32 / win.scale;
    let y = (pt.y - win.y) as f32 / win.scale;
    let (w, h) = dock_size(side);
    if x < -6. || y < -6. || x > w as f32 + 6. || y > h as f32 + 6. {
        return false;
    }
    match side {
        1 => y <= 78.,
        2 => x >= w as f32 - 78.,
        4 => x <= 78.,
        _ => y >= h as f32 - 78.,
    }
}
pub fn offset(side: usize, progress: f32) -> (i32, i32) {
    let d = ((1. - progress) * 75.).round() as i32;
    match side {
        1 => (0, -d),
        2 => (d, 0),
        4 => (-d, 0),
        _ => (0, d),
    }
}
pub struct Slide {
    from: f32,
    target: f32,
    start: Instant,
}
impl Default for Slide {
    fn default() -> Self {
        Self {
            from: 0.,
            target: 0.,
            start: Instant::now(),
        }
    }
}
impl Slide {
    pub fn set(&mut self, open: bool, now: Instant) {
        let target = if open { 1. } else { 0. };
        if self.target != target {
            self.from = self.value(now);
            self.start = now;
            self.target = target;
        }
    }
    pub fn value(&self, now: Instant) -> f32 {
        let t = (now.saturating_duration_since(self.start).as_secs_f32() / 0.185).min(1.);
        self.from + (self.target - self.from) * t * t * (3. - 2. * t)
    }
    pub fn animating(&self) -> bool {
        self.from != self.target
    }
    pub fn step(&mut self, now: Instant) -> f32 {
        let v = self.value(now);
        if (self.target - v).abs() < 0.0001 {
            self.from = self.target;
            return self.target;
        }
        v
    }
    // Shift the pixels inside a fixed, clipped window. Nothing leaks onto a neighbouring monitor.
    pub fn frame(&self, src: &tiny_skia::Pixmap, side: usize, progress: f32) -> tiny_skia::Pixmap {
        use tiny_skia::*;
        let mut p = Pixmap::new(src.width(), src.height()).unwrap();
        let (x, y) = offset(side, progress);
        p.draw_pixmap(
            x,
            y,
            src.as_ref(),
            &PixmapPaint {
                opacity: progress,
                ..Default::default()
            },
            Transform::identity(),
            None,
        );
        p
    }
}

pub struct AutoHide {
    pending: Option<(usize, i32, i32, Instant)>,
    last: Instant,
    latched: Option<(usize, i32, i32)>,
}
impl Default for AutoHide {
    fn default() -> Self {
        Self {
            pending: None,
            last: Instant::now(),
            latched: None,
        }
    }
}
impl AutoHide {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn tick(
        &mut self,
        s: &Settings,
        now: Instant,
        site: (usize, i32, i32),
        inside: bool,
        visible: bool,
    ) -> Change {
        if !s.auto_hide {
            return Change::None;
        }
        if site.0 == 0 {
            self.pending = None;
            self.latched = None;
        }
        if visible && (inside || self.latched == Some(site)) {
            self.last = now;
            self.pending = None;
            return Change::None;
        }
        if site.0 != 0 && self.latched != Some(site) {
            if self.pending.is_none_or(|(e, x, y, _)| (e, x, y) != site) {
                self.pending = Some((site.0, site.1, site.2, now));
            }
            if now.duration_since(self.pending.unwrap().3)
                >= Duration::from_millis(REVEAL[s.reveal])
            {
                self.last = now;
                self.latched = Some(site);
                self.pending = None;
                return Change::Show(site.0);
            }
        }
        if visible && now.duration_since(self.last) >= Duration::from_millis(HIDE[s.hide]) {
            return Change::Hide;
        }
        Change::None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reveal_and_hide_respect_delays() {
        let mut watch = AutoHide::default();
        let s = Settings {
            auto_hide: true,
            ..Default::default()
        };
        let now = Instant::now();
        let t = |ms| now + Duration::from_millis(ms);
        let zone = (4, -1920, 0);
        assert_eq!(watch.tick(&s, t(0), zone, false, false), Change::None);
        assert_eq!(watch.tick(&s, t(100), zone, false, false), Change::Show(4));
        assert_eq!(watch.tick(&s, t(1450), (0, 0, 0), true, true), Change::None);
        assert_eq!(
            watch.tick(&s, t(2500), (0, 0, 0), false, true),
            Change::None
        );
        assert_eq!(
            watch.tick(&s, t(2650), (0, 0, 0), false, true),
            Change::Hide
        );
    }
    #[test]
    fn slide_reverses_without_jumping() {
        let now = Instant::now();
        let mut s = Slide::default();
        s.set(true, now);
        let mid = now + Duration::from_millis(93);
        let value = s.step(mid);
        assert!((0.45..0.55).contains(&value));
        s.set(false, mid);
        assert_eq!(s.step(mid), value);
        assert_eq!(s.step(mid + Duration::from_millis(200)), 0.);
        assert!(!s.animating());
    }
    #[test]
    fn all_four_edges_and_negative_display() {
        let r = RECT {
            left: -1920,
            right: 0,
            top: 0,
            bottom: 1080,
        };
        for (x, y, e) in [(-400, 0, 1), (-1, 50, 2), (-60, 1079, 3), (-1919, 960, 4)] {
            assert_eq!(edge_at(POINT { x, y }, r, 0), e);
            assert_eq!(edge_at(POINT { x, y }, r, e), e);
            assert_eq!(edge_at(POINT { x, y }, r, e % 4 + 1), 0);
        }
    }
}
