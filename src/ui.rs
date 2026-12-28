use crate::{ink::*, settings::*};
use fontdue::Font;
use std::{fs, path::PathBuf};
use tiny_skia::*;

const FOREST: u32 = 0x11382f;
const CREAM: u32 = 0xfff9e9;
const YELLOW: u32 = 0xffd562;
const MINT: u32 = 0x87e8c3;
const QUIET: u32 = 0x527066;
pub const DOCK: (i32, i32) = (978, 112);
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
    HideDock,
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
            Hit::Close => &[&[(6, 6), (18, 18)], &[(6, 18), (18, 6)]],
            _ => &[],
        };
        for p in paths {
            self.line(x, y, p, c);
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

    pub fn dock(
        &self,
        s: &Settings,
        mode: Mode,
        tool: Tool,
        ink: &Ink,
        hover: Option<Hit>,
        hidden: bool,
    ) -> Scene {
        let mut p = Scene::new(DOCK, hover);
        for i in 0..6 {
            p.fill(
                [8 - i, 43 - i, 962 + 2 * i, 60 + 2 * i],
                19 + i,
                0x071710,
                18,
            );
        }
        p.rect([8, 39, 962, 60], 19, 0x50796a);
        p.rect([9, 40, 960, 58], 18, 0x102f29);
        p.area(Hit::Move, [10, 40, 26, 58]);
        for x in [19, 25] {
            for y in [63, 69, 75] {
                p.dot(x, y, 1.5, 0x91a89d);
            }
        }
        let switch = Hit::Run(Action::Draw);
        let over = p.area(switch, [36, 49, 102, 40]);
        let (label, bg) = match mode {
            Mode::Pointer => ("Pointer", CREAM),
            Mode::Draw => ("Drawing", YELLOW),
            Mode::Board => ("Board", MINT),
        };
        p.rect([36, 49, 102, 40], 12, if over { 0xffedab } else { bg });
        p.icon(
            44,
            57,
            if mode == Mode::Pointer {
                switch
            } else {
                Hit::Tool(Tool::Pen)
            },
            FOREST,
        );
        p.label(&self.bold, 73, 74, 14., label, FOREST);
        let mut tip = None;
        let mut button =
            |p: &mut Scene, x: i32, hit: Hit, on: bool, available: bool, name: &str| {
                if p.area(hit, [x, 49, 36, 40]) {
                    p.rect([x, 50, 36, 38], 10, 0x305349);
                    let label = if let Hit::Run(a) = hit {
                        format!("{}    {}", name, s.label(a as usize))
                    } else {
                        name.to_owned()
                    };
                    tip = Some((x + 18, label));
                }
                if on {
                    p.rect([x, 50, 36, 38], 10, 0x376151);
                }
                let c = if !available {
                    0x638176
                } else if on {
                    YELLOW
                } else if hit == Hit::Run(Action::Clear) {
                    0xff9b86
                } else {
                    CREAM
                };
                p.icon(x + 6, 57, hit, c);
            };
        for (i, &t) in TOOLS.iter().enumerate() {
            button(
                &mut p,
                146 + i as i32 * 37,
                Hit::Tool(t),
                t == tool && mode != Mode::Pointer,
                true,
                [
                    "Pen",
                    "Highlighter",
                    "Line",
                    "Arrow",
                    "Rectangle",
                    "Ellipse",
                    "Stroke eraser",
                ][i],
            );
        }
        for (i, (hit, label)) in [
            (Hit::Run(Action::Undo), "Undo"),
            (Hit::Run(Action::Redo), "Redo"),
            (Hit::Run(Action::Clear), "Clear all"),
            (Hit::Run(Action::Board), "Chalkboard"),
            (Hit::Guide, "Control center"),
            (Hit::Run(Action::Dock), "Hide toolbar"),
        ]
        .iter()
        .enumerate()
        {
            let enabled = match i {
                0 => ink.can_undo(),
                1 => ink.can_redo(),
                _ => true,
            };
            button(
                &mut p,
                735 + i as i32 * 38,
                *hit,
                mode == Mode::Board && i == 3,
                enabled,
                label,
            );
        }
        let switch_style = Hit::Run(Action::Style);
        let over = p.area(switch_style, [648, 49, 78, 40]);
        p.rect(
            [648, 50, 78, 38],
            11,
            if over { 0x426454 } else { 0x23493e },
        );
        p.center(&self.bold, 687, 74, 14., s.style.name(), MINT);
        if over {
            tip = Some((688, format!("Next ink style    {}", s.label(9))));
        }
        for x in [411, 641] {
            p.rect([x, 54, 1, 30], 0, 0x416056);
        }
        for (i, &color) in s.palette.iter().enumerate() {
            let x = 422 + i as i32 * 22;
            let hot = p.area(Hit::Chalk(i), [x - 2, 44, 22, 51]);
            let y = if i == s.shade {
                49
            } else if hot {
                54
            } else {
                60
            };
            if hot && color != PALETTE[i] {
                tip = Some((x + 9, format!("#{color:06X}")));
            } else if hot {
                tip = Some((
                    x + 9,
                    [
                        "Honey", "Coral", "Mint", "Sky", "Lilac", "Rose", "White", "Ink",
                    ][i]
                        .into(),
                ));
            }
            p.rect([x, y, 16, 87 - y], 4, color);
            p.fill([x, y + 1, 16, 5], 3, 0xffffff, 78);
            p.fill([x + 12, y + 3, 4, 84 - y], 2, 0x000000, 39);
            p.fill([x + 2, y + 6, 2, 80 - y], 1, 0xffffff, 38);
            if i == s.shade {
                p.rect([x + 2, 90, 12, 2], 1, color);
            }
        }
        if p.area(Hit::Size, [599, 49, 37, 40]) {
            p.rect([599, 49, 37, 40], 10, 0x305349);
            tip = Some((
                617,
                format!("Width   {} px    ·    Click or scroll", WIDTHS[s.size]),
            ));
        }
        p.dot(617, 69, 13., 0x567569);
        p.dot(617, 69, 12., FOREST);
        p.dot(617, 69, WIDTHS[s.size] as f32 / 2., CREAM);
        if hover == Some(switch) {
            tip = Some((
                100,
                format!(
                    "{}    {}",
                    if mode == Mode::Pointer {
                        "Draw"
                    } else {
                        "Use pointer"
                    },
                    s.label(0)
                ),
            ));
        } else if hover == Some(Hit::Move) {
            tip = Some((100, "Drag toolbar".into()));
        }
        if hidden && tip.is_none() {
            tip = Some((105, format!("Ink hidden    {}", s.label(6))));
        }
        if let Some((center, text)) = tip {
            let w = text_width(&self.bold, &text, 13.) + 28;
            let x = (center - w / 2).clamp(8, DOCK.0 - w - 8);
            p.rect([x, 2, w, 30], 10, FOREST);
            p.label(&self.bold, x + 14, 22, 13., &text, CREAM);
        }
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_dock_actions_have_targets() {
        let d = Design::load().unwrap();
        let s = Settings::default();
        let dock = d.dock(&s, Mode::Pointer, Tool::Pen, &Ink::default(), None, false);
        for (target, [x, y, w, h]) in &dock.areas {
            assert_eq!(dock.at(x + w / 2, y + h / 2), Some(*target));
        }
        assert_eq!(dock.at(82, 70), Some(Hit::Run(Action::Draw)));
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
        d.dock(
            &s,
            Mode::Draw,
            Tool::Pen,
            &Ink::default(),
            Some(Hit::Size),
            false,
        )
        .image
        .save_png("Preview/Tools.png")
        .unwrap();
    }
}
#[cfg(test)]
#[path = "../scripts/tour.rs"]
mod tour;
