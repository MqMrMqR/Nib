use super::*;

pub(super) struct Drop {
    source: Pt,
    pub(super) end: Pt,
    bead: Pt,
    radius: f32,
    detached: bool,
}
impl Drop {
    pub(super) fn hit(&self, a: Pt, b: Pt, r: f32) -> bool {
        near(a, b, self.source, self.end, r) || self.bead.distance_to(a, b) <= r + self.radius
    }
}
fn noise(n: u32) -> f32 {
    let mut v = n.wrapping_mul(0x9e3779b9);
    v ^= v >> 16;
    v = v.wrapping_mul(0x7feb352d);
    (v ^ (v >> 15)) as f32 / u32::MAX as f32
}
fn circle(pic: &mut Pixmap, p: Pt, r: f32, ink: &Paint, tr: Transform) {
    if let Some(path) = PathBuilder::from_circle(p.0, p.1, r) {
        pic.fill_path(&path, ink, FillRule::Winding, tr, None);
    }
}
fn line_path(points: &[Pt], smooth: bool) -> Option<Path> {
    let mut path = PathBuilder::new();
    path.move_to(points[0].0, points[0].1);
    for (i, &Pt(x, y)) in points.iter().enumerate().skip(1) {
        if smooth && i + 1 < points.len() {
            let p = points[i + 1];
            path.quad_to(x, y, (x + p.0) / 2., (y + p.1) / 2.);
        } else {
            path.line_to(x, y);
        }
    }
    path.finish()
}

// Uniform arc-length sampling keeps droplet spacing independent of mouse report rate.
fn samples(lines: &[Vec<Pt>], spacing: f32, limit: usize) -> Vec<Pt> {
    let mut pts = Vec::new();
    for line in lines {
        let mut next = 0.;
        for pair in line.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let len = a.distance(b);
            while next < len {
                let t = next / len;
                pts.push(Pt(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
                if pts.len() >= limit {
                    return pts;
                }
                next += spacing;
            }
            next -= len;
        }
    }
    if pts.is_empty() {
        pts.push(lines[0][0]);
    }
    pts
}
impl Mark {
    pub(super) fn age(&self) -> f32 {
        self.released.map_or(0., |t| t.elapsed().as_secs_f32())
    }
    pub(super) fn expired(&self) -> bool {
        matches!(self.style, Style::Fade | Style::Laser) && self.age() >= self.life
    }
    pub(super) fn moving(&self) -> bool {
        if self.media.as_ref().is_some_and(|m| m.frames.len() > 1) {
            return true;
        }
        match self.style {
            Style::Pulse | Style::Fade | Style::Laser => true,
            Style::Liquid => self.age() * self.speed < 7.5,
            _ => false,
        }
    }
    fn visibility(&self, age: f32) -> f32 {
        let q = age / self.life;
        match self.style {
            Style::Fade => ((1. - q) * 3.).clamp(0., 1.),
            Style::Laser => (1. - q).clamp(0., 1.),
            Style::Pulse => (0.5 + 0.65 * (q * std::f32::consts::TAU).cos()).clamp(0., 1.),
            _ => 1.,
        }
    }
    pub(super) fn drops(&self, age: f32) -> Vec<Drop> {
        let width = self.width.clamp(3., 24.);
        let samples = samples(&self.contours(), (width * 3.2).max(18.), 110);
        let mut result = Vec::new();
        let seed = self.points[0].0.to_bits().rotate_left(5) ^ self.points[0].1.to_bits();
        for (i, p) in samples.iter().enumerate() {
            let n = seed.wrapping_add(i as u32 * 5);
            let mass = noise(n);
            if i > 0 && (mass < 0.32 || (p.0 - samples[i - 1].0).abs() < 5.) {
                continue;
            }
            let t = (age * self.speed - 0.88 * noise(n.wrapping_add(1))).max(0.);
            let wet = 0.8 + 1.75 * noise(n.wrapping_add(2));
            let time = t.min(wet);
            let radius = width * (0.47 + 0.6 * mass);
            // Gravity with linear drag while attached. A finite amount of paint
            // feeds the rivulet. The heavier beads then enter free fall.
            let tau = 0.20 + 0.19 * mass;
            let travel = (29. + 81. * mass) * (time - tau * (1. - (-time / tau).exp()));
            let end = Pt(
                p.0 + (noise(n.wrapping_add(3)) - 0.5) * travel * 0.06,
                p.1 + travel,
            );
            let free = if mass > 0.61 { (t - wet).max(0.) } else { 0. };
            let bead = Pt(end.0, end.1 + 60. * free + 490. * free * free);
            result.push(Drop {
                source: *p,
                end,
                bead,
                radius: radius * (0.4 + 0.6 * (4. * time).min(1.)),
                detached: free > 0.,
            });
        }
        result
    }
    fn liquid(&self, pic: &mut Pixmap, tr: Transform, alpha: u8, age: f32) {
        let ink = paint(self.rgb, alpha);
        for d in self.drops(age) {
            // Surface tension broadens the neck at the stroke, then narrows
            // it into a small rivulet before a rounded bead.
            let Pt(x, y) = d.source;
            let Pt(u, v) = d.end;
            let r = d.radius;
            if v - y > r {
                let h = (v - y).min(r * 3.);
                let sway = ((x + y) * 0.23).sin() * r * 0.65;
                let mid = y + (v - y) * 0.5;
                let mut neck = PathBuilder::new();
                neck.move_to(x - 1.6 * r, y);
                neck.cubic_to(
                    x - r * 0.32,
                    y + h * 0.2,
                    x - r * 0.45,
                    y + h * 0.5,
                    x - r * 0.4,
                    y + h,
                );
                neck.cubic_to(
                    x + sway - r * 0.38,
                    mid,
                    u - r * 0.26,
                    v - r,
                    u - r * 0.67,
                    v,
                );
                neck.line_to(u + r * 0.67, v);
                neck.cubic_to(
                    u + r * 0.26,
                    v - r,
                    x + sway + r * 0.46,
                    mid,
                    x + r * 0.4,
                    y + h,
                );
                neck.cubic_to(
                    x + r * 0.45,
                    y + h * 0.5,
                    x + r * 0.32,
                    y + h * 0.2,
                    x + 1.6 * r,
                    y,
                );
                neck.close();
                if let Some(path) = neck.finish() {
                    pic.fill_path(&path, &ink, FillRule::Winding, tr, None);
                }
            }
            if d.detached {
                circle(pic, d.end, d.radius * 0.6, &ink, tr);
            }
            if d.bead.1 * tr.sy + d.bead.0 * tr.ky + tr.ty > pic.height() as f32 + 2. * d.radius {
                continue;
            }
            circle(pic, d.bead, d.radius, &ink, tr);
            let gleam = Pt(d.bead.0 - d.radius * 0.3, d.bead.1 - d.radius * 0.4);
            circle(pic, gleam, d.radius * 0.28, &paint(0xffffff, alpha / 2), tr);
        }
    }

    pub fn draw(&self, pic: &mut Pixmap, origin: Pt) {
        self.render_at(pic, origin, self.age(), self.released.is_none());
    }
    pub(super) fn draw_with(&self, pic: &mut Pixmap, origin: Pt, view: Pose) {
        self.render_pose(
            pic,
            self.pose.then(view).matrix(origin),
            self.age(),
            self.released.is_none(),
        )
    }
    pub fn render_at(&self, pic: &mut Pixmap, origin: Pt, age: f32, draft: bool) {
        self.render_pose(pic, self.pose.matrix(origin), age, draft)
    }
    fn render_pose(&self, pic: &mut Pixmap, tr: Transform, age: f32, draft: bool) {
        if let Some(media) = &self.media {
            pic.draw_pixmap(
                0,
                0,
                media.frame(age).as_ref(),
                &PixmapPaint {
                    quality: FilterQuality::Bilinear,
                    ..Default::default()
                },
                tr,
                None,
            );
            return;
        }
        let coverage = self.visibility(age) * self.opacity as f32 / 100.;
        let alpha = if self.tool == Tool::Marker {
            100.
        } else {
            255.
        };
        let a = (alpha * coverage).round() as u8;
        if a == 0 {
            return;
        }
        let mut contours = self.contours();
        let freehand = matches!(self.tool, Tool::Pen | Tool::Marker);
        if self.style == Style::Laser && freehand && self.points.len() > 1 {
            let clock = if draft {
                self.started.elapsed().as_secs_f32()
            } else {
                self.stamps.last().unwrap() + age
            };
            let first = self.stamps.partition_point(|t| clock - t > self.life);
            let swept = if draft {
                0
            } else {
                ((self.points.len() - 1) as f32 * (age / self.life).powf(1.5)) as usize
            };
            contours[0] = self.points[first.max(swept).min(self.points.len() - 1)..].to_vec();
        }
        let draw = |pic: &mut Pixmap, line: &[Pt], w: f32, color: &Paint| {
            if line.len() == 1 {
                circle(pic, line[0], w / 2., color, tr);
            } else if let Some(path) = line_path(line, freehand && self.smooth) {
                pic.stroke_path(&path, color, &stroke(w), tr, None);
            }
        };
        let mut ink = paint(self.rgb, a);
        if self.style == Style::Prism {
            let (mut min, mut max) = (self.points[0], self.points[0]);
            for &Pt(x, y) in &self.points {
                min = Pt(min.0.min(x), min.1.min(y));
                max = Pt(max.0.max(x), max.1.max(y));
            }
            let colors = [0xff686e, 0xffca54, 0x6cf6af, 0x5ddafa, 0x9382ff, 0xff87c4];
            let stops = colors
                .iter()
                .enumerate()
                .map(|(i, &c)| {
                    GradientStop::new(
                        i as f32 / 5.,
                        Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, a),
                    )
                })
                .collect();
            if let Some(g) = LinearGradient::new(
                Point::from_xy(min.0, min.1),
                Point::from_xy(max.0, max.1),
                stops,
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                ink.shader = g;
            }
        }
        for line in &contours {
            match self.style {
                Style::Neon | Style::Laser => {
                    if self.style == Style::Laser {
                        let tip = *line.last().unwrap();
                        circle(pic, tip, self.width * 2.2, &paint(self.rgb, a / 3), tr);
                        circle(pic, tip, self.width, &ink, tr);
                        circle(pic, tip, self.width * 0.6, &paint(0xffffff, a), tr);
                    }
                    for (scale, opacity) in [(5., 0.07), (3., 0.12), (1.8, 0.28)] {
                        draw(
                            pic,
                            line,
                            self.width * scale,
                            &paint(self.rgb, (opacity * a as f32) as u8),
                        );
                    }
                    draw(pic, line, self.width, &ink);
                    draw(pic, line, (self.width * 0.42).max(1.), &paint(0xffffff, a));
                }
                Style::Chalk => draw(pic, line, self.width, &paint(self.rgb, a / 2)),
                _ => draw(pic, line, self.width, &ink),
            }
        }
        if self.style == Style::Liquid && !draft {
            self.liquid(pic, tr, a, age);
        }
        if self.style == Style::Chalk {
            let size = self.width.max(3.);
            for (i, p) in samples(&contours, 0.7, 9000).iter().enumerate() {
                let n = i as u32 * 3;
                let pt = Pt(
                    p.0 + (noise(n) - 0.5) * size * 1.4,
                    p.1 + (noise(n.wrapping_add(1)) - 0.5) * size * 1.4,
                );
                circle(
                    pic,
                    pt,
                    (size * 0.15).max(0.65),
                    &paint(self.rgb, (noise(n.wrapping_add(2)) * a as f32) as u8),
                    tr,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn liquid_runs_then_dries_and_can_be_erased() {
        let mut m = Mark::new(Tool::Pen, 0xffcc00, 8., Pt(5., 5.));
        m.style = Style::Liquid;
        m.extend(Pt(300., 5.));
        let a = m.drops(0.);
        let b = m.drops(1.);
        let c = m.drops(4.);
        assert!(b[0].end.1 > a[0].end.1);
        assert!(c.iter().any(|d| d.detached && d.bead.1 > d.end.1));
        assert!(c[0].hit(c[0].end, c[0].end, 3.));
        assert_eq!(c[0].end, m.drops(7.)[0].end);
    }
    #[test]
    fn fade_expires_pulse_returns() {
        let mut m = Mark::new(Tool::Pen, 0xffffff, 4., Pt(10., 10.));
        m.style = Style::Fade;
        assert_eq!(m.visibility(0.), 1.);
        assert_eq!(m.visibility(5.), 0.);
        m.style = Style::Pulse;
        assert_eq!(m.visibility(2.5), 0.);
        assert_eq!(m.visibility(5.), 1.);
    }
    #[test]
    fn all_styles_draw_for_every_tool() {
        for style in STYLES {
            for tool in TOOLS.into_iter().take(6) {
                let mut m = Mark::new(tool, 0xffffff, 4., Pt(10., 10.));
                m.extend(Pt(42., 42.));
                m.style = style;
                let mut p = Pixmap::new(64, 64).unwrap();
                m.render_at(&mut p, Pt::default(), 0.3, false);
                assert!(p.data().iter().any(|x| *x != 0), "{style:?} {tool:?}");
            }
        }
    }
}
