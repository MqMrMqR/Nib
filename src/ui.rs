use crate::{ink::*, settings::*};
use fontdue::Font;
use std::{fs, path::PathBuf};
use tiny_skia::*;

const FOREST: u32 = 0x11382f;
const CREAM: u32 = 0xfff9e9;
const YELLOW: u32 = 0xffd562;
const MINT: u32 = 0x87e8c3;
const QUIET: u32 = 0x527066;
pub const DOCK: (i32, i32) = (1032, 110);
pub const PANEL: (i32, i32) = (970, 660);
#[path = "panel.rs"]
mod panel;
pub use panel::{Adjust, Panel, Tab, PAD};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Pointer,
    Draw,
    Board,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Run(Action),
    Tool(Tool),
    Chalk(usize),
    Size,
    Move,
    Guide,
    Tab(Tab),
    SetStyle(Style),
    SetWidth(usize),
    Tune(Adjust, i32),
    AutoHide,
    Launch,
    ResetPalette,
    Edge(usize),
    Paper(usize),
    Grid,
    Smooth,
    Sample,
    Replay,
    Minimize,
    Zoom(i32),
    Select,
    Pan,
    Text,
    InsertImage,
    Edit(Edit),
    Keys,
    ShowDock,
    Close,
    Quit,
    Record(usize),
    Reset,
    Start,
    Practice,
}
pub struct Scene {
    pub image: Pixmap,
    areas: Vec<(Hit, [i32; 4])>,
    hover: Option<Hit>,
}
impl Scene {
    pub fn at(&self, x: i32, y: i32) -> Option<Hit> {
        self.areas
            .iter()
            .rev()
            .find(|(_, [a, b, w, h])| x >= *a && x < a + w && y >= *b && y < b + h)
            .map(|a| a.0)
    }
    fn new((w, h): (i32, i32), hover: Option<Hit>) -> Self {
        Self {
            image: Pixmap::new(w as _, h as _).unwrap(),
            areas: vec![],
            hover,
        }
    }
    fn area(&mut self, hit: Hit, r: [i32; 4]) -> bool {
        self.areas.push((hit, r));
        self.hover == Some(hit)
    }
    fn fill(&mut self, r: [i32; 4], radius: i32, c: u32, alpha: u8) {
        let [x, y, w, h] = r.map(|n| n as f32);
        let r = radius as f32;
        let mut b = PathBuilder::new();
        b.move_to(x + r, y);
        b.line_to(x + w - r, y);
        b.quad_to(x + w, y, x + w, y + r);
        b.line_to(x + w, y + h - r);
        b.quad_to(x + w, y + h, x + w - r, y + h);
        b.line_to(x + r, y + h);
        b.quad_to(x, y + h, x, y + h - r);
        b.line_to(x, y + r);
        b.quad_to(x, y, x + r, y);
        b.close();
        self.image.fill_path(
            &b.finish().unwrap(),
            &paint(c, alpha),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    fn rect(&mut self, r: [i32; 4], radius: i32, c: u32) {
        self.fill(r, radius, c, 255);
    }
    fn dot(&mut self, x: i32, y: i32, r: f32, c: u32) {
        let path = PathBuilder::from_circle(x as f32, y as f32, r).unwrap();
        self.image.fill_path(
            &path,
            &paint(c, 255),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    fn line(&mut self, x: i32, y: i32, points: &[(i32, i32)], c: u32) {
        let mut b = PathBuilder::new();
        for (i, (u, v)) in points.iter().enumerate() {
            let (a, b1) = ((x + u) as f32, (y + v) as f32);
            if i == 0 {
                b.move_to(a, b1);
            } else {
                b.line_to(a, b1);
            }
        }
        self.image.stroke_path(
            &b.finish().unwrap(),
            &paint(c, 255),
            &stroke(1.8),
            Transform::identity(),
            None,
        );
    }
    fn label(&mut self, font: &Font, x: i32, baseline: i32, size: f32, text: &str, c: u32) {
        let mut pen = x as f32;
        let w = self.image.width() as i32;
        let h = self.image.height() as i32;
        let pixels = self.image.data_mut();
        for ch in text.chars() {
            let (m, mask) = font.rasterize(ch, size);
            for (i, &alpha) in mask.iter().enumerate() {
                if alpha == 0 {
                    continue;
                }
                let xx = pen.round() as i32 + m.xmin + (i % m.width) as i32;
                let yy = baseline - m.ymin - m.height as i32 + (i / m.width) as i32;
                if xx < 0 || xx >= w || yy < 0 || yy >= h {
                    continue;
                }
                let offset = ((yy * w + xx) * 4) as usize;
                let a = alpha as u32;
                for (k, value) in [(c >> 16) & 255, (c >> 8) & 255, c & 255, 255]
                    .into_iter()
                    .enumerate()
                {
                    let v = &mut pixels[offset + k];
                    *v = ((value * a + (*v as u32) * (255 - a) + 127) / 255) as u8;
                }
            }
            pen += m.advance_width;
        }
    }
    fn center(&mut self, f: &Font, x: i32, y: i32, size: f32, text: &str, c: u32) {
        self.label(f, x - text_width(f, text, size) / 2, y, size, text, c);
    }
    fn icon(&mut self, x: i32, y: i32, hit: Hit, c: u32) {
        let paths: &[&[(i32, i32)]] = match hit {
            Hit::Run(Action::Draw) => &[&[(4, 2), (21, 13), (13, 14), (10, 21), (4, 2)]],
            Hit::Tool(Tool::Pen) => &[
                &[(3, 21), (5, 15), (17, 3), (21, 7), (9, 19), (3, 21)],
                &[(14, 6), (18, 10)],
            ],
            Hit::Tool(Tool::Marker) => &[
                &[(18, 2), (6, 14), (11, 19), (23, 7)],
                &[(7, 15), (3, 19), (7, 20), (10, 18)],
                &[(13, 22), (21, 22)],
            ],
            Hit::Tool(Tool::Line) => &[&[(4, 20), (20, 4)]],
            Hit::Tool(Tool::Arrow) => &[&[(4, 20), (20, 4), (20, 15)], &[(9, 4), (20, 4)]],
            Hit::Tool(Tool::Rectangle) => &[&[(3, 5), (21, 5), (21, 19), (3, 19), (3, 5)]],
            Hit::Tool(Tool::Oval) => {
                self.image.stroke_path(
                    &PathBuilder::from_circle((x + 12) as f32, (y + 12) as f32, 9.).unwrap(),
                    &paint(c, 255),
                    &stroke(1.8),
                    Transform::identity(),
                    None,
                );
                &[]
            }
            Hit::Tool(Tool::Eraser) => &[
                &[(9, 20), (3, 14), (14, 3), (21, 10), (11, 20), (9, 20)],
                &[(8, 9), (15, 16)],
                &[(10, 20), (21, 20)],
            ],
            Hit::Run(Action::Undo) => &[
                &[(9, 5), (3, 11), (9, 17)],
                &[(4, 11), (15, 11), (18, 12), (20, 15), (20, 19)],
            ],
            Hit::Run(Action::Redo) => &[
                &[(15, 5), (21, 11), (15, 17)],
                &[(20, 11), (9, 11), (6, 12), (4, 15), (4, 19)],
            ],
            Hit::Run(Action::Clear) => &[
                &[(3, 6), (21, 6)],
                &[(6, 7), (7, 21), (17, 21), (18, 7)],
                &[(10, 10), (10, 17)],
                &[(14, 10), (14, 17)],
                &[(9, 5), (9, 3), (15, 3), (15, 5)],
            ],
            Hit::Run(Action::Board) => &[
                &[(3, 4), (21, 4), (21, 17), (3, 17), (3, 4)],
                &[(12, 17), (12, 21)],
                &[(8, 21), (16, 21)],
                &[(14, 14), (18, 14)],
            ],
            Hit::Run(Action::Dock) => &[&[(5, 9), (12, 16), (19, 9)]],
            Hit::Guide => &[&[(3, 7), (21, 7)], &[(3, 17), (21, 17)]],
            Hit::Minimize => &[&[(5, 12), (19, 12)]],
            Hit::Run(Action::Free) => &[&[
                (4, 2),
                (4, 19),
                (9, 14),
                (14, 22),
                (17, 20),
                (12, 12),
                (20, 12),
                (4, 2),
            ]],
            Hit::InsertImage => &[
                &[(3, 4), (21, 4), (21, 20), (3, 20), (3, 4)],
                &[(4, 17), (10, 11), (14, 15), (17, 12), (21, 16)],
                &[(15, 8), (16, 8)],
            ],
            Hit::Text => &[
                &[(4, 7), (4, 4), (20, 4), (20, 7)],
                &[(12, 4), (12, 20)],
                &[(8, 20), (16, 20)],
            ],
            Hit::Edit(Edit::All) => &[
                &[(3, 9), (3, 3), (9, 3)],
                &[(15, 3), (21, 3), (21, 9)],
                &[(21, 15), (21, 21), (15, 21)],
                &[(9, 21), (3, 21), (3, 15)],
                &[(8, 8), (16, 8), (16, 16), (8, 16), (8, 8)],
            ],
            Hit::Edit(Edit::Copy | Edit::Duplicate) => &[
                &[(7, 15), (3, 15), (3, 3), (15, 3), (15, 7)],
                &[(8, 8), (21, 8), (21, 21), (8, 21), (8, 8)],
            ],
            Hit::Edit(Edit::Paste) => &[
                &[(8, 5), (4, 5), (4, 21), (20, 21), (20, 5), (16, 5)],
                &[(8, 3), (16, 3), (16, 8), (8, 8), (8, 3)],
                &[(8, 13), (16, 13)],
                &[(8, 17), (14, 17)],
            ],
            Hit::Edit(Edit::Group | Edit::Ungroup) => &[
                &[(4, 4), (20, 4), (20, 20), (4, 20), (4, 4)],
                &[(8, 9), (12, 9), (12, 13), (8, 13), (8, 9)],
                &[(12, 13), (16, 13), (16, 17), (12, 17)],
            ],
            Hit::Edit(Edit::Front) => &[
                &[(4, 4), (20, 4)],
                &[(6, 14), (12, 8), (18, 14)],
                &[(12, 8), (12, 21)],
            ],
            Hit::Edit(Edit::Back) => &[
                &[(4, 20), (20, 20)],
                &[(6, 10), (12, 16), (18, 10)],
                &[(12, 16), (12, 3)],
            ],
            Hit::Close => &[&[(6, 6), (18, 18)], &[(6, 18), (18, 6)]],
            _ => &[],
        };
        for p in paths {
            self.line(x, y, p, c);
        }
        if hit == Hit::Edit(Edit::Duplicate) {
            self.line(x, y, &[(12, 14), (17, 14)], c);
            self.line(x, y, &[(14, 12), (14, 17)], c);
        }
        if hit == Hit::Edit(Edit::Ungroup) {
            self.line(x, y, &[(2, 22), (22, 2)], c);
        }
        if hit == Hit::Guide {
            for (a, b) in [(9, 7), (16, 17)] {
                self.dot(x + a, y + b, 3.6, c);
                self.dot(x + a, y + b, 1.8, FOREST);
            }
        }
    }
}

fn text_width(f: &Font, text: &str, size: f32) -> i32 {
    text.chars()
        .map(|ch| f.metrics(ch, size).advance_width)
        .sum::<f32>()
        .round() as i32
}

pub struct Design {
    body: Font,
    bold: Font,
    cover: Pixmap,
}
impl Design {
    pub fn load() -> Result<Self, String> {
        let dir = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| r"C:\Windows".into()))
            .join("Fonts");
        let font = |name: &str| -> Result<Font, String> {
            let bytes = fs::read(dir.join(name))
                .or_else(|_| fs::read(dir.join("arial.ttf")))
                .map_err(|e| e.to_string())?;
            Font::from_bytes(bytes, fontdue::FontSettings::default()).map_err(str::to_owned)
        };
        Ok(Self {
            body: font("segoeui.ttf")?,
            bold: font("seguisb.ttf")?,
            cover: Pixmap::decode_png(include_bytes!("../assets/Chalk.png"))
                .map_err(|e| e.to_string())?,
        })
    }

    pub fn message(&self, pic: &mut Pixmap, pt: Pt, msg: &str) {
        let w = text_width(&self.bold, msg, 14.) + 38;
        let mut p = Scene::new((w, 38), None);
        p.rect([0, 0, w, 38], 15, MINT);
        p.rect([1, 1, w - 2, 36], 14, FOREST);
        p.center(&self.bold, w / 2, 24, 14., msg, CREAM);
        pic.draw_pixmap(
            pt.0 as i32 - w / 2,
            pt.1 as i32,
            p.image.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
    pub fn lettering(&self, text: &str, color: u32) -> Option<Media> {
        let text = text.trim();
        if text.is_empty() || text.chars().count() > 4096 {
            return None;
        }
        let mut lines = vec![];
        for line in text.lines() {
            let mut part = String::new();
            let mut width = 0.;
            for c in line.chars() {
                let advance = self.bold.metrics(c, 32.).advance_width;
                if width + advance > 1500. {
                    lines.push(std::mem::take(&mut part));
                    width = 0.;
                }
                part.push(c);
                width += advance;
            }
            lines.push(part);
        }
        if lines.len() > 96 {
            return None;
        }
        let w = lines.iter().map(|v| text_width(&self.bold, v, 32.)).max()? + 16;
        let mut p = Scene::new((w, lines.len() as i32 * 44 + 10), None);
        for (i, line) in lines.iter().enumerate() {
            p.label(&self.bold, 8, 36 + 44 * i as i32, 32., line, color);
        }
        let mut m = Media::still(p.image);
        m.text = Some(text.into());
        Some(m)
    }
}
#[path = "dock.rs"]
mod dock;
pub use dock::dock_size;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_dock_actions_have_targets() {
        let d = Design::load().unwrap();
        let s = Settings::default();
        for free in [false, true] {
            let mut ink = Ink::default();
            ink.free = free;
            for side in 1..=4 {
                let dock = d.dock(&s, Mode::Draw, Tool::Pen, &ink, None, side);
                for (target, [x, y, w, h]) in &dock.areas {
                    assert_eq!(dock.at(x + w / 2, y + h / 2), Some(*target));
                    assert!(
                        *x >= 0
                            && *y >= 0
                            && x + w <= dock.image.width() as i32
                            && y + h <= dock.image.height() as i32
                    );
                }
                let tip = d.dock(&s, Mode::Draw, Tool::Pen, &ink, Some(Hit::Text), side);
                let (x, y, w, h) = match side {
                    1 => (0, 72, DOCK.0, 38),
                    2 => (0, 0, 250, 866),
                    3 => (0, 0, DOCK.0, 38),
                    _ => (78, 0, 250, 866),
                };
                let area = IntRect::from_xywh(x, y, w as _, h as _).unwrap();
                let tip = tip.image.clone_rect(area).unwrap();
                assert!(tip.pixels().iter().any(|p| p.alpha() == 255));
            }
        }
    }
    #[test]
    #[ignore = "writes preview images"]
    fn previews() {
        let d = Design::load().unwrap();
        let s = Settings::default();
        std::fs::create_dir_all("Preview").unwrap();
        for (tab, name) in [
            (Tab::Studio, "Studio"),
            (Tab::Shortcuts, "Shortcuts"),
            (Tab::Toolbar, "AutoHide"),
            (Tab::Canvas, "Board"),
            (Tab::Guide, "Guide"),
            (Tab::CanvasKeys, "CanvasKeys"),
        ] {
            let prefs = Settings {
                style: Style::Liquid,
                shade: 1,
                size: 2,
                auto_hide: true,
                ..s.clone()
            };
            let state = Panel {
                tab,
                ..Default::default()
            };
            d.panel(&prefs, &state, None, 1.45)
                .image
                .save_png(format!("Preview/{name}.png"))
                .unwrap();
        }
        let ink = Ink::default();
        for (side, name) in [(1, "Top"), (2, "Right"), (4, "Left")] {
            d.dock(
                &s,
                Mode::Draw,
                Tool::Pen,
                &ink,
                Some(Hit::Tool(Tool::Marker)),
                side,
            )
            .image
            .save_png(format!("Preview/{name}.png"))
            .unwrap();
        }
        let mut selection = Ink::default();
        selection.free = true;
        selection.start(Mark::new(Tool::Pen, 0, 3., Pt::default()));
        selection.finish();
        selection.edit(Edit::All);
        d.dock(
            &s,
            Mode::Draw,
            Tool::Pen,
            &selection,
            Some(Hit::Edit(Edit::Duplicate)),
            3,
        )
        .image
        .save_png("Preview/Free.png")
        .unwrap();
        d.dock(
            &s,
            Mode::Draw,
            Tool::Pen,
            &Ink::default(),
            Some(Hit::Size),
            3,
        )
        .image
        .save_png("Preview/Tools.png")
        .unwrap();
    }
}
#[cfg(test)]
#[path = "../scripts/tour.rs"]
mod tour;
