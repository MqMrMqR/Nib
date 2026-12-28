#![windows_subsystem = "windows"]
mod ink;
mod native;
mod settings;
mod ui;

use ink::*;
use native::*;
use settings::*;
use std::ptr::null_mut;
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

    fn refresh(&mut self, mode: Mode, ink: &Ink, hidden: bool) -> Result<()> {
        self.window.pass_through(mode == Mode::Pointer);
        match mode {
            Mode::Pointer => self.base.fill(Color::TRANSPARENT),
            // Empty pixels of a layered window only receive clicks if alpha is nonzero.
            Mode::Draw => self.base.fill(Color::from_rgba8(0, 0, 0, 1)),
            Mode::Board => board(&mut self.base, monitor(cursor()).1),
        }
        if !hidden {
            ink.draw(&mut self.base, self.origin);
        }
        if hidden {
            self.window.hide();
        } else {
            self.window.present(&self.base)?;
            self.window.show(false);
        }
        Ok(())
    }
    fn preview(&mut self, mode: Mode, ink: &Ink) -> Result<()> {
        if ink.erasing() {
            return self.refresh(mode, ink, false);
        }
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
    keys: bool,
    record: Option<usize>,
    notice: String,
    hover: Option<(HWND, Hit)>,
    moving: Option<(HWND, i32, i32)>,
}

impl App {
    fn create(settings: Settings) -> Result<Self> {
        let design = Design::load()?;
        let ink = Ink::default();
        let tools = design.dock(&settings, Mode::Pointer, Tool::Pen, &ink, None, false);
        let page = design.panel(&settings, false, None, None, "");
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
            keys: false,
            record: None,
            notice: String::new(),
            moving: None,
            hover: None,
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
                self.keys,
                self.record,
                self.hover_for(self.panel.h),
                &self.notice,
            );
            self.panel.present(&self.page.image)?;
            self.panel.show(false);
        }
        Ok(())
    }
    fn update(&mut self) -> Result<()> {
        self.canvas.refresh(self.mode, &self.ink, self.hidden)?;
        self.draw_dock()?;
        self.draw_panel()
    }
    fn restore_keys(&mut self) {
        self.record = None;
        self.notice = match bind(self.panel.h, &self.settings.keys) {
            Some(i) => format!(
                "{} is unavailable. Select another shortcut.",
                self.settings.keys[i].label()
            ),
            None => String::new(),
        };
    }
    fn change_keys(&mut self, keys: [Binding; 8]) {
        let mut next = self.settings.clone();
        next.keys = keys;
        self.record = None;
        let issue = if !next.valid() {
            Some("Use a unique shortcut with Ctrl or Alt, or a function key.".into())
        } else if let Some(i) = bind(self.panel.h, &keys) {
            Some(format!("Windows could not register {}.", keys[i].label()))
        } else if next.save().is_err() {
            Some("Could not save settings in LocalAppData.".to_owned())
        } else {
            None
        };
        if let Some(message) = issue {
            self.restore_keys();
            self.notice = message;
        } else {
            self.settings = next;
            self.notice.clear();
        }
    }

    fn close_panel(&mut self) {
        if self.record.is_some() {
            self.restore_keys();
        }
        self.panel_open = false;
        self.panel.hide();
    }
    fn open_panel(&mut self, keys: bool) -> Result<()> {
        if self.record.is_some() {
            self.restore_keys();
        }
        self.finish_drag();
        self.mode = Mode::Pointer;
        escape(self.panel.h, false);
        if !self.panel_open {
            self.panel.center(PANEL, false, cursor());
        }
        self.panel_open = true;
        self.keys = keys;
        self.update()?;
        self.panel.show(true);
        Ok(())
    }
    fn finish_drag(&mut self) {
        self.ink.finish();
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
            Action::Dock => self.dock_open = !self.dock_open,
        }
        if self.mode != Mode::Pointer {
            self.hidden = false;
            self.close_panel();
        }
        escape(self.panel.h, self.mode != Mode::Pointer);
        self.update()
    }
    fn pick(&mut self, hit: Hit) -> Result<()> {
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
                if self.mode == Mode::Pointer {
                    return self.run(Action::Draw);
                }
            }
            Hit::Size => self.settings.size = (self.settings.size + 1) % WIDTHS.len(),
            Hit::Guide | Hit::Keys => return self.open_panel(hit == Hit::Keys),
            Hit::Close => self.close_panel(),
            Hit::Quit => unsafe { PostQuitMessage(0) },
            Hit::Record(i) => {
                if self.record == Some(i) {
                    self.restore_keys();
                } else {
                    release(self.panel.h);
                    self.record = Some(i);
                    self.notice.clear();
                }
            }
            Hit::Reset => self.change_keys(Settings::default().keys),
            Hit::Start | Hit::Practice => {
                self.close_panel();
                self.dock_open = true;
                return self.run(if hit == Hit::Start {
                    Action::Draw
                } else {
                    Action::Board
                });
            }
            Hit::Move => {}
        }
        self.draw_dock()?;
        self.draw_panel()
    }

    fn key(&mut self, key: u32) -> Result<()> {
        if key == VK_ESCAPE as u32 {
            if self.record.is_some() {
                self.restore_keys();
            } else {
                self.close_panel();
            }
        } else if let Some(i) = self.record {
            if matches!(key,16..=18|91|92|160..=165) {
                return Ok(());
            }
            let mut keys = self.settings.keys;
            keys[i] = Binding {
                mods: key_mods(),
                key,
            };
            self.change_keys(keys);
        } else if key == VK_RETURN as u32 && !self.keys {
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
                    self.ink.start(Mark::new(
                        self.tool,
                        PALETTE[self.settings.shade],
                        width,
                        pt,
                    ));
                    self.canvas.preview(self.mode, &self.ink)?;
                }
                WM_MOUSEMOVE if self.ink.active() => {
                    if m.wParam & 1 == 0 {
                        self.finish_drag();
                        self.update()?;
                    } else {
                        self.ink.drag(pt);
                        self.canvas.preview(self.mode, &self.ink)?;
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
            WM_MOUSEWHEEL if h == self.dock.h => {
                let step = if (m.wParam >> 16) as i16 > 0 {
                    1
                } else {
                    WIDTHS.len() - 1
                };
                self.settings.size = (self.settings.size + step) % WIDTHS.len();
                self.draw_dock()?;
            }
            _ => {}
        }
        Ok(())
    }
    fn reopen(&mut self) -> Result<()> {
        self.dock_open = true;
        self.dock.center(DOCK, true, cursor());
        self.run(Action::Pointer)
    }
    fn dispatch(&mut self, m: &MSG) -> Result<()> {
        match m.message {
            WM_HOTKEY if m.wParam == ESC as usize => self.run(Action::Pointer)?,
            WM_HOTKEY if (1..=8).contains(&m.wParam) && self.record.is_none() => {
                self.run(ACTIONS[m.wParam - 1])?
            }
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
                    && (self.ink.active() || self.moving.is_some()) =>
            {
                self.finish_drag();
                self.update()?;
            }
            WM_KEYDOWN | WM_SYSKEYDOWN
                if m.hwnd == self.panel.h
                    && (m.wParam != VK_F4 as usize || self.record.is_some()) =>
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
                    2 => {
                        self.mode = Mode::Pointer;
                        self.run(Action::Draw)?;
                    }
                    3 => self.run(Action::Pointer)?,
                    4 => self.run(Action::Board)?,
                    5 => self.run(Action::Clear)?,
                    6 => self.open_panel(true)?,
                    7 => unsafe { PostQuitMessage(0) },
                    _ => {}
                },
                _ => {}
            },
            CANCEL_RECORD if m.hwnd == self.panel.h && self.record.is_some() => {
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
        if self.settings.welcome || !self.notice.is_empty() {
            self.settings.welcome = false;
            self.open_panel(!self.notice.is_empty())?;
        }
        unsafe {
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                self.dispatch(&msg)?;
            }
        }
        Ok(())
    }
}

impl Drop for App {
    fn drop(&mut self) {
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
