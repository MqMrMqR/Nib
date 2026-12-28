use super::*;

pub fn dock_size(side: usize) -> (i32, i32) {
    if matches!(side, 2 | 4) {
        (328, 866)
    } else {
        DOCK
    }
}

struct Bar<'a> {
    design: &'a Design,
    scene: Scene,
    side: usize,
    tip: Option<(i32, String)>,
    across: i32,
    pos: i32,
}
impl Bar<'_> {
    fn vertical(&self) -> bool {
        matches!(self.side, 2 | 4)
    }
    fn rect(&self, pos: i32, length: i32, thick: i32) -> [i32; 4] {
        let a = self.across - thick / 2;
        if self.vertical() {
            [a, pos, thick, length]
        } else {
            [pos, a, length, thick]
        }
    }
    fn tile(
        &mut self,
        hit: Hit,
        len: i32,
        label: &str,
        on: bool,
        enabled: bool,
    ) -> (i32, i32, bool) {
        let r = self.rect(self.pos, len - 2, 40);
        let [x, y, w, h] = r;
        let hot = self.scene.area(hit, r);
        if hot {
            self.tip = Some((self.pos + len / 2, label.to_string()));
        }
        if hot || on {
            self.scene.rect(
                r,
                10,
                if !enabled {
                    0x27433e
                } else if on {
                    0x376451
                } else {
                    0x31574d
                },
            );
        }
        self.pos += len;
        (x + w / 2, y + h / 2, hot)
    }
    fn button(&mut self, hit: Hit, len: i32, label: &str, on: bool, enabled: bool) {
        let (x, y, _) = self.tile(hit, len, label, on, enabled);
        let c = if !enabled {
            0x749188
        } else if on {
            YELLOW
        } else if matches!(hit, Hit::Run(Action::Clear) | Hit::Edit(Edit::Delete)) {
            0xff9b86
        } else {
            CREAM
        };
        let icon = match hit {
            Hit::Edit(Edit::Delete) => Hit::Run(Action::Clear),
            _ => hit,
        };
        if hit == Hit::Run(Action::Dock) {
            let (u, v) = match self.side {
                1 => (0, -1),
                2 => (1, 0),
                4 => (-1, 0),
                _ => (0, 1),
            };
            self.scene.line(
                x,
                y,
                &[
                    (-7 * v - 3 * u, 7 * u - 3 * v),
                    (4 * u, 4 * v),
                    (7 * v - 3 * u, -7 * u - 3 * v),
                ],
                c,
            );
        } else {
            self.scene.icon(x - 12, y - 12, icon, c);
        }
    }
    fn colors(&mut self, s: &Settings) {
        let start = self.pos;
        for (i, &c) in s.palette.iter().enumerate() {
            let n = i as i32;
            let (r, center) = if self.vertical() {
                (
                    [
                        self.across - 23 + (n % 2) * 23,
                        start + (n / 2) * 23,
                        23,
                        23,
                    ],
                    start + (n / 2) * 23 + 11,
                )
            } else {
                (self.rect(start + n * 22, 22, 46), start + n * 22 + 11)
            };
            let hot = self.scene.area(Hit::Chalk(i), r);
            if hot {
                let name = [
                    "Honey", "Coral", "Mint", "Sky", "Lilac", "Rose", "White", "Ink",
                ][i];
                self.tip = Some((
                    center,
                    if c == PALETTE[i] {
                        name.into()
                    } else {
                        format!("#{c:06X}")
                    },
                ));
            }
            if self.vertical() {
                let (x, y) = (r[0] + 11, r[1] + 11);
                if i == s.shade || hot {
                    self.scene.dot(x, y, 10.5, CREAM);
                    self.scene.dot(x, y, 9., FOREST);
                }
                self.scene.dot(x, y, 7.8, c);
            } else {
                let x = r[0] + 3;
                let height = if i == s.shade {
                    37
                } else if hot {
                    33
                } else {
                    26
                };
                let y = self.across + 17 - height;
                self.scene.rect([x, y, 16, height], 4, c);
                self.scene.fill([x, y + 1, 16, 5], 3, 0xffffff, 78);
                self.scene.fill([x + 12, y + 3, 4, height - 5], 2, 0, 39);
                if i == s.shade {
                    self.scene.rect([x + 2, y + 40, 12, 2], 1, c);
                }
            }
        }
        self.pos += if self.vertical() { 92 } else { 176 };
    }
    fn finish(mut self) -> Scene {
        if let Some((mid, label)) = self.tip {
            let f = &self.design.bold;
            let size = 13f32.min(13. * 224. / text_width(f, &label, 13.).max(1) as f32);
            let w = text_width(f, &label, size) + 26;
            let (x, y) = match self.side {
                2 => (self.across - 39 - w, mid - 15),
                4 => (self.across + 39, mid - 15),
                1 => (mid - w / 2, 75),
                _ => (mid - w / 2, 3),
            };
            let x = x.clamp(3, self.scene.image.width() as i32 - w - 3);
            let y = y.clamp(3, self.scene.image.height() as i32 - 33);
            self.scene.rect([x, y, w, 30], 10, 0x779587);
            self.scene.rect([x + 1, y + 1, w - 2, 28], 9, FOREST);
            self.scene.center(f, x + w / 2, y + 20, size, &label, CREAM);
        }
        self.scene
    }
}
impl Design {
    pub fn dock(
        &self,
        s: &Settings,
        mode: Mode,
        tool: Tool,
        ink: &Ink,
        hover: Option<Hit>,
        side: usize,
    ) -> Scene {
        let size = dock_size(side);
        let across = match side {
            1 | 4 => 35,
            2 => size.0 - 35,
            _ => size.1 - 35,
        };
        let mut bar = Bar {
            design: self,
            scene: Scene::new(size, hover),
            side,
            tip: None,
            across,
            pos: 8,
        };
        let vertical = bar.vertical();
        let length = if vertical { size.1 } else { size.0 };
        for i in (0..=4).rev() {
            bar.scene.fill(
                bar.rect(5 - i, length - 10 + i * 2, 60 + i * 2),
                16 + i,
                0x081a12,
                26,
            );
        }
        bar.scene.rect(bar.rect(5, length - 10, 60), 16, 0x52766a);
        bar.scene.rect(bar.rect(6, length - 12, 58), 15, 0x102f29);
        let (x, y, _) = bar.tile(Hit::Move, 23, "Drag to a screen edge", false, true);
        for dx in [-3, 3] {
            for dy in [-6, 0, 6] {
                bar.scene.dot(x + dx, y + dy, 1.5, 0x91a89d);
            }
        }
        let (name, c) = if ink.free {
            ("Free", MINT)
        } else if mode == Mode::Board {
            ("Board", MINT)
        } else {
            ("Draw", YELLOW)
        };
        let len = if vertical { 44 } else { 90 };
        let r = bar.rect(bar.pos, len - 2, 40);
        let (x, y, hot) = bar.tile(
            Hit::Run(Action::Pointer),
            len,
            "Use pointer    Right-click",
            false,
            true,
        );
        bar.scene.rect(r, 11, if hot { CREAM } else { c });
        if !vertical {
            bar.scene
                .icon(x - 35, y - 12, Hit::Run(Action::Draw), FOREST);
        }
        bar.scene.center(
            &self.bold,
            x + if vertical { 0 } else { 12 },
            y + 5,
            if vertical { 12. } else { 14. },
            name,
            FOREST,
        );
        bar.pos += 4;
        bar.button(
            Hit::Run(Action::Free),
            38,
            if ink.free {
                "Leave Free mode"
            } else {
                "Select    V  /  S"
            },
            ink.free,
            true,
        );
        if ink.free {
            let count = ink.selection_len();
            let width = if vertical { 40 } else { 46 };
            bar.button(
                Hit::Tool(Tool::Pen),
                width,
                "Pencil    P  /  B",
                false,
                true,
            );
            for (cmd, title, enabled) in [
                (Edit::All, "Select all    Ctrl + A", true),
                (Edit::Copy, "Copy    Ctrl + C", count > 0),
                (Edit::Paste, "Paste    Ctrl + V", true),
                (Edit::Duplicate, "Duplicate    Ctrl + D", count > 0),
                (Edit::Group, "Group    Ctrl + G", count > 1),
                (Edit::Ungroup, "Ungroup    Ctrl + Shift + G", count > 0),
                (Edit::Front, "Bring to front    Ctrl + ]", count > 0),
                (Edit::Back, "Send to back    Ctrl + [", count > 0),
                (Edit::Delete, "Delete    Backspace", count > 0),
            ] {
                bar.button(Hit::Edit(cmd), width, title, false, enabled);
            }
            let n = length - 10 - 8 * 38 - bar.pos;
            let r = bar.rect(bar.pos + 3, n - 6, 36);
            bar.scene.rect(r, 10, 0x244a40);
            let (x, y, _) = bar.tile(Hit::Keys, n, "Canvas shortcuts    Ctrl + /", false, true);
            if vertical {
                bar.scene
                    .center(&self.bold, x, y - 3, 14., &count.to_string(), MINT);
                bar.scene.center(&self.bold, x, y + 13, 10., "items", CREAM);
            } else {
                bar.scene.center(
                    &self.bold,
                    x,
                    y - 1,
                    13.,
                    &format!("{count} selected"),
                    MINT,
                );
                bar.scene.center(
                    &self.body,
                    x,
                    y + 12,
                    11.,
                    &format!("{:.0}% zoom", ink.view.scale * 100.),
                    CREAM,
                );
            }
        } else {
            for (i, t) in TOOLS.into_iter().enumerate() {
                bar.button(
                    Hit::Tool(t),
                    38,
                    [
                        "Pencil    P  /  B",
                        "Highlighter    H",
                        "Line    L",
                        "Arrow    A",
                        "Rectangle    R",
                        "Ellipse    O",
                        "Stroke eraser    E",
                    ][i],
                    tool == t,
                    true,
                );
            }
            bar.pos += 3;
            bar.colors(s);
            let (x, y, _) = bar.tile(
                Hit::Size,
                38,
                &format!("Width   {} px    ·    Click or scroll", WIDTHS[s.size]),
                false,
                true,
            );
            bar.scene.dot(x, y, 13., 0x567569);
            bar.scene.dot(x, y, 12., FOREST);
            bar.scene.dot(x, y, WIDTHS[s.size] as f32 / 2., CREAM);
            let n = length - 10 - 8 * 38 - bar.pos;
            let (x, y, _) = bar.tile(
                Hit::Run(Action::Style),
                n,
                &format!("Next style    {}", s.label(9)),
                false,
                true,
            );
            bar.scene.center(
                &self.bold,
                x,
                y + 5,
                if vertical { 11. } else { 14. },
                s.style.name(),
                MINT,
            );
        }
        bar.button(Hit::Text, 38, "Text    T", false, true);
        bar.button(Hit::InsertImage, 38, "Image or GIF    G", false, true);
        bar.button(
            Hit::Run(Action::Undo),
            38,
            "Undo    Ctrl + Z",
            false,
            ink.can_undo(),
        );
        bar.button(
            Hit::Run(Action::Redo),
            38,
            "Redo    Ctrl + Shift + Z",
            false,
            ink.can_redo(),
        );
        bar.button(Hit::Run(Action::Clear), 38, "Clear all", false, true);
        bar.button(
            Hit::Run(Action::Board),
            38,
            "Chalkboard",
            mode == Mode::Board,
            true,
        );
        bar.button(Hit::Guide, 38, "Control center", false, true);
        bar.button(Hit::Run(Action::Dock), 38, "Hide toolbar", false, true);
        bar.finish()
    }
}
