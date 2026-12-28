use crate::{native::*, settings::*, ui::DOCK};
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

pub fn place(win: &mut Window, pt: POINT, edge: usize) {
    win.center(DOCK, true, pt);
    let (r, _) = monitor(pt);
    let px = |n: i32| (win.scale * n as f32).round() as i32;
    let x = (pt.x - px(DOCK.0 / 2)).clamp(r.left, (r.right - px(DOCK.0)).max(r.left));
    let y = (pt.y - px(69)).clamp(r.top, (r.bottom - px(DOCK.1)).max(r.top));
    let (x, y) = match edge {
        1 => (x, r.top - px(24)),
        2 => (r.right - px(DOCK.0), y),
        3 => (x, r.bottom - px(DOCK.1)),
        _ => (r.left, y),
    };
    win.position(x, y);
}
pub fn over(win: &Window, pt: POINT) -> bool {
    let x = (pt.x - win.x) as f32 / win.scale;
    let y = (pt.y - win.y) as f32 / win.scale;
    (-10.0..DOCK.0 as f32 + 10.).contains(&x) && (-8.0..DOCK.1 as f32 + 15.).contains(&y)
}

pub struct AutoHide {
    pending: Option<(usize, i32, i32, Instant)>,
    last: Instant,
    latched: bool,
}
impl Default for AutoHide {
    fn default() -> Self {
        Self {
            pending: None,
            last: Instant::now(),
            latched: false,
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
            self.latched = false;
        }
        if visible && inside {
            self.last = now;
            self.pending = None;
            return Change::None;
        }
        if site.0 != 0 && !self.latched {
            if self.pending.is_none_or(|(e, x, y, _)| (e, x, y) != site) {
                self.pending = Some((site.0, site.1, site.2, now));
            }
            if now.duration_since(self.pending.unwrap().3)
                >= Duration::from_millis(REVEAL[s.reveal])
            {
                self.last = now;
                self.latched = true;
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
