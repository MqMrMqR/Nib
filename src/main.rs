#![windows_subsystem = "windows"]
mod buttons;
mod commands;
mod edge;
mod ink;
mod media;
mod native;
mod settings;
mod ui;

use ink::*;
use native::*;
use settings::*;
use std::{ptr::null_mut, time::Instant};
use tiny_skia::{Color, Pixmap};
use ui::*;
type Result<T> = std::result::Result<T, String>;

struct Canvas {
    window: Window,
    base: Pixmap,
    frame: Pixmap,
    origin: Pt,
}
impl Canvas {
    fn new() -> Result<Self> {
        let r = desktop();
        let mut window = Window::new("Nib · Ink", false, true)?;
        window.x = r.left;
        window.y = r.top;
        let base = Pixmap::new((r.right - r.left) as _, (r.bottom - r.top) as _)
            .ok_or("Invalid desktop size")?;
        Ok(Self {
            window,
            frame: base.clone(),
            base,
            origin: Pt(r.left as _, r.top as _),
        })
    }

    fn render(&mut self, mode: Mode, ink: &Ink, s: &Settings) -> Result<()> {
        match mode {
            Mode::Pointer => self.base.fill(Color::TRANSPARENT),
            // Empty pixels of a layered window only receive clicks if alpha is nonzero.
            Mode::Draw => self.base.fill(Color::from_rgba8(0, 0, 0, 1)),
            Mode::Board => paper(&mut self.base, monitor(cursor()).1, s),
        }
        ink.settled(&mut self.base, self.origin);
        if ink.free {
            ink.handles(&mut self.base, self.origin);
        }
        if ink.active() && !ink.erasing() {
            self.preview(ink)
        } else {
            self.window.present(&self.base)
        }
    }
    fn preview(&mut self, ink: &Ink) -> Result<()> {
        self.frame.data_mut().copy_from_slice(self.base.data());
        ink.draw_draft(&mut self.frame, self.origin);
        self.window.present(&self.frame)
    }
}

struct App {
    canvas: Canvas,
    dock: Window,
    panel: Window,
    design: Design,
    tools: Scene,
    page: Scene,
    ink: Ink,
    mode: Mode,
    tool: Tool,
    settings: Settings,
    hidden: bool,
    dock_open: bool,
    side: usize,
    slide: edge::Slide,
    shift: (i32, i32),
    before_free: Mode,
    writer: Option<media::Writer>,
    notice: Option<(Instant, &'static str)>,
    keys: commands::CanvasKeys,
    panel_open: bool,
    controls: Panel,
    buttons: buttons::MouseKeys,
    auto: edge::AutoHide,
    timer_ms: u32,
    hover: Option<(HWND, Hit)>,
    moving: Option<(HWND, i32, i32)>,
}

impl App {
    fn create(settings: Settings) -> Result<Self> {
        let design = Design::load()?;
        let ink = Ink::default();
        let tools = design.dock(&settings, Mode::Pointer, Tool::Pen, &ink, None, 3);
        let controls = Panel::default();
        let page = design.panel(&settings, &controls, None, 0.);
        let mut dock = Window::new("Nib · Tools", false, false)?;
        dock.center(DOCK, true, cursor());
        let mut panel = Window::new("Nib", true, false)?;
        panel.center(PANEL, false, cursor());
        Ok(Self {
            canvas: Canvas::new()?,
            dock,
            panel,
            design,
            tools,
            page,
            ink,
            settings,
            mode: Mode::Pointer,
            tool: Tool::Pen,
            hidden: false,
            dock_open: false,
            side: 3,
            slide: edge::Slide::default(),
            shift: (0, 0),
            before_free: Mode::Draw,
            writer: None,
            notice: None,
            keys: commands::CanvasKeys::default(),
            panel_open: false,
            controls,
            buttons: buttons::MouseKeys::default(),
            auto: edge::AutoHide::default(),
            timer_ms: 0,
            hover: None,
            moving: None,
        })
    }

    fn hover_for(&self, h: HWND) -> Option<Hit> {
        self.hover.filter(|v| v.0 == h).map(|v| v.1)
    }
    fn show_frame(&mut self, now: Instant) -> Result<()> {
        let progress = self.slide.step(now);
        if !self.dock_open && !self.slide.animating() {
            self.dock.hide();
            return Ok(());
        }
        self.shift = edge::offset(self.side, progress);
        if progress >= 1. {
            self.dock.present(&self.tools.image)?;
        } else {
            self.dock
                .present(&self.slide.frame(&self.tools.image, self.side, progress))?;
        }
        self.dock.show(false);
        Ok(())
    }
    fn draw_dock(&mut self) -> Result<()> {
        if self.mode == Mode::Pointer || self.panel_open || self.hidden {
            self.dock_open = false;
            self.slide = edge::Slide::default();
            self.dock.hide();
            return Ok(());
        }
        self.slide.set(self.dock_open, Instant::now());
        if self.dock_open {
            self.tools = self.design.dock(
                &self.settings,
                self.mode,
                self.tool,
                &self.ink,
                self.hover_for(self.dock.h),
                self.side,
            );
        }
        self.show_frame(Instant::now())
    }
    fn draw_panel(&mut self) -> Result<()> {
        if self.panel_open && !self.panel.minimized() {
            self.page = self.design.panel(
                &self.settings,
                &self.controls,
                self.hover_for(self.panel.h),
                self.controls.preview_start.elapsed().as_secs_f32(),
            );
            self.panel.present(&self.page.image)?;
            self.panel.show(false);
        }
        Ok(())
    }
    fn draw_ink(&mut self) -> Result<()> {
        if self.hidden {
            return Ok(());
        }
        self.canvas.render(self.mode, &self.ink, &self.settings)?;
        if let Some((_, msg)) = self.notice {
            let r = monitor(cursor()).0;
            let pos = Pt(
                ((r.left + r.right) / 2) as f32 - self.canvas.origin.0,
                (r.top + 95) as f32 - self.canvas.origin.1,
            );
            self.design.message(&mut self.canvas.base, pos, msg);
            self.canvas.window.present(&self.canvas.base)?;
        }
        Ok(())
    }
    fn update(&mut self) -> Result<()> {
        self.canvas.window.pass_through(self.mode == Mode::Pointer);
        if self.hidden {
            self.canvas.window.hide();
        } else {
            self.draw_ink()?;
            self.canvas.window.show(false);
        }
        self.draw_dock()?;
        self.draw_panel()
    }
    fn restore_keys(&mut self) {
        self.controls.recording = None;
        let ok = self
            .buttons
            .configure(self.panel.h, self.settings.keys, false);
        self.controls.notice = match bind(self.panel.h, &self.settings.keys) {
            Some(i) => format!(
                "{} is unavailable. Choose another shortcut.",
                self.settings.keys[i].label()
            ),
            None if !ok => "Windows could not enable mouse shortcuts.".into(),
            _ => String::new(),
        };
    }
    fn change_keys(&mut self, keys: [Binding; SLOTS]) {
        let mut next = self.settings.clone();
        next.keys = keys;
        self.controls.recording = None;
        let issue = if !next.valid() {
            Some("Shortcut unavailable or already assigned. Try another combination.".into())
        } else if let Some(i) = bind(self.panel.h, &keys) {
            Some(format!("Windows could not register {}.", keys[i].label()))
        } else if !self.buttons.configure(self.panel.h, keys, false) {
            Some("Windows could not enable mouse shortcuts.".into())
        } else if next.save().is_err() {
            Some("Could not save settings in LocalAppData.".into())
        } else {
            None
        };
        if let Some(message) = issue {
            self.restore_keys();
            self.controls.notice = message;
        } else {
            self.settings = next;
            self.controls.notice.clear();
        }
    }
    fn close_panel(&mut self) {
        if self.controls.recording.is_some() {
            self.restore_keys();
        }
        self.controls.sketching = false;
        self.panel_open = false;
        self.panel.hide();
    }
    fn open_panel(&mut self, tab: Tab) -> Result<()> {
        if self.controls.recording.is_some() {
            self.restore_keys();
        }
        self.finish_drag();
        self.mode = Mode::Pointer;
        self.free(false);
        self.notice = None;
        self.input_mode(false);
        self.panel.restore();
        if !self.panel_open {
            self.panel.center(PANEL, false, cursor());
        }
        self.hover = None;
        self.panel_open = true;
        self.controls.tab = tab;
        self.controls.replay();
        self.update()?;
        self.panel.show(true);
        Ok(())
    }
    fn persist(&mut self) {
        if self.settings.save().is_err() {
            self.controls.notice = "Could not save preferences.".into();
        }
    }
    fn set_timer(&mut self) {
        let active = !self.hidden && self.ink.moving();
        let preview =
            self.panel_open && !self.panel.minimized() && self.controls.active(&self.settings);
        let ms = if self.slide.animating() {
            16
        } else if active {
            32
        } else if preview
            || self.notice.is_some()
            || (self.mode != Mode::Pointer && self.settings.auto_hide)
        {
            45
        } else {
            0
        };
        if self.timer_ms != ms {
            timer(self.panel.h, ms);
            self.timer_ms = ms;
        }
    }
    fn tick(&mut self) -> Result<()> {
        if self.panel_open && !self.panel.minimized() && self.controls.active(&self.settings) {
            self.design.preview(
                &mut self.page,
                &self.settings,
                &self.controls,
                self.controls.preview_start.elapsed().as_secs_f32(),
            );
            self.panel.present(&self.page.image)?;
        }
        if self
            .notice
            .is_some_and(|(start, _)| start.elapsed().as_millis() > 2100)
            && self.writer.is_none()
        {
            self.notice = None;
            self.draw_ink()?;
        }
        if !self.hidden {
            let changed = self.ink.expire();
            if changed || self.ink.moving() {
                self.draw_ink()?;
                if changed {
                    self.draw_dock()?;
                }
            }
        }
        if self.slide.animating() {
            self.show_frame(Instant::now())?;
        }
        if self.settings.auto_hide {
            self.check_edge(cursor(), Instant::now())?;
        }
        Ok(())
    }
    fn check_edge(&mut self, pt: POINT, now: Instant) -> Result<()> {
        if self.settings.auto_hide
            && self.mode != Mode::Pointer
            && !self.panel_open
            && !self.hidden
            && !self.ink.dragging()
            && self.writer.is_none()
            && self.moving.is_none()
            && !self.ink.active()
            && !self.controls.sketching
        {
            let screen = bounds(pt);
            let site = (
                edge::edge_at(pt, screen, self.settings.edge),
                screen.left,
                screen.top,
            );
            let inside = edge::over(&self.dock, pt, self.side);
            match self
                .auto
                .tick(&self.settings, now, site, inside, self.dock_open)
            {
                edge::Change::Show(side) => {
                    self.hover = None;
                    if self.side != side {
                        self.slide = edge::Slide::default();
                    }
                    self.side = side;
                    self.dock_open = true;
                    edge::place(&mut self.dock, pt, side);
                    self.draw_dock()?;
                }
                edge::Change::Hide => {
                    self.dock_open = false;
                    self.hover = None;
                    self.draw_dock()?;
                }
                edge::Change::None => {}
            }
        }
        Ok(())
    }
    fn finish_drag(&mut self) {
        self.ink.finish();
        if self.controls.sketching {
            self.controls.sketching = false;
            self.controls.replay();
        }
        self.moving = None;
        unsafe {
            if !GetCapture().is_null() {
                ReleaseCapture();
            }
        }
    }
    fn run(&mut self, a: Action) -> Result<()> {
        self.finish_drag();
        let was_pointer = self.mode == Mode::Pointer;
        if matches!(a, Action::Pointer | Action::Draw | Action::Ink) {
            self.free(false);
        }
        match a {
            Action::Free => {
                if self.ink.free {
                    self.notice = None;
                    self.mode = self.before_free;
                    self.free(false);
                } else {
                    self.free(true);
                    self.hint("Free mode    ·    Drag to select    ·    Ctrl + V to paste    ·    P for pencil");
                }
            }
            Action::Draw => {
                self.mode = if self.mode == Mode::Pointer {
                    Mode::Draw
                } else {
                    Mode::Pointer
                }
            }
            Action::Pointer => self.mode = Mode::Pointer,
            Action::Board => {
                self.free(false);
                self.mode = if self.mode == Mode::Board {
                    Mode::Draw
                } else {
                    Mode::Board
                }
            }
            Action::Undo => self.ink.undo(),
            Action::Redo => self.ink.redo(),
            Action::Clear => self.ink.clear(),
            Action::Ink => {
                self.mode = Mode::Pointer;
                self.hidden = !self.hidden;
            }
            Action::Dock => {
                if was_pointer {
                    return Ok(());
                }
                self.dock_open = !self.dock_open;
                if self.dock_open {
                    edge::place(&mut self.dock, cursor(), self.side);
                }
                self.auto.reset();
            }
            Action::Panel => return self.open_panel(Tab::Studio),
            Action::Color => {
                self.settings.shade = (self.settings.shade + 1) % PALETTE.len();
                self.persist();
            }
            Action::Width => {
                self.settings.size = (self.settings.size + 1) % WIDTHS.len();
                self.persist();
            }
            Action::Style => {
                self.settings.style = STYLES[(self.settings.style as usize + 1) % STYLES.len()];
                self.controls.replay();
                self.persist();
            }
        }
        if self.mode != Mode::Pointer {
            self.hidden = false;
            self.close_panel();
            if was_pointer {
                self.hover = None;
                self.auto.reset();
                self.side = if self.settings.edge == 0 {
                    self.side
                } else {
                    self.settings.edge
                };
                self.dock_open = !self.settings.auto_hide;
                edge::place(&mut self.dock, cursor(), self.side);
            }
        } else {
            self.notice = None;
            self.auto.reset();
        }
        self.input_mode(self.mode != Mode::Pointer);
        self.update()
    }
    fn pick(&mut self, hit: Hit) -> Result<()> {
        if self.controls.recording.is_some() && !matches!(hit, Hit::Record(_)) {
            self.restore_keys();
        }
        self.controls.notice.clear();
        match hit {
            Hit::Run(a) => return self.run(a),
            Hit::Zoom(z) => return self.zoom(z),
            Hit::Pan => return Ok(()),
            Hit::Select => {
                if !self.ink.free {
                    return self.run(Action::Free);
                }
                self.ink.deselect();
                return self.update();
            }
            Hit::Text => return self.start_text(),
            Hit::InsertImage => return self.open_image(),
            Hit::Edit(cmd) => return self.edit(cmd),
            Hit::Keys => return self.open_panel(Tab::CanvasKeys),
            Hit::Minimize => {
                self.panel.minimize();
                return Ok(());
            }
            Hit::Tool(t) => {
                self.finish_drag();
                self.free(false);
                self.notice = None;
                self.tool = t;
                if self.mode == Mode::Pointer {
                    return self.run(Action::Draw);
                }
                return self.update();
            }
            Hit::Chalk(n) => {
                self.settings.shade = n;
                if self.tool == Tool::Eraser {
                    self.tool = Tool::Pen;
                }
                self.persist();
                if self.mode == Mode::Pointer && !self.panel_open {
                    return self.run(Action::Draw);
                }
            }
            Hit::Size => return self.run(Action::Width),
            Hit::Guide => return self.open_panel(Tab::Studio),
            Hit::Tab(t) => return self.open_panel(t),
            Hit::Close => self.close_panel(),
            Hit::Quit => unsafe { PostQuitMessage(0) },
            Hit::Record(i) => {
                if self.controls.recording == Some(i) {
                    self.restore_keys();
                } else {
                    release(self.panel.h);
                    self.controls.recording = Some(i);
                    if !self
                        .buttons
                        .configure(self.panel.h, self.settings.keys, true)
                    {
                        self.controls.notice =
                            "Mouse input unavailable. Press a key combination.".into();
                    }
                }
            }
            Hit::Reset => self.change_keys(Settings::default().keys),
            Hit::Start | Hit::Practice => {
                self.close_panel();
                self.auto.reset();
                self.dock_open = true;
                return self.run(if hit == Hit::Start {
                    Action::Draw
                } else {
                    Action::Board
                });
            }
            Hit::SetStyle(style) => self.settings.style = style,
            Hit::Tune(a, step) => a.set(&mut self.settings, step),
            Hit::SetWidth(i) => self.settings.size = i,
            Hit::Smooth => self.settings.smooth = !self.settings.smooth,
            Hit::Launch => self.settings.studio_on_launch = !self.settings.studio_on_launch,
            Hit::ResetPalette => self.settings.palette = PALETTE,
            Hit::AutoHide => {
                self.settings.auto_hide = !self.settings.auto_hide;
                self.auto.reset();
            }
            Hit::ShowDock => {
                self.run(Action::Draw)?;
                self.dock_open = true;
                return self.draw_dock();
            }
            Hit::Edge(n) => {
                self.settings.edge = n;
                self.auto.reset();
            }
            Hit::Paper(i) => self.settings.board_paper = i,
            Hit::Grid => self.settings.grid = !self.settings.grid,
            Hit::Replay => self.controls.sample.clear(),
            Hit::Sample | Hit::Move => {}
        }
        if matches!(
            hit,
            Hit::SetStyle(_)
                | Hit::Tune(..)
                | Hit::SetWidth(_)
                | Hit::Smooth
                | Hit::Launch
                | Hit::ResetPalette
                | Hit::AutoHide
                | Hit::Edge(_)
                | Hit::Paper(_)
                | Hit::Grid
        ) {
            self.persist();
        }
        self.controls.replay();
        self.draw_dock()?;
        self.draw_panel()
    }
    fn assign(&mut self, b: Binding) -> Result<()> {
        if let Some(i) = self.controls.recording {
            let mut keys = self.settings.keys;
            keys[i] = b;
            self.change_keys(keys);
            self.draw_dock()?;
        }
        self.draw_panel()
    }
    fn key(&mut self, key: u32) -> Result<()> {
        if key == VK_ESCAPE as u32 {
            if self.controls.recording.is_some() {
                self.restore_keys();
            } else {
                self.close_panel();
            }
        } else if self.controls.recording.is_some() {
            if matches!(key,16..=18|91|92|160..=165) {
                return Ok(());
            }
            return self.assign(if key == VK_BACK as u32 {
                Binding::default()
            } else {
                Binding {
                    mods: key_mods(),
                    key,
                }
            });
        } else if key == VK_RETURN as u32 && self.controls.tab != Tab::Shortcuts {
            return self.pick(Hit::Start);
        }
        self.draw_panel()
    }
    fn hit(&self, h: HWND, p: POINT) -> Option<Hit> {
        let (win, scene) = if h == self.panel.h {
            (&self.panel, &self.page)
        } else if h == self.dock.h {
            (&self.dock, &self.tools)
        } else {
            return None;
        };
        let (dx, dy) = if h == self.dock.h { self.shift } else { (0, 0) };
        scene.at(
            ((p.x - win.x) as f32 / win.scale) as i32 - dx,
            ((p.y - win.y) as f32 / win.scale) as i32 - dy,
        )
    }
    fn preview_ink(&mut self) -> Result<()> {
        if self.ink.erasing() {
            self.canvas.render(self.mode, &self.ink, &self.settings)
        } else {
            self.canvas.preview(&self.ink)
        }
    }
    fn mouse(&mut self, m: &MSG) -> Result<()> {
        let h = m.hwnd;
        let pos = m.pt;
        let pt = Pt(pos.x as _, pos.y as _);
        if m.message == WM_LBUTTONUP && self.moving.is_some() {
            self.finish_drag();
            return Ok(());
        }
        if h == self.canvas.window.h && self.mode != Mode::Pointer {
            let pan = unsafe { GetAsyncKeyState(VK_SPACE as i32) < 0 };
            if m.message == WM_LBUTTONDOWN && (self.ink.free || pan) {
                unsafe {
                    SetCapture(h);
                }
                self.notice = None;
                self.ink.begin_edit(pt, m.wParam & 12 != 0, pan);
                return self.update();
            }
            if self.ink.dragging() && matches!(m.message, WM_MOUSEMOVE | WM_LBUTTONUP) {
                self.ink.drag_edit(pt, m.wParam & 4 != 0);
                if m.message == WM_LBUTTONUP || m.wParam & 1 == 0 {
                    self.finish_drag();
                    return self.update();
                }
                return self.draw_ink();
            }
            let pt = self.ink.view.inverse(pt);
            match m.message {
                WM_LBUTTONDOWN => {
                    unsafe {
                        SetCapture(h);
                    }
                    if self.notice.take().is_some() {
                        self.draw_ink()?;
                    }
                    let width =
                        WIDTHS[self.settings.size] as f32 * monitor(pos).1 / self.ink.view.scale;
                    self.ink.start(
                        Mark::new(
                            self.tool,
                            self.settings.palette[self.settings.shade],
                            width,
                            pt,
                        )
                        .styled(&self.settings),
                    );
                    self.preview_ink()?;
                }
                WM_MOUSEMOVE if self.ink.active() => {
                    if m.wParam & 1 == 0 {
                        self.finish_drag();
                        self.update()?;
                    } else {
                        self.ink.drag(pt);
                        self.preview_ink()?;
                    }
                }
                WM_LBUTTONUP if self.ink.active() => {
                    self.ink.drag(pt);
                    self.finish_drag();
                    self.update()?;
                }
                WM_MOUSEWHEEL if m.wParam & 8 != 0 => {
                    return self.zoom(if (m.wParam >> 16) as i16 > 0 { 1 } else { -1 })
                }
                WM_RBUTTONUP => return self.run(Action::Pointer),
                _ => {}
            }
            return Ok(());
        }
        let target = self.hit(h, pos);
        if h == self.panel.h
            && (self.controls.sketching
                || (target == Some(Hit::Sample) && m.message == WM_LBUTTONDOWN))
        {
            if m.message == WM_LBUTTONDOWN {
                self.controls.sample.clear();
                self.controls.sketching = true;
                unsafe {
                    SetCapture(h);
                }
            }
            let [x, y, w, h] = PAD;
            let coord = Pt(
                ((pos.x - self.panel.x) as f32 / self.panel.scale - x as f32)
                    .clamp(0., w as f32 - 1.),
                ((pos.y - self.panel.y) as f32 / self.panel.scale - y as f32)
                    .clamp(0., h as f32 - 1.),
            );
            if self.controls.sample.last() != Some(&coord) {
                self.controls.sample.push(coord);
            }
            if m.message == WM_LBUTTONUP || m.message == WM_MOUSEMOVE && m.wParam & 1 == 0 {
                self.finish_drag();
            }
            self.design
                .preview(&mut self.page, &self.settings, &self.controls, 0.);
            return self.panel.present(&self.page.image);
        }
        match m.message {
            WM_MOUSEMOVE => {
                if let Some((hwnd, dx, dy)) = self.moving {
                    if m.wParam & 1 == 0 {
                        self.finish_drag();
                        return Ok(());
                    }
                    let (work, _) = monitor(pos);
                    if hwnd == self.dock.h {
                        let edge = edge::nearest(pos, bounds(pos));
                        self.side = edge;
                        edge::place(&mut self.dock, pos, edge);
                        return self.draw_dock();
                    }
                    let (win, size) = (&mut self.panel, PANEL);
                    let x = (pos.x - dx).clamp(
                        work.left,
                        (work.right - (size.0 as f32 * win.scale) as i32).max(work.left),
                    );
                    let y = (pos.y - dy).clamp(
                        work.top,
                        (work.bottom - (size.1 as f32 * win.scale) as i32).max(work.top),
                    );
                    win.position(x, y);
                    return Ok(());
                }
                let next = target.map(|hit| (h, hit));
                if self.hover != next {
                    self.hover = next;
                    unsafe {
                        let mut track = TRACKMOUSEEVENT {
                            cbSize: size_of::<TRACKMOUSEEVENT>() as _,
                            dwFlags: TME_LEAVE,
                            hwndTrack: h,
                            ..Default::default()
                        };
                        TrackMouseEvent(&mut track);
                    }
                    if h == self.dock.h {
                        self.draw_dock()?;
                    } else {
                        self.draw_panel()?;
                    }
                }
            }
            WM_LBUTTONDOWN => {
                if let Some(hit) = target {
                    if hit == Hit::Move {
                        let win = if h == self.dock.h {
                            &self.dock
                        } else {
                            &self.panel
                        };
                        self.moving = Some((h, pos.x - win.x, pos.y - win.y));
                        unsafe {
                            SetCapture(h);
                        }
                    } else {
                        self.pick(hit)?;
                    }
                }
            }
            WM_RBUTTONUP if h == self.panel.h => {
                if let Some(Hit::Chalk(i)) = target {
                    if let Some(color) = choose_color(h, self.settings.palette, i) {
                        self.settings.palette[i] = color;
                        return self.pick(Hit::Chalk(i));
                    }
                }
            }
            WM_MOUSEWHEEL if h == self.dock.h => {
                let step = if (m.wParam >> 16) as i16 > 0 {
                    1
                } else {
                    WIDTHS.len() - 1
                };
                self.settings.size = (self.settings.size + step) % WIDTHS.len();
                self.persist();
                self.draw_panel()?;
                self.draw_dock()?;
            }
            _ => {}
        }
        Ok(())
    }
    fn reopen(&mut self) -> Result<()> {
        self.open_panel(self.controls.tab)
    }
    fn dispatch(&mut self, m: &MSG) -> Result<()> {
        if let Some(writer) = &self.writer {
            if m.hwnd == writer.h {
                if m.message == WM_KEYDOWN
                    && (m.wParam == VK_ESCAPE as usize
                        || (m.wParam == VK_RETURN as usize && key_mods() & 4 == 0))
                {
                    return self.end_text(m.wParam == VK_RETURN as usize);
                }
                if m.message == WM_KEYDOWN && m.wParam == b'A' as usize && key_mods() == 2 {
                    unsafe {
                        SendMessageW(writer.h, 0x00b1, 0, -1);
                    }
                    return Ok(());
                }
                unsafe {
                    TranslateMessage(m);
                    DispatchMessageW(m);
                }
                return Ok(());
            }
            if matches!(
                m.message,
                WM_LBUTTONDOWN
                    | WM_RBUTTONUP
                    | buttons::BUTTON
                    | WM_HOTKEY
                    | REOPEN
                    | RESIZE
                    | TRAY
                    | TRAY_EVENT
                    | DISMISS
            ) {
                self.end_text(true)?;
                if m.message == WM_LBUTTONDOWN {
                    return Ok(());
                }
            }
        }
        match m.message {
            WM_HOTKEY if m.wParam == ESC as usize && self.mode != Mode::Pointer => {
                if self.ink.free || self.ink.active() {
                    self.run(Action::Pointer)?;
                } else {
                    self.run(Action::Free)?;
                }
            }
            WM_HOTKEY if m.wParam >= commands::FIRST => {
                if let Some(hit) = self.keys.get(m.wParam) {
                    self.pick(hit)?;
                }
            }
            WM_HOTKEY if (1..=SLOTS).contains(&m.wParam) && self.controls.recording.is_none() => {
                self.run(ACTIONS[(m.wParam - 1) % COUNT])?
            }
            buttons::BUTTON => {
                let b = Binding {
                    key: m.wParam as u32,
                    mods: m.lParam as u32,
                };
                if b.mouse() {
                    if self.controls.recording.is_some() {
                        self.assign(b)?;
                    } else if let Some(i) = self.settings.keys.iter().position(|k| *k == b) {
                        self.run(ACTIONS[i % COUNT])?;
                    }
                }
            }
            WM_TIMER if m.wParam == TICK => self.tick()?,
            REOPEN => self.reopen()?,
            RESIZE => {
                self.finish_drag();
                self.canvas = Canvas::new()?;
                self.panel.center(PANEL, false, cursor());
                self.reopen()?;
            }
            DISMISS if m.hwnd == self.panel.h => self.close_panel(),
            DISMISS => self.run(Action::Pointer)?,
            END_DRAG
                if unsafe { GetCapture().is_null() }
                    && (self.ink.active()
                        || self.ink.dragging()
                        || self.moving.is_some()
                        || self.controls.sketching) =>
            {
                self.finish_drag();
                self.update()?;
            }
            WM_KEYDOWN | WM_SYSKEYDOWN
                if m.hwnd == self.panel.h
                    && (m.wParam != VK_F4 as usize || self.controls.recording.is_some()) =>
            {
                if (m.lParam >> 30) & 1 == 0 {
                    self.key(m.wParam as u32)?;
                }
            }
            WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEMOVE | WM_RBUTTONUP | WM_MOUSEWHEEL => {
                self.mouse(m)?
            }
            0x02a3 if self.hover.is_some_and(|a| a.0 == m.hwnd) => {
                // WM_MOUSELEAVE
                self.hover = None;
                if m.hwnd == self.dock.h {
                    self.draw_dock()?;
                } else {
                    self.draw_panel()?;
                }
            }
            RESTORED if self.panel_open && !self.panel.minimized() => self.draw_panel()?,
            TRAY | TRAY_EVENT => match m.lParam as u32 & 0xffff {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK | NIN_SELECT | NIN_KEYSELECT => self.reopen()?,
                WM_RBUTTONUP | WM_CONTEXTMENU => match menu(self.panel.h) {
                    1 => self.reopen()?,
                    2 => self.run(Action::Free)?,
                    3 => {
                        self.mode = Mode::Pointer;
                        self.run(Action::Draw)?;
                    }
                    4 => self.run(Action::Pointer)?,
                    5 => self.run(Action::Board)?,
                    6 => self.run(Action::Clear)?,
                    7 => self.open_panel(Tab::Shortcuts)?,
                    8 => unsafe { PostQuitMessage(0) },
                    _ => {}
                },
                _ => {}
            },
            CANCEL_RECORD if m.hwnd == self.panel.h && self.controls.recording.is_some() => {
                self.restore_keys();
                self.draw_panel()?;
            }
            TASKBAR_READY => {
                tray(self.panel.h, true);
            }
            _ => unsafe {
                TranslateMessage(m);
                DispatchMessageW(m);
            },
        }
        Ok(())
    }
    fn start(&mut self) -> Result<()> {
        tray(self.panel.h, true);
        self.restore_keys();
        self.update()?;
        if self.settings.studio_on_launch
            || self.settings.welcome
            || !self.controls.notice.is_empty()
        {
            self.settings.welcome = false;
            self.open_panel(if self.controls.notice.is_empty() {
                Tab::Studio
            } else {
                Tab::Shortcuts
            })?;
        }
        self.set_timer();
        unsafe {
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                self.dispatch(&msg)?;
                self.set_timer();
            }
        }
        Ok(())
    }
}

impl Drop for App {
    fn drop(&mut self) {
        timer(self.panel.h, 0);
        self.buttons.stop();
        tray(self.panel.h, false);
        release(self.panel.h);
        self.input_mode(false);
    }
}

fn launch() -> Result<()> {
    if !initialize()? {
        return Ok(());
    }
    let mut app = App::create(Settings::load())?;
    app.start()?;
    app.settings
        .save()
        .map_err(|e| format!("Could not save preferences. {e}"))
}
fn main() {
    if let Err(e) = launch() {
        alert(&e);
    }
}
#[cfg(test)]
mod clipboard_test;
#[cfg(test)]
mod windows_test;
