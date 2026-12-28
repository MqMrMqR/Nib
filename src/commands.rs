use super::*;

pub const FIRST: usize = 100;
#[derive(Default)]
pub struct CanvasKeys {
    active: bool,
    actions: Vec<Option<Hit>>,
}
impl CanvasKeys {
    pub fn set(&mut self, h: HWND, on: bool) {
        if on == self.active {
            return;
        }
        self.active = on;
        if !on {
            for (i, hit) in self.actions.drain(..).enumerate() {
                if hit.is_some() {
                    unsafe {
                        UnregisterHotKey(h, (FIRST + i) as _);
                    }
                }
            }
            return;
        }
        let mut add = |mods: u32, key: u16, hit: Hit| {
            let id = FIRST + self.actions.len();
            let flag = if matches!(hit, Hit::Edit(Edit::Nudge(..)) | Hit::Zoom(_)) {
                0
            } else {
                MOD_NOREPEAT
            };
            let registered = unsafe { RegisterHotKey(h, id as _, mods | flag, key as _) != 0 };
            self.actions.push(registered.then_some(hit));
        };
        add(2, b'Z' as _, Hit::Run(Action::Undo));
        add(2, b'Y' as _, Hit::Run(Action::Redo));
        add(6, b'Z' as _, Hit::Run(Action::Redo));
        for (key, edit) in [
            (b'C', Edit::Copy),
            (b'X', Edit::Cut),
            (b'V', Edit::Paste),
            (b'A', Edit::All),
            (b'D', Edit::Duplicate),
            (b'G', Edit::Group),
        ] {
            add(2, key as _, Hit::Edit(edit));
        }
        add(6, b'G' as _, Hit::Edit(Edit::Ungroup));
        add(2, VK_OEM_4, Hit::Edit(Edit::Back));
        add(2, VK_OEM_6, Hit::Edit(Edit::Front));
        for key in [VK_DELETE, VK_BACK] {
            add(0, key, Hit::Edit(Edit::Delete));
        }
        for (k, x, y) in [
            (VK_LEFT, -1, 0),
            (VK_UP, 0, -1),
            (VK_RIGHT, 1, 0),
            (VK_DOWN, 0, 1),
        ] {
            add(0, k, Hit::Edit(Edit::Nudge(x, y)));
            add(4, k, Hit::Edit(Edit::Nudge(10 * x, 10 * y)));
        }
        for key in *b"SV" {
            add(0, key as _, Hit::Select);
        }
        for (key, tool) in [
            (b'P', Tool::Pen),
            (b'B', Tool::Pen),
            (b'E', Tool::Eraser),
            (b'H', Tool::Marker),
            (b'R', Tool::Rectangle),
            (b'O', Tool::Oval),
            (b'A', Tool::Arrow),
            (b'L', Tool::Line),
        ] {
            add(0, key as _, Hit::Tool(tool));
        }
        add(0, b'T' as _, Hit::Text);
        add(0, b'G' as _, Hit::InsertImage);
        add(0, VK_SPACE, Hit::Pan);
        add(2, VK_OEM_2, Hit::Keys);
        add(2, VK_DIVIDE, Hit::Keys);
        for k in [VK_OEM_PLUS, VK_ADD] {
            add(2, k, Hit::Zoom(1));
        }
        add(6, VK_OEM_PLUS, Hit::Zoom(1));
        for k in [VK_OEM_MINUS, VK_SUBTRACT] {
            add(2, k, Hit::Zoom(-1));
        }
        add(2, b'0' as _, Hit::Zoom(0));
    }
    pub fn get(&self, id: usize) -> Option<Hit> {
        self.actions.get(id.checked_sub(FIRST)?).copied().flatten()
    }
}
impl App {
    pub fn input_mode(&mut self, on: bool) {
        self.keys.set(self.panel.h, on);
        escape(self.panel.h, on);
    }
    pub fn free(&mut self, on: bool) {
        if on && !self.ink.free {
            self.before_free = self.mode;
            if self.mode == Mode::Pointer {
                self.mode = Mode::Draw;
            }
        }
        if !on {
            self.ink.deselect();
        }
        self.ink.free = on;
        unsafe {
            SetWindowLongPtrW(self.canvas.window.h, GWLP_USERDATA, if on { 0 } else { 1 });
        }
    }
    fn insert_point(&self) -> (Pt, Pt) {
        let pt = cursor();
        let r = monitor(pt).0;
        let w = (r.right - r.left) as f32;
        let h = (r.bottom - r.top) as f32;
        let pos = if self.hover_for(self.dock.h).is_some() {
            Pt(r.left as f32 + w / 2., r.top as f32 + h / 2.)
        } else {
            Pt(
                (pt.x as f32).clamp(r.left as f32 + w * 0.23, r.right as f32 - w * 0.23),
                (pt.y as f32).clamp(r.top as f32 + h * 0.23, r.bottom as f32 - h * 0.23),
            )
        };
        (pos, Pt(w * 0.46, h * 0.46))
    }
    fn put_media(&mut self, media: Option<Media>, pt: Pt, max: Pt, replace: bool) -> Result<()> {
        if let Some(media) = media {
            self.free(true);
            self.ink.insert(media, pt, max, replace);
        } else {
            self.hint("Use a smaller image, GIF or text selection.");
        }
        self.update()
    }
    pub fn edit(&mut self, cmd: Edit) -> Result<()> {
        self.finish_drag();
        match cmd {
            Edit::Paste => {
                let (pt, max) = self.insert_point();
                if self.ink.paste_local(media::sequence(), pt) {
                    self.free(true);
                } else {
                    let media =
                        media::read(&self.design, self.settings.palette[self.settings.shade]);
                    return self.put_media(media, pt, max, false);
                }
            }
            Edit::Copy | Edit::Cut => {
                if self.ink.selection_len() == 0 {
                    self.hint("Select an object with V first.");
                } else if !self.ink.copy_selection() {
                    self.hint("Could not copy the selection.");
                } else if cmd == Edit::Cut {
                    self.ink.edit(Edit::Delete);
                }
            }
            _ => {
                if cmd == Edit::All {
                    self.free(true);
                }
                self.ink.edit(cmd);
            }
        }
        self.update()
    }
    pub fn open_image(&mut self) -> Result<()> {
        self.finish_drag();
        let (pos, max) = self.insert_point();
        self.input_mode(false);
        self.canvas.window.hide();
        self.dock.hide();
        let chosen = media::choose(self.panel.h);
        self.input_mode(true);
        if let Some(pic) = chosen {
            self.put_media(pic, pos, max, false)
        } else {
            self.update()
        }
    }
    pub fn start_text(&mut self) -> Result<()> {
        self.finish_drag();
        let at = self.insert_point().0;
        self.input_mode(false);
        self.writer = media::Writer::new(at, self.ink.selected_text());
        if self.writer.is_none() {
            self.input_mode(true);
            self.hint("Could not open the text editor.");
        } else {
            self.hint(
                "Enter to place text    ·    Shift + Enter for a new line    ·    Esc to cancel",
            );
        }
        self.draw_ink()
    }
    pub fn end_text(&mut self, save: bool) -> Result<()> {
        let Some(editor) = self.writer.take() else {
            return Ok(());
        };
        let (at, replace, value) = (editor.at, editor.replace, editor.value());
        drop(editor);
        self.input_mode(self.mode != Mode::Pointer);
        self.notice = None;
        if save && !value.trim().is_empty() {
            let media = self
                .design
                .lettering(&value, self.settings.palette[self.settings.shade]);
            self.put_media(media, at, self.insert_point().1, replace)
        } else {
            self.update()
        }
    }
    pub fn hint(&mut self, msg: &'static str) {
        self.notice = Some((Instant::now(), msg));
    }
    pub fn zoom(&mut self, delta: i32) -> Result<()> {
        self.finish_drag();
        let p = cursor();
        self.ink.zoom(
            Pt(p.x as _, p.y as _),
            match delta {
                0 => 0.,
                1 => 1.2,
                _ => 1. / 1.2,
            },
        );
        self.hint("Zoom    ·    Ctrl + 0 resets the view");
        self.update()
    }
}
