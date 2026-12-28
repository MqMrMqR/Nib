//! World coordinates stay independent of the desktop origin, zoom and object pose.
use super::*;
use std::{
    collections::{HashMap, HashSet},
    sync::atomic::{AtomicU64, Ordering},
};

fn fresh() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub offset: Pt,
    pub scale: f32,
    angle: f32,
}
impl Default for Pose {
    fn default() -> Self {
        Self {
            offset: Pt::default(),
            scale: 1.,
            angle: 0.,
        }
    }
}
impl Pose {
    fn vector(self, Pt(x, y): Pt) -> Pt {
        let (s, c) = self.angle.sin_cos();
        Pt((c * x - s * y) * self.scale, (s * x + c * y) * self.scale)
    }
    fn apply(self, p: Pt) -> Pt {
        let q = self.vector(p);
        Pt(q.0 + self.offset.0, q.1 + self.offset.1)
    }
    pub fn inverse(self, p: Pt) -> Pt {
        Self {
            angle: -self.angle,
            scale: 1. / self.scale,
            ..Self::default()
        }
        .vector(Pt(p.0 - self.offset.0, p.1 - self.offset.1))
    }
    fn around(p: Pt, q: Pt, scale: f32, angle: f32) -> Self {
        let mut t = Self {
            scale,
            angle,
            ..Self::default()
        };
        let a = t.vector(p);
        t.offset = Pt(q.0 - a.0, q.1 - a.1);
        t
    }
    pub(super) fn then(self, after: Self) -> Self {
        Self {
            offset: after.apply(self.offset),
            scale: self.scale * after.scale,
            angle: self.angle + after.angle,
        }
    }
    pub(super) fn matrix(self, origin: Pt) -> Transform {
        let Pt(x, y) = self.vector(Pt(1., 0.));
        Transform::from_row(
            x,
            y,
            -y,
            x,
            self.offset.0 - origin.0,
            self.offset.1 - origin.1,
        )
    }
}
pub struct Media {
    pub frames: Vec<(f32, Pixmap)>,
    pub text: Option<String>,
}
impl Media {
    pub fn still(pic: Pixmap) -> Self {
        Self {
            frames: vec![(0., pic)],
            text: None,
        }
    }
    pub(super) fn frame(&self, age: f32) -> &Pixmap {
        if self.frames.len() == 1 {
            return &self.frames[0].1;
        }
        let clock = age % self.frames.last().unwrap().0;
        &self.frames[self
            .frames
            .partition_point(|(end, _)| *end <= clock)
            .min(self.frames.len() - 1)]
        .1
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    All,
    Copy,
    Cut,
    Paste,
    Duplicate,
    Delete,
    Group,
    Ungroup,
    Front,
    Back,
    Nudge(i32, i32),
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Box2(Pt, Pt);
impl Box2 {
    fn new(a: Pt, b: Pt) -> Self {
        Self(
            Pt(a.0.min(b.0), a.1.min(b.1)),
            Pt(a.0.max(b.0), a.1.max(b.1)),
        )
    }
    fn pad(self, d: f32) -> Self {
        Self(
            Pt(self.0 .0 - d, self.0 .1 - d),
            Pt(self.1 .0 + d, self.1 .1 + d),
        )
    }
    fn merge(self, b: Self) -> Self {
        Self(Self::new(self.0, b.0).0, Self::new(self.1, b.1).1)
    }
    fn center(self) -> Pt {
        Pt((self.0 .0 + self.1 .0) * 0.5, (self.0 .1 + self.1 .1) * 0.5)
    }
    fn corners(self) -> [Pt; 4] {
        let Self(Pt(x, y), Pt(u, v)) = self;
        [self.0, Pt(u, y), self.1, Pt(x, v)]
    }
    fn rotate(self) -> Pt {
        Pt(self.center().0, self.0 .1 - 26.)
    }
    fn overlaps(self, b: Self) -> bool {
        self.0 .0 <= b.1 .0 && self.0 .1 <= b.1 .1 && self.1 .0 >= b.0 .0 && self.1 .1 >= b.0 .1
    }
    fn contains(self, p: Pt) -> bool {
        self.overlaps(Self(p, p))
    }
    fn mapped(self, t: Pose) -> Self {
        Self::new(t.apply(self.0), t.apply(self.1))
    }
}
impl Mark {
    pub(super) fn next_id() -> u64 {
        fresh()
    }
    fn bounds(&self) -> Box2 {
        let point = |p| {
            let q = self.pose.apply(p);
            Box2(q, q)
        };
        if let Some(img) = &self.media {
            let pic = img.frame(0.);
            return Box2(Pt::default(), Pt(pic.width() as _, pic.height() as _))
                .corners()
                .map(point)
                .into_iter()
                .reduce(Box2::merge)
                .unwrap();
        }
        let mut b = self
            .contours()
            .into_iter()
            .flatten()
            .map(point)
            .reduce(Box2::merge)
            .unwrap();
        if self.style == Style::Liquid {
            for d in self.drops(self.age()) {
                b = b.merge(point(d.end));
            }
        }
        let margin = match self.style {
            Style::Neon | Style::Laser => 2.5,
            Style::Liquid => 1.6,
            _ => 0.6,
        };
        b.pad(self.width * self.pose.scale * margin)
    }
    pub(super) fn touches(&self, a: Pt, b: Pt, r: f32) -> bool {
        let (a, b, r) = (
            self.pose.inverse(a),
            self.pose.inverse(b),
            r / self.pose.scale,
        );
        if let Some(img) = &self.media {
            let pic = img.frame(0.);
            let rect = Box2(Pt::default(), Pt(pic.width() as _, pic.height() as _));
            let c = rect.corners();
            return rect.contains(a)
                || rect.contains(b)
                || (0..4).any(|i| near(a, b, c[i], c[(i + 1) % 4], r));
        }
        self.hit(a, b, r)
    }
}
#[derive(Clone, Copy)]
enum Handle {
    Move,
    Scale(Pt),
    Rotate(Pt),
    Marquee,
    Pan,
}
struct Drag {
    mode: Handle,
    start: Pt,
    last: Pt,
    original: Page,
    prior: HashSet<u64>,
    view: Pose,
}
#[derive(Default)]
pub(super) struct Selection {
    ids: HashSet<u64>,
    drag: Option<Drag>,
    copied: Option<(u32, Page)>,
}
fn extent<'a>(items: impl Iterator<Item = &'a Rc<Mark>>) -> Option<Box2> {
    items.map(|m| m.bounds()).reduce(Box2::merge)
}
impl Ink {
    pub fn dragging(&self) -> bool {
        self.selection.drag.is_some()
    }
    pub fn selection_len(&self) -> usize {
        self.selection.ids.len()
    }
    pub fn deselect(&mut self) {
        self.selection.ids.clear();
    }
    fn selected(&self) -> impl Iterator<Item = &Rc<Mark>> {
        self.marks
            .iter()
            .filter(|m| self.selection.ids.contains(&m.id))
    }
    pub fn selected_text(&self) -> Option<&str> {
        if self.selection_len() != 1 {
            return None;
        }
        self.selected().next()?.media.as_ref()?.text.as_deref()
    }
    pub(super) fn prune(&mut self) {
        self.selection
            .ids
            .retain(|id| self.marks.iter().any(|m| m.id == *id));
    }
    fn selection_box(&self) -> Option<Box2> {
        extent(self.selected()).map(|b| b.mapped(self.view).pad(7.))
    }
    fn expand(&mut self) {
        let groups: HashSet<_> = self.selected().filter_map(|m| m.group).collect();
        self.selection.ids.extend(
            self.marks
                .iter()
                .filter(|m| m.group.is_some_and(|g| groups.contains(&g)))
                .map(|m| m.id),
        );
    }
    pub fn zoom(&mut self, at: Pt, factor: f32) {
        if factor == 0. {
            self.view = Pose::default();
            return;
        }
        let zoom = (self.view.scale * factor).clamp(0.125, 8.);
        self.view = self
            .view
            .then(Pose::around(at, at, zoom / self.view.scale, 0.));
    }
    pub fn begin_edit(&mut self, pt: Pt, add: bool, pan: bool) {
        self.finish();
        let bounds = self.selection_box();
        let mut mode = None;
        if pan {
            mode = Some(Handle::Pan)
        } else if let Some(b) = bounds {
            let corners = b.corners();
            for (i, c) in corners.iter().enumerate() {
                if pt.distance(*c) <= 10. {
                    mode = Some(Handle::Scale(corners[(i + 2) % 4]));
                    break;
                }
            }
            if pt.distance(b.rotate()) < 11. {
                mode = Some(Handle::Rotate(b.center()))
            }
        }
        if mode.is_none() {
            let q = self.view.inverse(pt);
            if let Some(m) = self
                .marks
                .iter()
                .rev()
                .find(|m| m.touches(q, q, 5. / self.view.scale))
            {
                let (id, group) = (m.id, m.group);
                if add && self.selection.ids.contains(&id) {
                    for m in &self.marks {
                        if m.id == id || (group.is_some() && group == m.group) {
                            self.selection.ids.remove(&m.id);
                        }
                    }
                    return;
                }
                if !add && !self.selection.ids.contains(&id) {
                    self.deselect();
                }
                self.selection.ids.insert(id);
                self.expand();
                mode = Some(Handle::Move);
            } else if !add && bounds.is_some_and(|b| b.contains(pt)) {
                mode = Some(Handle::Move)
            } else if !add {
                self.deselect();
            }
        }
        self.selection.drag = Some(Drag {
            mode: mode.unwrap_or(Handle::Marquee),
            start: pt,
            last: pt,
            original: self.marks.clone(),
            prior: self.selection.ids.clone(),
            view: self.view,
        });
    }
    pub fn drag_edit(&mut self, pt: Pt, snap: bool) {
        let Some(d) = self.selection.drag.as_mut() else {
            return;
        };
        if d.last == pt {
            return;
        }
        d.last = pt;
        let (a, b) = (d.view.inverse(d.start), d.view.inverse(pt));
        let t = match d.mode {
            Handle::Pan => {
                self.view = d.view.then(Pose::around(d.start, pt, 1., 0.));
                return;
            }
            Handle::Marquee => {
                let area = Box2::new(a, b);
                self.selection.ids = d.prior.clone();
                self.selection.ids.extend(
                    self.marks
                        .iter()
                        .filter(|m| area.overlaps(m.bounds()))
                        .map(|m| m.id),
                );
                self.expand();
                return;
            }
            Handle::Move => Pose::around(a, b, 1., 0.),
            Handle::Scale(anchor) => {
                let pivot = d.view.inverse(anchor);
                let factor = (pivot.distance(b) / pivot.distance(a).max(0.01)).clamp(0.025, 40.);
                Pose::around(pivot, pivot, factor, 0.)
            }
            Handle::Rotate(anchor) => {
                let pivot = d.view.inverse(anchor);
                let arg = |q: Pt| (q.1 - pivot.1).atan2(q.0 - pivot.0);
                let mut angle = arg(b) - arg(a);
                if snap {
                    let step = std::f32::consts::PI / 12.;
                    angle = (angle / step).round() * step;
                }
                Pose::around(pivot, pivot, 1., angle)
            }
        };
        for m in &mut self.marks {
            if self.selection.ids.contains(&m.id) {
                if let Some(src) = d.original.iter().find(|o| o.id == m.id) {
                    if pt == d.start {
                        *m = src.clone();
                    } else {
                        Rc::make_mut(m).pose = src.pose.then(t);
                    }
                }
            }
        }
    }
    pub(super) fn end_edit(&mut self) {
        if let Some(mut d) = self.selection.drag.take() {
            d.original.retain(|m| !m.expired());
            if !Self::same(&d.original, &self.marks) {
                self.record(d.original);
            }
        }
    }
    pub fn edit(&mut self, cmd: Edit) {
        self.finish();
        if cmd == Edit::All {
            self.selection.ids = self.marks.iter().map(|m| m.id).collect();
            return;
        }
        if self.selected().next().is_none() {
            return;
        }
        let old = self.marks.clone();
        let ids = &self.selection.ids;
        match cmd {
            Edit::Delete => {
                self.marks.retain(|m| !ids.contains(&m.id));
                self.deselect();
            }
            Edit::Front | Edit::Back => self
                .marks
                .sort_by_key(|m| ids.contains(&m.id) == (cmd == Edit::Front)),
            Edit::Duplicate => {
                let copies = self.selected().cloned().collect();
                self.insert_copies(copies, Pt(22. / self.view.scale, 22. / self.view.scale));
            }
            Edit::Group | Edit::Ungroup => {
                if cmd == Edit::Group && ids.len() < 2 {
                    return;
                }
                let group = (cmd == Edit::Group).then(fresh);
                for m in &mut self.marks {
                    if ids.contains(&m.id) && m.group != group {
                        Rc::make_mut(m).group = group;
                    }
                }
            }
            Edit::Nudge(x, y) => {
                for m in &mut self.marks {
                    if ids.contains(&m.id) {
                        let p = &mut Rc::make_mut(m).pose.offset;
                        p.0 += x as f32 / self.view.scale;
                        p.1 += y as f32 / self.view.scale;
                    }
                }
            }
            _ => return,
        }
        if !Self::same(&old, &self.marks) {
            self.record(old);
        }
    }
    fn insert_copies(&mut self, copies: Page, delta: Pt) {
        let mut groups = HashMap::new();
        self.deselect();
        for src in copies {
            let mut m = (*src).clone();
            m.id = fresh();
            m.group = m.group.map(|g| *groups.entry(g).or_insert_with(fresh));
            m.pose.offset.0 += delta.0;
            m.pose.offset.1 += delta.1;
            m.released = Some(Instant::now());
            self.selection.ids.insert(m.id);
            self.marks.push(Rc::new(m));
        }
    }
    pub fn copy_selection(&mut self) -> bool {
        let Some(bounds) = extent(self.selected()).map(|v| v.pad(2.)) else {
            return false;
        };
        let Box2(Pt(x, y), Pt(u, v)) = bounds;
        if (u - x) * (v - y) > 32_000_000. {
            return false;
        }
        let Some(mut pic) = Pixmap::new((u - x).ceil() as _, (v - y).ceil() as _) else {
            return false;
        };
        for m in self.selected() {
            m.draw(&mut pic, Pt(x, y));
        }
        if let Some(sequence) = crate::media::put(pic) {
            self.selection.copied = Some((sequence, self.selected().cloned().collect()));
            true
        } else {
            false
        }
    }
    pub fn paste_local(&mut self, sequence: u32, at: Pt) -> bool {
        let Some((seq, copies)) = &self.selection.copied else {
            return false;
        };
        if sequence == 0 || sequence != *seq {
            return false;
        }
        let copies = copies.clone();
        let c = extent(copies.iter()).unwrap().center();
        let q = self.view.inverse(at);
        self.record(self.marks.clone());
        self.insert_copies(copies, Pt(q.0 - c.0, q.1 - c.1));
        true
    }
    pub fn insert(&mut self, media: Media, at: Pt, max: Pt, replace_text: bool) {
        self.finish();
        let pic = media.frame(0.);
        let (w, h) = (pic.width() as f32, pic.height() as f32);
        let fit = (max.0 / w).min(max.1 / h).min(1.);
        let mut m = Mark::new(Tool::Pen, 0, 0., Pt::default());
        m.pose = Pose::around(
            Pt(w / 2., h / 2.),
            self.view.inverse(at),
            fit / self.view.scale,
            0.,
        );
        m.media = Some(Rc::new(media));
        m.released = Some(Instant::now());
        self.record(self.marks.clone());
        if replace_text && self.selected_text().is_some() {
            let target = self
                .marks
                .iter_mut()
                .find(|old| self.selection.ids.contains(&old.id))
                .unwrap();
            Rc::make_mut(target).media = m.media;
        } else {
            self.deselect();
            self.selection.ids.insert(m.id);
            self.marks.push(Rc::new(m));
        }
    }
    pub fn handles(&self, pic: &mut Pixmap, origin: Pt) {
        let tr = Transform::from_translate(-origin.0, -origin.1);
        let blue = 0x1675ed;
        let outline = |pic: &mut Pixmap, Box2(Pt(x, y), Pt(u, v)): Box2, fill: bool| {
            if let Some(rect) = Rect::from_ltrb(x, y, u, v) {
                let path = PathBuilder::from_rect(rect);
                if fill {
                    pic.fill_path(&path, &paint(blue, 34), FillRule::Winding, tr, None);
                }
                pic.stroke_path(&path, &paint(0xffffff, 226), &stroke(3.5), tr, None);
                pic.stroke_path(&path, &paint(blue, 255), &stroke(1.7), tr, None);
            }
        };
        if let Some(b) = self.selection_box() {
            outline(pic, b, false);
            let Pt(x, y) = b.rotate();
            let mut path = PathBuilder::new();
            path.move_to(x, y);
            path.line_to(x, b.0 .1);
            pic.stroke_path(
                &path.finish().unwrap(),
                &paint(blue, 255),
                &stroke(2.),
                tr,
                None,
            );
            for pt in b.corners().into_iter().chain([b.rotate()]) {
                for (r, c) in [(6., blue), (4., 0xffffff)] {
                    if let Some(p) = PathBuilder::from_circle(pt.0, pt.1, r) {
                        pic.fill_path(&p, &paint(c, 255), FillRule::Winding, tr, None);
                    }
                }
            }
        }
        if let Some(Drag {
            mode: Handle::Marquee,
            start,
            last,
            ..
        }) = &self.selection.drag
        {
            outline(pic, Box2::new(*start, *last), true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn stroke(ink: &mut Ink, x: f32) {
        ink.start(Mark::new(Tool::Line, 0xffffff, 3., Pt(x, 40.)));
        ink.drag(Pt(x, 95.));
        ink.finish();
    }
    #[test]
    fn shift_select_group_duplicate_delete_and_history() {
        let mut ink = Ink::default();
        stroke(&mut ink, 15.);
        stroke(&mut ink, 135.);
        ink.begin_edit(Pt(15., 50.), false, false);
        ink.finish();
        ink.begin_edit(Pt(135., 70.), true, false);
        ink.finish();
        assert_eq!(ink.selection_len(), 2);
        ink.edit(Edit::Group);
        ink.deselect();
        ink.begin_edit(Pt(15., 50.), false, false);
        ink.drag_edit(Pt(25., 50.), false);
        ink.drag_edit(Pt(35., 55.), false);
        ink.finish();
        assert_eq!(ink.selection_len(), 2);
        assert_eq!(ink.marks[1].pose.offset, Pt(20., 5.));
        ink.undo();
        assert_eq!(ink.marks[1].pose, Pose::default());
        ink.redo();
        ink.edit(Edit::All);
        ink.edit(Edit::Duplicate);
        assert_eq!(ink.marks.len(), 4);
        assert_ne!(ink.marks[0].group, ink.marks[2].group);
        ink.edit(Edit::Ungroup);
        assert!(ink.marks[2].group.is_none());
        ink.edit(Edit::Back);
        assert!(ink.marks[0].group.is_none());
        ink.edit(Edit::Front);
        assert!(ink.marks[0].group.is_some());
        ink.edit(Edit::Delete);
        assert_eq!(ink.marks.len(), 2);
        ink.undo();
        assert_eq!(ink.marks.len(), 4);
    }
    #[test]
    fn imported_bitmap_rotation_resize_then_undo() {
        let mut ink = Ink::default();
        let mut pic = Pixmap::new(80, 40).unwrap();
        pic.fill(Color::from_rgba8(100, 50, 255, 255));
        ink.insert(Media::still(pic), Pt(150., 150.), Pt(500., 500.), false);
        let b = ink.selection_box().unwrap();
        ink.begin_edit(b.rotate(), false, false);
        ink.drag_edit(Pt(230., 150.), true);
        ink.finish();
        let mut pic = Pixmap::new(300, 300).unwrap();
        ink.settled(&mut pic, Pt::default());
        assert_eq!(pic.pixel(150, 180).unwrap().alpha(), 255);
        assert_eq!(pic.pixel(180, 150).unwrap().alpha(), 0);
        assert!(ink.marks[0].touches(Pt(150., 180.), Pt(150., 180.), 0.));
        let b = ink.selection_box().unwrap();
        ink.begin_edit(b.1, false, false);
        ink.drag_edit(Pt(b.1 .0 + 54., b.1 .1 + 94.), false);
        ink.finish();
        assert!((ink.marks[0].pose.scale - 2.).abs() < 0.001);
        ink.undo();
        assert_eq!(ink.marks[0].pose.scale, 1.);
        ink.undo();
        assert_eq!(ink.marks[0].pose.angle, 0.);
        ink.undo();
        assert!(ink.marks.is_empty());
    }
    #[test]
    fn pan_and_zoom_keep_hits_and_marquee_aligned() {
        let mut ink = Ink::default();
        stroke(&mut ink, 15.);
        stroke(&mut ink, 135.);
        ink.zoom(Pt(0., 0.), 2.);
        ink.begin_edit(Pt(50., 65.), false, true);
        ink.drag_edit(Pt(-70., 85.), false);
        ink.finish();
        ink.begin_edit(Pt(-90., 140.), false, false);
        ink.finish();
        assert_eq!(ink.selection_len(), 1);
        ink.deselect();
        ink.begin_edit(Pt(-120., 90.), false, false);
        ink.drag_edit(Pt(180., 300.), false);
        ink.finish();
        assert_eq!(ink.selection_len(), 2);
        ink.zoom(Pt(500., 500.), 0.);
        assert_eq!(ink.view, Pose::default());
        ink.undo();
        assert_eq!(ink.marks.len(), 1);
    }
}
