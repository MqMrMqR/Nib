use crate::settings::*;
use std::{rc::Rc, time::Instant};
#[path = "editor.rs"]
mod editor;
#[path = "effects.rs"]
mod effects;
pub use editor::*;
use tiny_skia::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Pen,
    Marker,
    Line,
    Arrow,
    Rectangle,
    Oval,
    Eraser,
}
pub const TOOLS: [Tool; 7] = [
    Tool::Pen,
    Tool::Marker,
    Tool::Line,
    Tool::Arrow,
    Tool::Rectangle,
    Tool::Oval,
    Tool::Eraser,
];
pub const PALETTE: [u32; 8] = [
    0xffd257, 0xff7066, 0x66efbf, 0x62bbff, 0xda96ff, 0xff97c1, 0xffffff, 0x171d23,
];
pub const WIDTHS: [u8; 6] = [2, 4, 6, 9, 14, 22];

pub fn paint(rgb: u32, alpha: u8) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8((rgb >> 16) as _, (rgb >> 8) as _, rgb as _, alpha);
    paint
}

pub fn stroke(width: f32) -> Stroke {
    Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pt(pub f32, pub f32);
impl Pt {
    fn distance(self, b: Pt) -> f32 {
        (self.0 - b.0).hypot(self.1 - b.1)
    }
    fn distance_to(self, a: Pt, b: Pt) -> f32 {
        let (x, y) = (b.0 - a.0, b.1 - a.1);
        let t =
            (((self.0 - a.0) * x + (self.1 - a.1) * y) / (x * x + y * y).max(0.0001)).clamp(0., 1.);
        self.distance(Pt(a.0 + x * t, a.1 + y * t))
    }
}

fn near(a: Pt, b: Pt, c: Pt, d: Pt, r: f32) -> bool {
    fn side(a: Pt, b: Pt, c: Pt) -> f32 {
        (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
    }
    (side(a, b, c) * side(a, b, d) < 0. && side(c, d, a) * side(c, d, b) < 0.)
        || a.distance_to(c, d) <= r
        || b.distance_to(c, d) <= r
        || c.distance_to(a, b) <= r
        || d.distance_to(a, b) <= r
}

#[derive(Clone)]
pub struct Mark {
    id: u64,
    group: Option<u64>,
    pose: Pose,
    media: Option<Rc<Media>>,
    tool: Tool,
    width: f32,
    rgb: u32,
    points: Vec<Pt>,
    style: Style,
    opacity: u8,
    smooth: bool,
    life: f32,
    speed: f32,
    started: Instant,
    released: Option<Instant>,
    stamps: Vec<f32>,
}

impl Mark {
    pub fn new(tool: Tool, rgb: u32, width: f32, start: Pt) -> Self {
        Self {
            id: Self::next_id(),
            group: None,
            pose: Pose::default(),
            media: None,
            tool,
            rgb,
            width: if tool == Tool::Marker {
                (width * 4.).max(14.)
            } else {
                width
            },
            points: vec![start],
            style: Style::Solid,
            opacity: 100,
            smooth: true,
            life: 5.,
            speed: 1.,
            started: Instant::now(),
            released: None,
            stamps: vec![0.],
        }
    }
    pub fn styled(mut self, s: &Settings) -> Self {
        self.style = s.style;
        self.opacity = s.opacity;
        self.smooth = s.smooth;
        self.life = TIMES[s.lifetime] as f32;
        self.speed = SPEEDS[s.speed];
        self
    }
    pub fn extend(&mut self, p: Pt) {
        if self.points.last() == Some(&p) {
            return;
        }
        if !matches!(self.tool, Tool::Pen | Tool::Marker) {
            self.points.truncate(1);
            self.stamps.truncate(1);
        }
        self.points.push(p);
        self.stamps.push(self.started.elapsed().as_secs_f32());
    }

    // The same contours drive rasterization and stroke erasing, including arrowheads.
    fn contours(&self) -> Vec<Vec<Pt>> {
        let a = self.points[0];
        let b = *self.points.last().unwrap();
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        match self.tool {
            Tool::Rectangle => vec![vec![a, Pt(a.0, b.1), b, Pt(b.0, a.1), a]],
            Tool::Oval => {
                let count = ((dx.abs() + dy.abs()) as usize / 4).clamp(32, 512);
                vec![(0..=count)
                    .map(|i| {
                        let t = std::f32::consts::TAU * i as f32 / count as f32;
                        Pt(
                            a.0 + dx * 0.5 * (1. + t.cos()),
                            a.1 + dy * 0.5 * (1. + t.sin()),
                        )
                    })
                    .collect()]
            }
            Tool::Arrow => {
                let f = 0.45_f32.min((self.width * 4.).max(14.) / dx.hypot(dy).max(1.));
                let wing = |s: f32| Pt(b.0 - f * (dx + s * dy), b.1 - f * (dy - s * dx));
                vec![vec![a, b], vec![wing(0.56), b, wing(-0.56)]]
            }
            _ => vec![self.points.clone()],
        }
    }

    fn hit(&self, a: Pt, b: Pt, r: f32) -> bool {
        let radius = r + self.width / 2.;
        if self.style == Style::Liquid && self.drops(self.age()).iter().any(|d| d.hit(a, b, radius))
        {
            return true;
        }
        if self.points.len() == 1 {
            return self.points[0].distance_to(a, b) <= radius;
        }
        self.contours()
            .iter()
            .any(|line| line.windows(2).any(|p| near(a, b, p[0], p[1], radius)))
    }
}

type Page = Vec<Rc<Mark>>;
#[derive(Default)]
pub struct Ink {
    pub view: Pose,
    pub free: bool,
    selection: editor::Selection,
    marks: Page,
    undo: Vec<Page>,
    redo: Vec<Page>,
    draft: Option<Mark>,
    previous: Option<Page>,
}

impl Ink {
    pub fn active(&self) -> bool {
        self.draft.is_some()
    }
    pub fn moving(&self) -> bool {
        self.marks.iter().any(|m| m.moving())
            || self.draft.as_ref().is_some_and(|m| m.style == Style::Laser)
    }
    pub fn expire(&mut self) -> bool {
        let len = self.marks.len();
        self.marks.retain(|m| !m.expired());
        if self.marks.len() == len {
            return false;
        }
        self.prune();
        for history in [&mut self.undo, &mut self.redo] {
            for page in history.iter_mut() {
                page.retain(|m| !m.expired());
            }
            history.dedup_by(|a, b| Self::same(a, b));
            while history.last().is_some_and(|p| Self::same(p, &self.marks)) {
                history.pop();
            }
        }
        true
    }
    fn same(a: &Page, b: &Page) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(a, b)| Rc::ptr_eq(a, b))
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn start(&mut self, mark: Mark) {
        self.finish();
        let p = mark.points[0];
        self.draft = Some(mark);
        self.drag(p);
    }
    pub fn drag(&mut self, p: Pt) {
        let Some(mark) = &mut self.draft else { return };
        if mark.tool == Tool::Eraser {
            let last = *mark.points.last().unwrap();
            let radius = mark.width.max(10.);
            if self.previous.is_none() {
                self.previous = Some(self.marks.clone());
            }
            self.marks
                .retain(|s| !s.touches(last, p, radius / self.view.scale));
        }
        mark.extend(p);
    }
    fn record(&mut self, old: Page) {
        self.redo.clear();
        self.undo.push(old);
        if self.undo.len() > 128 {
            self.undo.remove(0);
        }
    }
    pub fn finish(&mut self) {
        self.end_edit();
        if let Some(mut mark) = self.draft.take() {
            if let Some(old) = self.previous.take() {
                if old.len() != self.marks.len() {
                    self.record(old);
                }
            } else {
                self.record(self.marks.clone());
                mark.released = Some(Instant::now());
                self.marks.push(Rc::new(mark));
            }
        }
    }
    pub fn undo(&mut self) {
        self.finish();
        self.deselect();
        Self::step(&mut self.marks, &mut self.undo, &mut self.redo);
    }
    pub fn redo(&mut self) {
        self.finish();
        self.deselect();
        Self::step(&mut self.marks, &mut self.redo, &mut self.undo);
    }
    fn step(page: &mut Page, from: &mut Vec<Page>, to: &mut Vec<Page>) {
        page.retain(|m| !m.expired());
        while let Some(mut old) = from.pop() {
            old.retain(|m| !m.expired());
            if Self::same(page, &old) {
                continue;
            }
            to.push(std::mem::replace(page, old));
            break;
        }
    }
    pub fn clear(&mut self) {
        self.finish();
        if !self.marks.is_empty() {
            self.deselect();
            let old = std::mem::take(&mut self.marks);
            self.record(old);
        }
    }
    pub fn settled(&self, surface: &mut Pixmap, origin: Pt) {
        for m in &self.marks {
            m.draw_with(surface, origin, self.view);
        }
    }
    #[cfg(test)]
    pub fn draw(&self, surface: &mut Pixmap, origin: Pt) {
        self.settled(surface, origin);
        self.draw_draft(surface, origin);
    }
    pub fn erasing(&self) -> bool {
        self.previous.is_some()
    }
    pub fn draw_draft(&self, surface: &mut Pixmap, origin: Pt) {
        if let Some(m) = &self.draft {
            if m.tool != Tool::Eraser {
                m.draw_with(surface, origin, self.view);
            }
        }
    }
}

#[cfg(test)]
pub fn board(surface: &mut Pixmap, scale: f32) {
    paper(surface, scale, &Settings::default())
}
pub const PAPERS: [u32; 4] = [0x103e34, 0x192841, 0x16181e, 0xfaf4e5];
pub fn paper(surface: &mut Pixmap, scale: f32, s: &Settings) {
    let c = PAPERS[s.board_paper];
    surface.fill(Color::from_rgba8(
        (c >> 16) as u8,
        (c >> 8) as u8,
        c as u8,
        255,
    ));
    if !s.grid {
        return;
    }
    let dot = match s.board_paper {
        0 => [44, 88, 75, 255],
        1 => [56, 76, 101, 255],
        2 => [54, 57, 62, 255],
        _ => [206, 201, 187, 255],
    };
    let gap = (28. * scale).round() as usize;
    let w = surface.width() as usize;
    for y in (gap / 2..surface.height() as usize).step_by(gap) {
        for x in (gap / 2..w - 1).step_by(gap) {
            let i = (y * w + x) * 4;
            surface.data_mut()[i..i + 4].copy_from_slice(&dot);
            surface.data_mut()[i + 4..i + 8].copy_from_slice(&dot);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn expired_fade_does_not_consume_an_undo_step() {
        let mut ink = Ink::default();
        draw(&mut ink, Tool::Pen, Pt(0., 1.), Pt(10., 20.));
        let mut m = Mark::new(Tool::Pen, 0xffffff, 4., Pt(0., 0.));
        m.style = Style::Fade;
        m.life = 0.;
        ink.start(m);
        ink.finish();
        assert!(ink.expire());
        ink.undo();
        assert!(ink.marks.is_empty());
        ink.redo();
        assert_eq!(ink.marks.len(), 1);
        assert!(!ink.can_redo());
    }
    fn draw(ink: &mut Ink, tool: Tool, a: Pt, b: Pt) {
        ink.start(Mark::new(tool, 0xff4400, 4., a));
        ink.drag(b);
        ink.finish();
    }
    #[test]
    fn one_drag_erases_both_even_between_mouse_samples() {
        let mut ink = Ink::default();
        for x in [40., 100.] {
            draw(&mut ink, Tool::Line, Pt(x, 0.), Pt(x, 100.));
        }
        draw(&mut ink, Tool::Eraser, Pt(0., 50.), Pt(150., 50.));
        assert!(ink.marks.is_empty());
        ink.undo();
        assert_eq!(ink.marks.len(), 2);
        ink.clear();
        ink.undo();
        assert_eq!(ink.marks.len(), 2);
        ink.redo();
        assert!(ink.marks.is_empty());
        ink.undo();
        draw(&mut ink, Tool::Arrow, Pt(0., 0.), Pt(0., 20.));
        assert!(!ink.can_redo());
    }
    #[test]
    fn hollow_shapes_do_not_erase_from_the_center() {
        for t in [Tool::Oval, Tool::Rectangle] {
            let mut ink = Ink::default();
            draw(&mut ink, t, Pt(100., 100.), Pt(0., 0.));
            draw(&mut ink, Tool::Eraser, Pt(50., 50.), Pt(50., 50.));
            assert_eq!(ink.marks.len(), 1);
            draw(&mut ink, Tool::Eraser, Pt(100., 50.), Pt(100., 50.));
            assert!(ink.marks.is_empty());
        }
    }
    #[test]
    fn marker_alpha_dot_and_negative_display_origin() {
        let mut ink = Ink::default();
        draw(&mut ink, Tool::Marker, Pt(-80., 10.), Pt(-20., 10.));
        let mut pic = Pixmap::new(100, 40).unwrap();
        ink.draw(&mut pic, Pt(-100., 0.));
        assert_eq!(pic.pixel(50, 10).unwrap().alpha(), 100);
        draw(&mut ink, Tool::Pen, Pt(-25., 30.), Pt(-25., 30.));
        ink.draw(&mut pic, Pt(-100., 0.));
        assert_eq!(pic.pixel(75, 30).unwrap().alpha(), 255);
    }
}
