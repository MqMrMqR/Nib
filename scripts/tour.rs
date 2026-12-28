//! Illustration for the README. Renders the real tool shelf and ink over an example player.
use super::*;
use std::f32::consts::TAU;

fn circle(t: f32) -> Pt {
    let a = t * TAU * 1.08 - 1.15;
    Pt(
        748. + (74. + 6. * t) * a.cos() - 5. * a.sin(),
        161. + (61. + 4. * t) * a.sin() + 5. * a.cos(),
    )
}

fn pointer(p: &mut Scene, Pt(x, y): Pt) {
    let mut b = PathBuilder::new();
    b.move_to(x, y);
    for (u, v) in [
        (28., 18.),
        (17., 20.),
        (23., 32.),
        (16., 35.),
        (10., 23.),
        (2., 31.),
    ] {
        b.line_to(x + u, y + v);
    }
    b.close();
    let path = b.finish().unwrap();
    p.image.fill_path(
        &path,
        &paint(0xffffff, 255),
        FillRule::Winding,
        Transform::identity(),
        None,
    );
    p.image.stroke_path(
        &path,
        &paint(0x0a211a, 255),
        &stroke(2.4),
        Transform::identity(),
        None,
    );
}

#[test]
#[ignore = "renders a sample desktop animation"]
fn tour() {
    let d = Design::load().unwrap();
    let sky = Pixmap::load_png("Preview/Alpine.png").unwrap();
    std::fs::create_dir_all("dist/frames").unwrap();
    std::fs::create_dir_all("dist/styles").unwrap();
    for frame in 0..192 {
        let mut p = Scene::new((1080, 552), None);
        let is_board = (126..178).contains(&frame);
        let point = (74..126).contains(&frame) || frame >= 178;
        let mode = if is_board {
            Mode::Board
        } else if point {
            Mode::Pointer
        } else {
            Mode::Draw
        };
        let mut s = Settings::default();
        let (tool, caption, shortcut) = match frame {
            0..40 => (Tool::Pen, "Circle a detail", "D"),
            40..74 => (Tool::Arrow, "Point it out", ""),
            74..126 => (Tool::Arrow, "Use the app underneath", "P"),
            126..137 => (Tool::Arrow, "Switch to a chalkboard", "B"),
            137..161 => (Tool::Arrow, "Move a selection", "Free"),
            161..178 => (Tool::Arrow, "Clear all ink", "C"),
            _ => (Tool::Arrow, "Back to your desktop", "P"),
        };
        if frame >= 40 {
            s.shade = 1;
        }
        if is_board {
            board(&mut p.image, 1.);
        } else {
            p.image.fill(Color::from_rgba8(230, 235, 220, 255));
            p.image.draw_pixmap(
                0,
                0,
                sky.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
            p.fill([23, 350, 1034, 61], 16, 0x071b1c, 220);
            let played = !(100..=160).contains(&frame);
            if played {
                for x in [49, 59] {
                    p.rect([x, 371, 5, 19], 2, CREAM);
                }
            } else {
                p.line(44, 368, &[(5, 2), (21, 12), (5, 22), (5, 2)], CREAM);
            }
            let progress = if frame < 100 {
                frame
            } else if frame > 160 {
                frame - 60
            } else {
                100
            };
            p.label(
                &d.bold,
                92,
                386,
                15.,
                &format!("00:{:02}", 12 + progress / 16),
                CREAM,
            );
            p.rect([161, 379, 777, 4], 2, 0x546966);
            p.rect([161, 379, 185 + progress * 2, 4], 2, MINT);
            p.dot(346 + progress * 2, 381, 6., MINT);
            p.label(&d.bold, 967, 386, 15., "00:32", CREAM);
        }
        let mut ink = Ink::default();
        let n = (frame - 6).clamp(0, 30);
        if frame >= 6 {
            ink.start(Mark::new(Tool::Pen, PALETTE[0], 5., circle(0.)));
            for i in 1..=n * 3 {
                ink.drag(circle(i as f32 / 90.));
            }
            if frame >= 36 {
                ink.finish();
            }
        }
        let t = ((frame as f32 - 46.) / 16.).clamp(0., 1.);
        let end = Pt(445. + 210. * t, 251. - 68. * t);
        if frame >= 46 {
            ink.start(Mark::new(Tool::Arrow, PALETTE[1], 6., Pt(445., 251.)));
            ink.drag(end);
            if frame >= 62 {
                ink.finish();
            }
        }
        if frame >= 161 {
            ink.clear();
        }
        let free = (137..161).contains(&frame);
        let t = ((frame as f32 - 140.) / 16.).clamp(0., 1.);
        let movement = t * t * (3. - 2. * t);
        let q = Pt(445. - 160. * movement, 251. + 100. * movement);
        if free {
            ink.free = true;
            ink.edit(Edit::All);
            ink.begin_edit(Pt(445., 251.), false, false);
            ink.drag_edit(q, false);
        }
        ink.draw(&mut p.image, Pt::default());
        if free {
            ink.handles(&mut p.image, Pt::default());
            pointer(&mut p, q);
        }
        let w = text_width(&d.bold, caption, 18.) + 48;
        p.fill([27, 25, w, 50], 15, 0x0c2723, 239);
        p.label(&d.bold, 51, 57, 18., caption, CREAM);
        if !shortcut.is_empty() {
            let key = if free {
                "Button 5".to_owned()
            } else if frame < 40 || (74..126).contains(&frame) {
                "Ctrl + Button 4".to_string()
            } else {
                format!("Ctrl + Alt + Shift + {shortcut}")
            };
            p.rect([27, 84, 183, 32], 10, YELLOW);
            p.center(&d.bold, 118, 105, 14., &key, FOREST);
        }
        if mode != Mode::Pointer {
            let dock = d.dock(&s, mode, tool, &ink, None, 3);
            let progress = if frame < 74 {
                (frame as f32 / 4.).min(1.)
            } else {
                ((frame as f32 - 126.) / 4.).clamp(0., 1.)
            };
            let bar = crate::edge::Slide::default().frame(&dock.image, 3, progress);
            p.image.draw_pixmap(
                (1080 - DOCK.0) / 2,
                442,
                bar.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
        match frame {
            0..40 => {
                let Pt(x, y) = circle(n as f32 / 30.);
                p.dot(x as _, y as _, 7., FOREST);
                p.dot(x as _, y as _, 4., YELLOW);
            }
            40..74 => {
                p.dot(end.0 as _, end.1 as _, 7., FOREST);
                p.dot(end.0 as _, end.1 as _, 4., PALETTE[1]);
            }
            74..126 => {
                let u = ((frame - 78) as f32 / 21.).clamp(0., 1.);
                let f = u * u * (3. - 2. * u);
                if (99..106).contains(&frame) {
                    p.fill([33, 358, 46, 46], 23, MINT, 100);
                }
                pointer(&mut p, Pt(649. - 593. * f, 191. + 188. * f));
            }
            178.. => pointer(&mut p, Pt(54., 377.)),
            _ => {}
        }
        p.image
            .save_png(format!("dist/frames/{frame:03}.png"))
            .unwrap();
    }
    for frame in 0..80 {
        let mut p = Scene::new((1080, 552), None);
        board(&mut p.image, 1.);
        p.label(&d.bold, 38, 60, 30., "Eight ways to draw", CREAM);
        p.label(
            &d.body,
            731,
            57,
            18.,
            "Next style     Ctrl + Alt + Shift + I",
            MINT,
        );
        for (i, style) in STYLES.into_iter().enumerate() {
            let x = 26 + (i % 4) as i32 * 260;
            let y = 90 + (i / 4) as i32 * 218;
            let phase = frame as f32 / 20.;
            let color = [
                0xffd257, 0x90cdff, 0xff7066, 0xe189ff, 0xffd257, 0xfff5de, 0x79ecc5, 0xff7970,
            ][i];
            p.rect([x, y, 247, 205], 18, 0x102e28);
            p.label(&d.bold, x + 19, y + 36, 19., style.name(), CREAM);
            let mut part = Pixmap::new(231, 148).unwrap();
            let prefs = Settings {
                style,
                lifetime: 2,
                ..Default::default()
            };
            let mut mark = Mark::new(Tool::Pen, color, 6., Pt(18., 55.)).styled(&prefs);
            let count = if style == Style::Laser {
                (phase * 110.).min(105.) as usize
            } else {
                105
            };
            for step in 1..=count {
                let t = step as f32 / 105.;
                mark.extend(Pt(
                    18. + t * 196.,
                    55. + (t * TAU * 1.5).sin() * 19. - t * 18.,
                ));
            }
            let age = if style == Style::Laser {
                (phase - 1.).max(0.)
            } else {
                phase
            };
            mark.render_at(&mut part, Pt::default(), age, false);
            p.image.draw_pixmap(
                x + 8,
                y + 49,
                part.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
        p.image
            .save_png(format!("dist/styles/{frame:03}.png"))
            .unwrap();
    }
}
