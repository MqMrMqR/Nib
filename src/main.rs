#![windows_subsystem = "windows"]
mod buttons;
mod edge;
mod ink;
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
        if ink.active() && !ink.erasing() {
            self.preview(ink)
        } else {
            self.window.present(&self.base)
        }
    }
    fn refresh(&mut self, mode: Mode, ink: &Ink, hidden: bool, s: &Settings) -> Result<()> {
        self.window.pass_through(mode == Mode::Pointer);
        if hidden {
            self.window.hide();
        } else {
            self.render(mode, ink, s)?;
            self.window.show(false);
        }
        Ok(())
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
        let tools = design.dock(&settings, Mode::Pointer, Tool::Pen, &ink, None, false);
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
            dock_open: true,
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
    fn draw_dock(&mut self) -> Result<()> {
        if self.dock_open {
            self.tools = self.design.dock(
                &self.settings,
                self.mode,
                self.tool,
                &self.ink,
                self.hover_for(self.dock.h),
                self.hidden,
            );
            self.dock.present(&self.tools.image)?;
            self.dock.show(false);
        } else {
            self.dock.hide();
        }
        Ok(())
    }
    fn draw_panel(&mut self) -> Result<()> {
        if self.panel_open {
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
    fn update(&mut self) -> Result<()> {
        self.canvas
            .refresh(self.mode, &self.ink, self.hidden, &self.settings)?;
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
        escape(self.panel.h, false);
        if !self.panel_open {
            self.panel.center(PANEL, false, cursor());
        }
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
        let preview = self.panel_open && self.controls.active(&self.settings);
        let ms = if active {
            32
        } else if preview || self.settings.auto_hide {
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
        if self.panel_open && self.controls.active(&self.settings) {
            self.design.preview(
                &mut self.page,
                &self.settings,
                &self.controls,
                self.controls.preview_start.elapsed().as_secs_f32(),
            );
            self.panel.present(&self.page.image)?;
        }
        if !self.hidden {
            let changed = self.ink.expire();
            if changed || self.ink.moving() {
                self.canvas.render(self.mode, &self.ink, &self.settings)?;
                if changed {
                    self.draw_dock()?;
                }
            }
        }
        if self.settings.auto_hide {
            self.check_edge(cursor(), Instant::now())?;
        }
        Ok(())
    }
    fn check_edge(&mut self, pt: POINT, now: Instant) -> Result<()> {
        if self.settings.auto_hide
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
            let inside = edge::over(&self.dock, pt);
            match self
                .auto
                .tick(&self.settings, now, site, inside, self.dock_open)
            {
                edge::Change::Show(side) => {
                    self.hover = None;
                    self.dock_open = true;
                    edge::place(&mut self.dock, pt, side);
                    self.draw_dock()?;
                }
                edge::Change::Hide => {
                    self.dock_open = false;
                    self.dock.hide();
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
        match a {
            Action::Draw => {
                self.mode = if self.mode == Mode::Pointer {
                    Mode::Draw
                } else {
                    Mode::Pointer
                }
            }
            Action::Pointer => self.mode = Mode::Pointer,
            Action::Board => {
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
                self.dock_open = !self.dock_open;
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
        }
        escape(self.panel.h, self.mode != Mode::Pointer);
        self.update()
    }
    fn pick(&mut self, hit: Hit) -> Result<()> {
        if self.controls.recording.is_some() && !matches!(hit, Hit::Record(_)) {
            self.restore_keys();
        }
        self.controls.notice.clear();
        match hit {
            Hit::Run(a) => return self.run(a),
            Hit::Tool(t) => {
                self.tool = t;
                if self.mode == Mode::Pointer {
                    return self.run(Action::Draw);
                }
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
                self.dock_open = true;
                self.dock.center(DOCK, true, cursor());
            }
            Hit::HideDock => self.dock_open = false,
            Hit::ShowDock => {
                self.auto.reset();
                self.dock_open = true;
                self.dock.center(DOCK, true, cursor());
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
        scene.at(
            ((p.x - win.x) as f32 / win.scale) as _,
            ((p.y - win.y) as f32 / win.scale) as _,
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
            match m.message {
                WM_LBUTTONDOWN => {
                    unsafe {
                        SetCapture(h);
                    }
                    let width = WIDTHS[self.settings.size] as f32 * monitor(pos).1;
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
                    let (win, size) = if hwnd == self.dock.h {
                        (&mut self.dock, DOCK)
                    } else {
                        (&mut self.panel, PANEL)
                    };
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
        self.dock_open = true;
        self.auto.reset();
        self.dock.center(DOCK, true, cursor());
        self.run(Action::Pointer)
    }
    fn dispatch(&mut self, m: &MSG) -> Result<()> {
        match m.message {
            WM_HOTKEY if m.wParam == ESC as usize => self.run(Action::Pointer)?,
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
                    && (self.ink.active() || self.moving.is_some() || self.controls.sketching) =>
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
            TRAY => match m.lParam as u32 {
                WM_LBUTTONUP => self.reopen()?,
                WM_RBUTTONUP => match menu(self.panel.h) {
                    1 => self.reopen()?,
                    2 => self.open_panel(Tab::Studio)?,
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
        escape(self.panel.h, false);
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
mod windows_test;
