use super::*;
use std::time::Instant;
const CARD: u32 = 0xf0eddd;
const PALE: u32 = 0xe3ebdd;
const ACTIVE: u32 = 0x245647;
const BORDER: u32 = 0xd9ddcc;
pub const PAD: [i32; 4] = [247, 114, 385, 120];

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Studio,
    Shortcuts,
    Toolbar,
    Canvas,
    Guide,
    CanvasKeys,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Adjust {
    Opacity,
    Time,
    Speed,
    Reveal,
    Hide,
}
pub struct Panel {
    pub tab: Tab,
    pub recording: Option<usize>,
    pub notice: String,
    pub preview_start: Instant,
    pub sample: Vec<Pt>,
    pub sketching: bool,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            tab: Tab::Studio,
            recording: None,
            notice: String::new(),
            preview_start: Instant::now(),
            sample: vec![],
            sketching: false,
        }
    }
}
impl Panel {
    pub fn replay(&mut self) {
        self.preview_start = Instant::now();
    }
    pub fn active(&self, s: &Settings) -> bool {
        self.tab == Tab::Studio
            && matches!(
                s.style,
                Style::Pulse | Style::Liquid | Style::Laser | Style::Fade
            )
    }
}
impl Adjust {
    pub fn set(self, s: &mut Settings, step: i32) {
        let delta =
            |value: usize, count: usize| (value as i32 + step).clamp(0, count as i32 - 1) as usize;
        match self {
            Self::Opacity => s.opacity = (s.opacity as i32 + 10 * step).clamp(10, 100) as u8,
            Self::Time => s.lifetime = delta(s.lifetime, TIMES.len()),
            Self::Speed => s.speed = delta(s.speed, SPEEDS.len()),
            Self::Reveal => s.reveal = delta(s.reveal, REVEAL.len()),
            Self::Hide => s.hide = delta(s.hide, HIDE.len()),
        }
    }
}
fn wave(width: f32, height: f32, n: usize) -> Vec<Pt> {
    (0..=n)
        .map(|i| {
            let u = i as f32 / n as f32;
            let a = u * std::f32::consts::TAU;
            Pt(
                0.06 * width + u * 0.88 * width,
                (0.43 + 0.15 * (a * 2.05).sin() + 0.11 * (a + 0.7).cos()) * height,
            )
        })
        .collect()
}
fn blit(p: &mut Scene, pic: &Pixmap, x: i32, y: i32) {
    p.image.draw_pixmap(
        x,
        y,
        pic.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
}
fn tick(p: &mut Scene, x: i32, y: i32, c: u32) {
    p.line(x, y, &[(0, 5), (4, 9), (12, 0)], c);
}
impl Design {
    fn chip(&self, p: &mut Scene, hit: Hit, rect: [i32; 4], name: &str, active: bool) {
        let [x, y, w, h] = rect;
        let hot = p.area(hit, rect);
        p.rect(
            rect,
            10,
            if active {
                FOREST
            } else if hot {
                0xd4e6d5
            } else {
                CARD
            },
        );
        p.center(
            &self.bold,
            x + w / 2,
            y + h / 2 + 5,
            14.,
            name,
            if active { CREAM } else { FOREST },
        );
    }
    fn toggle(&self, p: &mut Scene, hit: Hit, pt: (i32, i32), name: &str, on: bool) {
        let (x, y) = pt;
        let hot = p.area(hit, [x, y, 197, 32]);
        p.rect([x, y + 4, 43, 24], 12, if on { ACTIVE } else { 0x9caaa1 });
        p.dot(
            x + if on { 31 } else { 12 },
            y + 16,
            8.5,
            if hot { YELLOW } else { CREAM },
        );
        p.label(&self.bold, x + 53, y + 21, 14., name, FOREST);
    }
    fn stepper(&self, p: &mut Scene, a: Adjust, pt: (i32, i32), title: &str, value: String) {
        let (x, y) = pt;
        p.label(&self.bold, x, y + 14, 14., title, FOREST);
        p.rect([x, y + 24, 214, 40], 11, CARD);
        p.center(&self.bold, x + 107, y + 49, 15., &value, FOREST);
        for (d, dx) in [(-1, 4), (1, 176)] {
            if p.area(Hit::Tune(a, d), [x + dx, y + 26, 34, 36]) {
                p.rect([x + dx, y + 28, 34, 32], 9, 0xd5e6d6);
            }
            p.line(x + dx + 17, y + 44, &[(-5, 0), (5, 0)], FOREST);
            if d > 0 {
                p.line(x + dx + 17, y + 44, &[(0, -5), (0, 5)], FOREST);
            }
        }
    }

    pub fn panel(&self, s: &Settings, state: &Panel, hover: Option<Hit>, age: f32) -> Scene {
        let mut p = Scene::new(PANEL, hover);
        p.rect([0, 0, 970, 660], 24, 0x779587);
        p.rect([1, 1, 968, 658], 23, CREAM);
        p.rect([0, 0, 204, 660], 23, FOREST);
        p.rect([182, 0, 22, 660], 0, FOREST);
        p.area(Hit::Move, [0, 0, 970, 78]);
        p.rect([24, 29, 40, 40], 11, YELLOW);
        p.icon(32, 36, Hit::Tool(Tool::Pen), FOREST);
        p.label(&self.bold, 76, 59, 30., "Nib", CREAM);
        p.label(&self.bold, 25, 105, 12., "CONTROL CENTER", 0xa6c3b5);
        for (i, (tab, label, icon)) in [
            (Tab::Studio, "Ink studio", Hit::Tool(Tool::Pen)),
            (Tab::Shortcuts, "Shortcuts", Hit::Guide),
            (Tab::Toolbar, "Toolbar", Hit::Tool(Tool::Rectangle)),
            (Tab::Canvas, "Chalkboard", Hit::Run(Action::Board)),
            (Tab::CanvasKeys, "Canvas keys", Hit::Run(Action::Free)),
            (Tab::Guide, "Quick start", Hit::Run(Action::Draw)),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 124 + i as i32 * 45;
            let selected = state.tab == tab;
            let hot = p.area(Hit::Tab(tab), [15, y, 174, 45]);
            if selected || hot {
                p.rect([15, y, 174, 45], 12, if selected { YELLOW } else { ACTIVE });
            }
            let c = if selected { FOREST } else { CREAM };
            p.icon(28, y + 10, icon, c);
            p.label(&self.bold, 65, y + 28, 16., label, c);
        }
        let hover = p.area(Hit::Launch, [17, 398, 172, 62]);
        if hover {
            p.rect([17, 398, 172, 62], 11, ACTIVE);
        }
        p.label(&self.bold, 26, 420, 14., "Open studio", CREAM);
        p.label(&self.body, 26, 440, 13., "on launch", 0xb0cabc);
        p.rect(
            [135, 410, 42, 24],
            12,
            if s.studio_on_launch { MINT } else { 0x49776a },
        );
        p.dot(
            if s.studio_on_launch { 165 } else { 147 },
            422,
            8.5,
            if s.studio_on_launch { FOREST } else { CREAM },
        );
        for (i, color) in s.palette.iter().take(5).enumerate() {
            let x = 27 + i as i32 * 25;
            let h = [43, 28, 49, 35, 24][i];
            p.rect([x, 535 - h, 16, h], 4, *color);
            p.fill([x + 11, 538 - h, 5, h - 4], 2, 0, 42);
            p.fill([x, 535 - h, 16, 5], 3, 0xffffff, 60);
        }
        p.rect([23, 536, 156, 2], 1, 0x427367);
        p.label(&self.body, 26, 569, 14., "Nib  /  1.2.0", 0xb1cec0);
        if p.area(Hit::Quit, [15, 593, 174, 44]) {
            p.rect([15, 593, 174, 44], 12, ACTIVE);
        }
        p.icon(26, 603, Hit::Close, 0xffb5a4);
        p.label(&self.bold, 63, 620, 15., "Quit Nib", CREAM);
        let (title, subtitle) = match state.tab {
            Tab::Studio => (
                "Ink studio",
                "Draw in the preview to try a style. Changes apply to your next stroke.",
            ),
            Tab::Shortcuts => (
                "Shortcuts",
                "Select a slot and press keys or a mouse button. Backspace clears it. Esc cancels.",
            ),
            Tab::Toolbar => (
                "Toolbar",
                "The toolbar appears only while drawing or editing. Labels always face inward.",
            ),
            Tab::Canvas => (
                "Chalkboard",
                "Put a background behind the same ink. Right-click to return to the desktop.",
            ),
            Tab::CanvasKeys=>("Canvas keys","These shortcuts work while drawing or editing. Right-click to return to your desktop."),
            Tab::Guide => ("Quick start", "Your screen keeps moving while you draw."),
        };
        p.label(&self.bold, 234, 49, 28., title, FOREST);
        p.label(&self.body, 235, 76, 15., subtitle, QUIET);
        if p.area(Hit::Minimize, [867, 21, 38, 38]) {
            p.rect([867, 21, 38, 38], 19, CARD);
        }
        p.icon(874, 28, Hit::Minimize, FOREST);
        if p.area(Hit::Close, [912, 21, 38, 38]) {
            p.rect([912, 21, 38, 38], 19, CARD);
        }
        p.icon(919, 28, Hit::Close, FOREST);
        match state.tab {
            Tab::Studio => self.studio(&mut p, s, state, age),
            Tab::Shortcuts => self.shortcuts(&mut p, s, state),
            Tab::Toolbar => self.toolbar(&mut p, s),
            Tab::Canvas => self.chalkboard(&mut p, s),
            Tab::CanvasKeys => self.canvas_keys(&mut p),
            Tab::Guide => self.guide(&mut p, s),
        }
        p.rect([234, 580, 706, 1], 0, BORDER);
        if !state.notice.is_empty() {
            p.label(&self.bold, 234, 621, 14., &state.notice, 0xa43827);
            self.chip(&mut p, Hit::Close, [816, 599, 124, 41], "Done", false);
        } else if state.tab == Tab::Shortcuts {
            self.chip(
                &mut p,
                Hit::Reset,
                [234, 599, 156, 41],
                "Restore defaults",
                false,
            );
            p.label(
                &self.body,
                426,
                625,
                14.,
                "Button 3 is middle. Buttons 4 and 5 are the side buttons.",
                QUIET,
            );
            self.chip(&mut p, Hit::Close, [831, 599, 109, 41], "Done", true);
        } else {
            self.chip(
                &mut p,
                Hit::Run(Action::Free),
                [234, 599, 153, 41],
                "Free mode",
                true,
            );
            if p.hover == Some(Hit::Minimize) || p.hover == Some(Hit::Close) {
                p.label(
                    &self.body,
                    404,
                    624,
                    14.,
                    if p.hover == Some(Hit::Minimize) {
                        "Minimize to taskbar"
                    } else {
                        "Hide in tray"
                    },
                    QUIET,
                );
            }
            self.chip(
                &mut p,
                Hit::Practice,
                [570, 599, 174, 41],
                "Open chalkboard",
                true,
            );
            let hot = p.area(Hit::Start, [754, 599, 186, 41]);
            p.rect([754, 599, 186, 41], 12, if hot { MINT } else { YELLOW });
            p.center(&self.bold, 847, 625, 15., "Draw on screen", FOREST);
        }
        p
    }
    pub fn preview(&self, p: &mut Scene, s: &Settings, state: &Panel, age: f32) {
        let [x, y, w, h] = PAD;
        let mut pic = Pixmap::new(w as _, h as _).unwrap();
        paper(&mut pic, 1., s);
        let example;
        let pts = if state.sample.is_empty() {
            example = wave(w as f32, h as f32, 110);
            &example
        } else {
            &state.sample
        };
        let mut mark =
            Mark::new(Tool::Pen, s.palette[s.shade], WIDTHS[s.size] as f32, pts[0]).styled(s);
        for &pt in &pts[1..] {
            mark.extend(pt);
        }
        let cycle = match s.style {
            Style::Liquid => 4.5 / SPEEDS[s.speed],
            Style::Pulse => TIMES[s.lifetime] as f32,
            _ => TIMES[s.lifetime] as f32 + 0.45,
        };
        mark.render_at(
            &mut pic,
            Pt::default(),
            if state.sketching { 0. } else { age % cycle },
            state.sketching,
        );
        blit(p, &pic, x, y);
    }
    fn studio(&self, p: &mut Scene, s: &Settings, state: &Panel, age: f32) {
        p.rect([234, 101, 411, 146], 15, PAPERS[s.board_paper]);
        p.area(Hit::Sample, PAD);
        self.preview(p, s, state, age);
        p.label(&self.bold, 665, 119, 14., "Chalk color", FOREST);
        p.label(&self.body, 752, 119, 13., "Right-click to edit", QUIET);
        let over = p.area(Hit::ResetPalette, [875, 101, 62, 25]);
        p.center(
            &self.bold,
            908,
            119,
            13.,
            "Reset",
            if over { 0x9a460f } else { ACTIVE },
        );
        for (i, c) in s.palette.iter().enumerate() {
            let x = 681 + 34 * i as i32;
            let hot = p.area(Hit::Chalk(i), [x - 16, 130, 32, 36]);
            if i == s.shade || hot {
                p.dot(x, 148, 16., if i == s.shade { FOREST } else { 0xabbfb0 });
            }
            p.dot(x, 148, 13.5, CREAM);
            p.dot(x, 148, 12., *c);
            if i == s.shade {
                tick(
                    p,
                    x - 6,
                    144,
                    if (c >> 16) * 3 + ((c >> 8) & 255) * 6 + (c & 255) < 1150 {
                        CREAM
                    } else {
                        FOREST
                    },
                );
            }
        }
        p.label(&self.bold, 665, 193, 14., "Stroke width", FOREST);
        p.label(
            &self.bold,
            885,
            193,
            14.,
            &format!("{} px", WIDTHS[s.size]),
            QUIET,
        );
        for (i, width) in WIDTHS.iter().enumerate() {
            let x = 665 + 46 * i as i32;
            let hot = p.area(Hit::SetWidth(i), [x, 204, 40, 40]);
            p.rect(
                [x, 204, 40, 40],
                11,
                if s.size == i {
                    YELLOW
                } else if hot {
                    PALE
                } else {
                    CARD
                },
            );
            p.dot(x + 20, 224, *width as f32 / 2., FOREST);
        }
        p.label(&self.bold, 235, 277, 17., "Ink style", FOREST);
        p.label(&self.body, 334, 277, 14., s.style.hint(), QUIET);
        self.chip(p, Hit::Replay, [813, 254, 127, 32], "Reset preview", false);
        for (i, &style) in STYLES.iter().enumerate() {
            let x = 234 + (i % 4) as i32 * 179;
            let y = 297 + (i / 4) as i32 * 78;
            let hot = p.area(Hit::SetStyle(style), [x, y, 169, 70]);
            let selected = s.style == style;
            p.rect(
                [x, y, 169, 70],
                13,
                if selected {
                    YELLOW
                } else if hot {
                    MINT
                } else {
                    BORDER
                },
            );
            p.rect(
                [x + 3, y + 3, 163, 64],
                11,
                if selected { ACTIVE } else { FOREST },
            );
            let colors = [
                0xffda78, 0xa9d6ff, 0xff8677, 0xe799fd, 0x99eaaf, 0xf7f4df, 0x77e3cb, 0xff726c,
            ];
            let mut pic = Pixmap::new(145, 31).unwrap();
            let pts = wave(145., 31., 42);
            let opt = Settings {
                style,
                ..Default::default()
            };
            let mut m = Mark::new(Tool::Pen, colors[i], 3.6, pts[0]).styled(&opt);
            for &pt in &pts[1..] {
                m.extend(pt);
            }
            let t = match style {
                Style::Fade => 4.1,
                Style::Liquid => 0.9,
                Style::Pulse => 1.12,
                _ => 0.,
            };
            m.render_at(&mut pic, Pt::default(), t, false);
            blit(p, &pic, x + 12, y + 5);
            p.label(&self.bold, x + 15, y + 55, 14., style.name(), CREAM);
            if selected {
                tick(p, x + 138, y + 44, YELLOW);
            }
        }
        self.stepper(
            p,
            Adjust::Opacity,
            (235, 462),
            "Opacity",
            format!("{}%", s.opacity),
        );
        self.stepper(
            p,
            Adjust::Time,
            (480, 462),
            "Fade, laser & pulse",
            format!("{} s", TIMES[s.lifetime]),
        );
        self.stepper(
            p,
            Adjust::Speed,
            (725, 462),
            "Liquid speed",
            format!("{}×", SPEEDS[s.speed]),
        );
        self.toggle(p, Hit::Smooth, (235, 538), "Smooth pen", s.smooth);
        p.label(
            &self.body,
            480,
            558,
            14.,
            "Cycle styles from the toolbar or press",
            QUIET,
        );
        p.label(&self.bold, 734, 558, 14., &s.label(9), FOREST);
    }

    fn canvas_keys(&self, p: &mut Scene) {
        for (col, (title, entries)) in [
            (
                "DRAW & NAVIGATE",
                [
                    ("Select", "V / S / Esc"),
                    ("Pencil", "P / B"),
                    ("Text or edit text", "T"),
                    ("Image or GIF", "G"),
                    ("Marker / eraser", "H / E"),
                    ("Line / arrow", "L / A"),
                    ("Box / ellipse", "R / O"),
                    ("Pan", "Space + drag"),
                    ("Zoom", "Ctrl + plus / minus"),
                    ("Reset view", "Ctrl + 0"),
                    ("Canvas keys", "Ctrl + /"),
                    ("Use desktop", "Right-click"),
                ],
            ),
            (
                "EDIT OBJECTS",
                [
                    ("Undo / redo", "Ctrl + Z / Y"),
                    ("Redo", "Ctrl + Shift + Z"),
                    ("Select all", "Ctrl + A"),
                    ("Add to selection", "Shift + click"),
                    ("Copy / cut", "Ctrl + C / X"),
                    ("Paste", "Ctrl + V"),
                    ("Duplicate", "Ctrl + D"),
                    ("Delete", "Del / Backspace"),
                    ("Group / split", "Ctrl + G / Ctrl + Shift + G"),
                    ("Front / back", "Ctrl + ] / ["),
                    ("Nudge", "Arrow keys"),
                    ("Snap rotation", "Shift + drag"),
                ],
            ),
        ]
        .iter()
        .enumerate()
        {
            let x = 234 + col as i32 * 359;
            p.rect([x, 101, 347, 463], 16, CARD);
            p.label(&self.bold, x + 16, 129, 13., title, QUIET);
            for (i, (action, key)) in entries.iter().enumerate() {
                let y = 159 + i as i32 * 35;
                if i % 2 == 0 {
                    p.rect([x + 6, y - 22, 335, 31], 7, PALE);
                }
                p.label(&self.body, x + 16, y, 14., action, FOREST);
                p.label(
                    &self.bold,
                    x + 329 - text_width(&self.bold, key, 14.),
                    y,
                    14.,
                    key,
                    FOREST,
                );
            }
        }
    }
    fn shortcuts(&self, p: &mut Scene, s: &Settings, state: &Panel) {
        for (x, heading) in [(245, "ACTION"), (481, "PRIMARY"), (715, "ALTERNATE")] {
            p.label(&self.bold, x, 109, 12., heading, QUIET);
        }
        for (i, &label) in LABELS.iter().enumerate() {
            let y = 118 + i as i32 * 35;
            p.label(&self.bold, 245, y + 23, 15., label, FOREST);
            for (j, x) in [(i, 468), (i + COUNT, 703)] {
                let hot = p.area(Hit::Record(j), [x, y, 228, 31]);
                let key = s.keys[j];
                let active = state.recording == Some(j);
                let bg = if active {
                    YELLOW
                } else if hot {
                    0xcce6d7
                } else if key.mouse() {
                    0xb4efd6
                } else if key.key == 0 {
                    0xf6f0e0
                } else {
                    PALE
                };
                p.rect([x, y, 228, 31], 9, bg);
                let label = if active {
                    "Press keys or a button…".to_string()
                } else if key.key == 0 {
                    "+ Add shortcut".to_string()
                } else {
                    key.label()
                };
                p.center(
                    &self.bold,
                    x + 114,
                    y + 22,
                    14.,
                    &label,
                    if active || key.key != 0 {
                        FOREST
                    } else {
                        QUIET
                    },
                );
            }
        }
    }
    fn toolbar(&self, p: &mut Scene, s: &Settings) {
        p.rect([234, 104, 706, 242], 17, FOREST);
        for x in (255..925).step_by(22) {
            for y in (120..338).step_by(22) {
                p.dot(x, y, 1., 0x2b5247);
            }
        }
        p.rect([376, 133, 422, 184], 12, 0x628c7b);
        p.rect([379, 136, 416, 178], 9, 0x1b493f);
        for (i, r) in [
            [414, 133, 346, 4],
            [794, 158, 4, 135],
            [414, 313, 346, 4],
            [376, 158, 4, 135],
        ]
        .into_iter()
        .enumerate()
        {
            if s.edge == 0 || s.edge == i + 1 {
                p.rect(r, 2, YELLOW);
            }
        }
        let (x, y) = match s.edge {
            1 => (461, 147),
            2 => (528, 208),
            4 => (394, 208),
            _ => (461, 260),
        };
        if matches!(s.edge, 2 | 4) {
            let x = if s.edge == 2 { 746 } else { 390 };
            p.rect([x, 151, 36, 148], 10, 0x0e2924);
            p.icon(x + 6, 158, Hit::Run(Action::Free), YELLOW);
            for (i, &col) in s.palette.iter().enumerate() {
                p.dot(
                    x + 11 + 13 * (i as i32 % 2),
                    196 + 14 * (i as i32 / 2),
                    5.,
                    col,
                );
            }
            p.icon(x + 6, 260, Hit::Guide, CREAM);
        } else {
            p.rect([x, y, 251, 37], 10, 0x0e2924);
            p.rect([x + 7, y + 6, 47, 25], 7, CREAM);
            p.icon(x + 18, y + 6, Hit::Run(Action::Draw), FOREST);
            for (i, &col) in s.palette.iter().take(6).enumerate() {
                p.rect([x + 68 + i as i32 * 17, y + 11, 12, 19], 3, col);
            }
            p.icon(x + 180, y + 6, Hit::Run(Action::Undo), CREAM);
            p.icon(x + 217, y + 6, Hit::Guide, CREAM);
        }
        self.toggle(p, Hit::AutoHide, (235, 361), "Auto Hide", s.auto_hide);
        p.label(
            &self.body,
            443,
            382,
            14.,
            if s.auto_hide {
                "Move to an edge to reveal the shelf on that display."
            } else {
                "Drag the grip to dock the toolbar at another edge."
            },
            QUIET,
        );
        p.label(&self.bold, 235, 420, 15., "Reveal from", FOREST);
        for (i, n) in EDGES.iter().enumerate() {
            self.chip(
                p,
                Hit::Edge(i),
                [235 + i as i32 * 143, 434, 132, 39],
                n,
                s.edge == i,
            );
        }
        self.stepper(
            p,
            Adjust::Reveal,
            (235, 492),
            "Show after",
            format!("{} ms", REVEAL[s.reveal]),
        );
        self.stepper(
            p,
            Adjust::Hide,
            (480, 492),
            "Hide after leaving",
            format!("{} ms", HIDE[s.hide]),
        );
        self.chip(
            p,
            Hit::ShowDock,
            [721, 490, 214, 33],
            "Try in draw mode",
            true,
        );
        self.chip(p, Hit::Keys, [721, 528, 214, 33], "Canvas shortcuts", false);
    }
    fn chalkboard(&self, p: &mut Scene, s: &Settings) {
        let light = s.board_paper == 3;
        let c = if light { FOREST } else { CREAM };
        let mut sheet = Pixmap::new(678, 230).unwrap();
        paper(&mut sheet, 1., s);
        p.rect([234, 101, 706, 258], 16, PAPERS[s.board_paper]);
        blit(p, &sheet, 248, 115);
        p.center(&self.bold, 583, 238, 46., "a² + b² = c²", c);
        let a = if light { 0x218478 } else { YELLOW };
        p.line(0, 0, &[(463, 257), (518, 254), (625, 257), (705, 253)], a);
        p.line(0, 0, &[(486, 264), (591, 261), (666, 264)], a);
        p.label(&self.bold, 235, 399, 16., "Background", FOREST);
        for (i, label) in ["Evergreen", "Midnight", "Graphite", "Ivory"]
            .iter()
            .enumerate()
        {
            let x = 234 + i as i32 * 179;
            let hot = p.area(Hit::Paper(i), [x, 416, 169, 70]);
            p.rect(
                [x, 416, 169, 70],
                12,
                if i == s.board_paper {
                    YELLOW
                } else if hot {
                    MINT
                } else {
                    BORDER
                },
            );
            p.rect([x + 3, 419, 163, 64], 10, PAPERS[i]);
            let fg = if i == 3 { FOREST } else { CREAM };
            p.label(&self.bold, x + 14, 456, 16., label, fg);
            if i == s.board_paper {
                tick(p, x + 136, 446, fg);
            }
        }
        self.toggle(p, Hit::Grid, (234, 508), "Dot grid", s.grid);
        p.label(&self.body, 450, 529, 14., "Toggle the board with", QUIET);
        p.label(&self.bold, 606, 529, 14., &s.label(2), FOREST);
    }
    fn guide(&self, p: &mut Scene, s: &Settings) {
        p.image.draw_pixmap(
            0,
            0,
            self.cover.as_ref(),
            &PixmapPaint {
                quality: FilterQuality::Bilinear,
                ..Default::default()
            },
            Transform::from_row(0.7, 0., 0., 0.7, 234., 100.),
            None,
        );
        for (i, (title, key)) in [
            ("Toggle drawing", 0),
            ("Select and move objects", 12),
            ("Clear all ink", 5),
            ("Open the control center", 8),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 447 + i as i32 * 35;
            p.label(&self.bold, 236, y, 15., title, FOREST);
            let mut keytext = s.label(key);
            if s.keys[key].key != 0 && s.keys[COUNT + key].key != 0 {
                keytext.push_str(&format!("   /   {}", s.keys[COUNT + key].label()));
            }
            let size = if text_width(&self.bold, &keytext, 14.) > 430 {
                12.
            } else {
                14.
            };
            p.label(
                &self.bold,
                937 - text_width(&self.bold, &keytext, size),
                y,
                size,
                &keytext,
                QUIET,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_controls_are_reachable() {
        let d = Design::load().unwrap();
        let prefs = Settings::default();
        for tab in [
            Tab::Studio,
            Tab::Shortcuts,
            Tab::Toolbar,
            Tab::Canvas,
            Tab::Guide,
            Tab::CanvasKeys,
        ] {
            let state = Panel {
                tab,
                ..Default::default()
            };
            let p = d.panel(&prefs, &state, None, 0.);
            for (hit, [x, y, w, h]) in &p.areas {
                if *hit != Hit::Move {
                    assert_eq!(p.at(x + w / 2, y + h / 2), Some(*hit), "{tab:?}");
                }
            }
            if tab == Tab::Shortcuts {
                assert_eq!(
                    p.areas
                        .iter()
                        .filter(|(hit, _)| matches!(hit, Hit::Record(_)))
                        .count(),
                    SLOTS
                );
            }
        }
    }
}
