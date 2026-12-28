use std::rc::Rc;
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

pub struct Mark {
    tool: Tool,
    width: f32,
    rgb: u32,
    points: Vec<Pt>,
}

impl Mark {
    pub fn new(tool: Tool, rgb: u32, width: f32, start: Pt) -> Self {
        Self {
            tool,
            rgb,
            width: if tool == Tool::Marker {
                (width * 4.).max(14.)
            } else {
                width
            },
            points: vec![start],
        }
    }
    pub fn extend(&mut self, p: Pt) {
        if self.points.last() == Some(&p) {
            return;
        }
        if !matches!(self.tool, Tool::Pen | Tool::Marker) {
            self.points.truncate(1);
        }
        self.points.push(p);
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
        if self.points.len() == 1 {
            return self.points[0].distance_to(a, b) <= radius;
        }
        self.contours()
            .iter()
            .any(|line| line.windows(2).any(|p| near(a, b, p[0], p[1], radius)))
    }

    pub fn draw(&self, surface: &mut Pixmap, origin: Pt) {
        let ink = paint(self.rgb, if self.tool == Tool::Marker { 100 } else { 255 });
        let transform = Transform::from_translate(-origin.0, -origin.1);
        if self.points.len() == 1 {
            let Pt(x, y) = self.points[0];
            if let Some(path) = PathBuilder::from_circle(x, y, self.width / 2.) {
                surface.fill_path(&path, &ink, FillRule::Winding, transform, None);
            }
            return;
        }
        let mut path = PathBuilder::new();
        for line in self.contours() {
            path.move_to(line[0].0, line[0].1);
            for (i, &Pt(x, y)) in line.iter().enumerate().skip(1) {
                if matches!(self.tool, Tool::Pen | Tool::Marker) && i + 1 < line.len() {
                    let p = line[i + 1];
                    path.quad_to(x, y, (x + p.0) / 2., (y + p.1) / 2.);
                } else {
                    path.line_to(x, y);
                }
            }
        }
        if let Some(path) = path.finish() {
            surface.stroke_path(&path, &ink, &stroke(self.width), transform, None);
        }
    }
}

type Page = Vec<Rc<Mark>>;
#[derive(Default)]
pub struct Ink {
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
            self.marks.retain(|s| !s.hit(last, p, radius));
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
        if let Some(mark) = self.draft.take() {
            if let Some(old) = self.previous.take() {
                if old.len() != self.marks.len() {
                    self.record(old);
                }
            } else {
                self.record(self.marks.clone());
                self.marks.push(Rc::new(mark));
            }
        }
    }
    pub fn undo(&mut self) {
        self.finish();
        if let Some(old) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.marks, old));
        }
    }
    pub fn redo(&mut self) {
        self.finish();
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.marks, next));
        }
    }
    pub fn clear(&mut self) {
        self.finish();
        if !self.marks.is_empty() {
            let old = std::mem::take(&mut self.marks);
            self.record(old);
        }
    }
    pub fn draw(&self, surface: &mut Pixmap, origin: Pt) {
        for m in &self.marks {
            m.draw(surface, origin);
        }
        self.draw_draft(surface, origin);
    }
    pub fn erasing(&self) -> bool {
        self.previous.is_some()
    }
    pub fn draw_draft(&self, surface: &mut Pixmap, origin: Pt) {
        if let Some(m) = &self.draft {
            if m.tool != Tool::Eraser {
                m.draw(surface, origin);
            }
        }
    }
}

pub fn board(surface: &mut Pixmap, scale: f32) {
    surface.fill(Color::from_rgba8(16, 62, 52, 255));
    let gap = (28. * scale).round() as usize;
    let w = surface.width() as usize;
    for y in (gap / 2..surface.height() as usize).step_by(gap) {
        for x in (gap / 2..w - 1).step_by(gap) {
            let i = (y * w + x) * 4;
            surface.data_mut()[i..i + 8].copy_from_slice(&[44, 88, 75, 255, 44, 88, 75, 255]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
