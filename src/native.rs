//! Win32 surfaces are owned by the GUI thread. No callback accesses application state.
use crate::settings::{Binding, SLOTS};
use std::ptr::{null, null_mut};
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};
pub use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::*,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
};

pub const NIN_KEYSELECT: u32 = NIN_SELECT | 1;
pub const TRAY: u32 = WM_APP + 1;
pub const REOPEN: u32 = WM_APP + 2;
pub const RESIZE: u32 = WM_APP + 3;
pub const DISMISS: u32 = WM_APP + 4;
pub const END_DRAG: u32 = WM_APP + 5;
pub const CANCEL_RECORD: u32 = WM_APP + 6;
pub const TASKBAR_READY: u32 = WM_APP + 7;
pub const TRAY_EVENT: u32 = WM_APP + 8;
pub const RESTORED: u32 = WM_APP + 10;
pub const ESC: i32 = 90;
pub const TICK: usize = 77;
pub fn timer(h: HWND, ms: u32) {
    unsafe {
        if ms == 0 {
            KillTimer(h, TICK);
        } else {
            SetTimer(h, TICK, ms, None);
        }
    }
}
pub fn bounds(pt: POINT) -> RECT {
    unsafe {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut info);
        info.rcMonitor
    }
}
pub const CLASS: *const u16 = w!("MqMrMqR.Nib.1");

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

unsafe extern "system" fn procedure(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let style = GetWindowLongW(h, GWL_EXSTYLE) as u32;
    match msg {
        WM_MOUSEACTIVATE if style & WS_EX_NOACTIVATE != 0 => return MA_NOACTIVATE as _,
        WM_NCHITTEST if style & WS_EX_TRANSPARENT != 0 => return HTTRANSPARENT as _,
        // Explorer can deliver this synchronously, outside GetMessageW.
        TRAY => {
            PostMessageW(h, TRAY_EVENT, w, l);
            return 0;
        }
        WM_SIZE if style & WS_EX_APPWINDOW != 0 && w == SIZE_RESTORED as usize => {
            PostMessageW(h, RESTORED, 0, 0);
        }
        WM_KILLFOCUS => {
            PostMessageW(h, CANCEL_RECORD, 0, 0);
        }
        WM_CLOSE => {
            PostMessageW(h, DISMISS, 0, 0);
            return 0;
        }
        WM_CAPTURECHANGED => {
            PostMessageW(h, END_DRAG, 0, 0);
        }
        WM_DISPLAYCHANGE if style & WS_EX_NOACTIVATE == 0 => {
            PostMessageW(h, RESIZE, 0, 0);
        }
        WM_SETCURSOR if style & WS_EX_NOACTIVATE != 0 => {
            let cursor = if GetWindowLongPtrW(h, GWLP_USERDATA) == 1 {
                IDC_CROSS
            } else {
                IDC_ARROW
            };
            SetCursor(LoadCursorW(null_mut(), cursor));
            return 1;
        }
        _ => {}
    }
    if msg >= 0xc000
        && msg == RegisterWindowMessageW(w!("TaskbarCreated"))
        && style & WS_EX_NOACTIVATE == 0
    {
        PostMessageW(h, TASKBAR_READY, 0, 0);
    }
    DefWindowProcW(h, msg, w, l)
}

pub fn initialize() -> Result<bool, String> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let other = FindWindowW(CLASS, w!("Nib"));
        if !other.is_null() {
            PostMessageW(other, REOPEN, 0, 0);
            return Ok(false);
        }
        let instance = GetModuleHandleW(null());
        let class = WNDCLASSW {
            hInstance: instance,
            lpszClassName: CLASS,
            lpfnWndProc: Some(procedure),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hIcon: LoadIconW(instance, 1 as _),
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err("Cannot register Nib window.".to_owned());
        }
        Ok(true)
    }
}

pub fn desktop() -> RECT {
    unsafe {
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        RECT {
            left: x,
            top: y,
            right: x + GetSystemMetrics(SM_CXVIRTUALSCREEN),
            bottom: y + GetSystemMetrics(SM_CYVIRTUALSCREEN),
        }
    }
}
pub fn cursor() -> POINT {
    let mut pt = POINT::default();
    unsafe {
        GetCursorPos(&mut pt);
    }
    pt
}
pub fn monitor(pt: POINT) -> (RECT, f32) {
    unsafe {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        let m = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(m, &mut info);
        let (mut x, mut y) = (96, 96);
        GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        (info.rcWork, (x as f32 / 96.).clamp(1., 4.))
    }
}

pub struct Window {
    pub h: HWND,
    pub x: i32,
    pub y: i32,
    pub scale: f32,
    buffer: Option<Buffer>,
}
impl Window {
    pub fn new(title: &str, interactive: bool, ink: bool) -> Result<Self, String> {
        unsafe {
            let mut styles = WS_EX_LAYERED | WS_EX_TOPMOST;
            if !interactive {
                styles |= WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            } else {
                styles |= WS_EX_APPWINDOW;
            }
            if ink {
                styles |= WS_EX_TRANSPARENT;
            }
            let h = CreateWindowExW(
                styles,
                CLASS,
                wide(title).as_ptr(),
                WS_POPUP
                    | if interactive {
                        WS_MINIMIZEBOX | WS_SYSMENU
                    } else {
                        0
                    },
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            if h.is_null() {
                return Err("Could not create a desktop window.".into());
            }
            if ink {
                SetWindowLongPtrW(h, GWLP_USERDATA, 1);
            }
            Ok(Self {
                h,
                x: 0,
                y: 0,
                scale: 1.,
                buffer: None,
            })
        }
    }
    pub fn pass_through(&self, on: bool) {
        unsafe {
            let flags = GetWindowLongW(self.h, GWL_EXSTYLE) as u32;
            let style = if on {
                flags | WS_EX_TRANSPARENT
            } else {
                flags & !WS_EX_TRANSPARENT
            };
            SetWindowLongW(self.h, GWL_EXSTYLE, style as i32);
            SetWindowPos(
                self.h,
                null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
            );
        }
    }
    pub fn minimized(&self) -> bool {
        unsafe { IsIconic(self.h) != 0 }
    }
    pub fn minimize(&self) {
        unsafe {
            ShowWindow(self.h, SW_MINIMIZE);
        }
    }
    pub fn restore(&self) {
        if self.minimized() {
            unsafe {
                ShowWindow(self.h, SW_RESTORE);
            }
        }
    }
    pub fn show(&self, activate: bool) {
        unsafe {
            SetWindowPos(
                self.h,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
            );
            if activate {
                SetForegroundWindow(self.h);
            }
        }
    }
    pub fn hide(&self) {
        unsafe {
            ShowWindow(self.h, SW_HIDE);
        }
    }
    pub fn position(&mut self, x: i32, y: i32) {
        self.x = x;
        self.y = y;
        unsafe {
            SetWindowPos(
                self.h,
                HWND_TOPMOST,
                x,
                y,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOSIZE,
            );
        }
    }
    pub fn center(&mut self, size: (i32, i32), bottom: bool, pt: POINT) {
        let (work, dpi) = monitor(pt);
        let (w, h) = (work.right - work.left, work.bottom - work.top);
        self.scale = dpi
            .min((w - 10) as f32 / size.0 as f32)
            .min((h - 10) as f32 / size.1 as f32)
            .max(0.1);
        let (sw, sh) = (
            (size.0 as f32 * self.scale) as i32,
            (size.1 as f32 * self.scale) as i32,
        );
        self.x = work.left + (w - sw) / 2;
        self.y = if bottom {
            work.bottom - sh - 12
        } else {
            work.top + (h - sh) / 2
        };
    }
    pub fn present(&mut self, img: &Pixmap) -> Result<(), String> {
        let (w, h) = (
            (img.width() as f32 * self.scale).round() as i32,
            (img.height() as f32 * self.scale).round() as i32,
        );
        if self.buffer.as_ref().is_none_or(|b| (b.w, b.h) != (w, h)) {
            self.buffer = Some(Buffer::new(w, h)?);
        }
        let buf = self.buffer.as_mut().unwrap();
        let mut scaled;
        let src = if self.scale != 1. {
            scaled = Pixmap::new(w as _, h as _).ok_or("Cannot scale window")?;
            let paint = PixmapPaint {
                quality: FilterQuality::Bilinear,
                ..Default::default()
            };
            scaled.draw_pixmap(
                0,
                0,
                img.as_ref(),
                &paint,
                Transform::from_scale(self.scale, self.scale),
                None,
            );
            &scaled
        } else {
            img
        };
        buf.show(self.h, self.x, self.y, src)
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.h);
        }
    }
}

// A top-down, premultiplied BGRA DIB. Restore the old selection before freeing it.
struct Buffer {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    w: i32,
    h: i32,
}
impl Buffer {
    fn new(w: i32, h: i32) -> Result<Self, String> {
        unsafe {
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as _,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..Default::default()
                },
                ..Default::default()
            };
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return Err("No graphics context".into());
            }
            let mut bits = null_mut();
            let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bmp.is_null() {
                DeleteDC(dc);
                return Err("Not enough graphics memory for Nib.".into());
            }
            let old = SelectObject(dc, bmp);
            Ok(Self {
                dc,
                bmp,
                old,
                bits: bits.cast(),
                w,
                h,
            })
        }
    }
    fn show(&mut self, hwnd: HWND, x: i32, y: i32, img: &Pixmap) -> Result<(), String> {
        unsafe {
            debug_assert_eq!((img.width(), img.height()), (self.w as u32, self.h as u32));
            let dst =
                std::slice::from_raw_parts_mut(self.bits, self.w as usize * self.h as usize * 4);
            for (out, src) in dst
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(img.data().as_chunks::<4>().0)
            {
                out.copy_from_slice(&[src[2], src[1], src[0], src[3]]);
            }
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as _,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as _,
            };
            if UpdateLayeredWindow(
                hwnd,
                null_mut(),
                &POINT { x, y },
                &SIZE {
                    cx: self.w,
                    cy: self.h,
                },
                self.dc,
                &POINT::default(),
                0,
                &blend,
                ULW_ALPHA,
            ) == 0
            {
                return Err(format!("Could not display Nib ({})", GetLastError()));
            }
            Ok(())
        }
    }
}
impl Drop for Buffer {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

pub fn tray(h: HWND, on: bool) -> bool {
    unsafe {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as _,
            hWnd: h,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: TRAY,
            hIcon: LoadIconW(GetModuleHandleW(null()), 1 as _),
            ..Default::default()
        };
        let tip = wide("Nib  ·  Draw on your screen");
        data.szTip[..tip.len()].copy_from_slice(&tip);
        Shell_NotifyIconW(if on { NIM_ADD } else { NIM_DELETE }, &data) != 0
    }
}
pub fn menu(h: HWND) -> i32 {
    unsafe {
        let m = CreatePopupMenu();
        for (i, name) in [
            "Open Nib",
            "Free mode",
            "Draw on screen",
            "Use pointer",
            "Chalkboard",
            "Clear all ink",
            "Shortcuts",
            "Quit Nib",
        ]
        .iter()
        .enumerate()
        {
            AppendMenuW(m, MF_STRING, i + 1, wide(name).as_ptr());
        }
        let p = cursor();
        SetForegroundWindow(h);
        let item = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, h, null());
        DestroyMenu(m);
        PostMessageW(h, WM_NULL, 0, 0);
        item
    }
}
pub fn release(h: HWND) {
    unsafe {
        for i in 1..=SLOTS as i32 {
            UnregisterHotKey(h, i);
        }
    }
}
pub fn bind(h: HWND, keys: &[Binding; SLOTS]) -> Option<usize> {
    release(h);
    let mut failed = None;
    for (i, b) in keys.iter().enumerate() {
        if b.key == 0 || b.mouse() {
            continue;
        }
        if unsafe { RegisterHotKey(h, (i + 1) as _, MOD_NOREPEAT | b.mods, b.key) } == 0
            && failed.is_none()
        {
            failed = Some(i);
        }
    }
    failed
}
pub fn escape(h: HWND, on: bool) {
    unsafe {
        UnregisterHotKey(h, ESC);
        if on {
            RegisterHotKey(h, ESC, MOD_NOREPEAT, VK_ESCAPE as _);
        }
    }
}
pub fn key_mods() -> u32 {
    let down = |key: u16| unsafe { GetKeyState(key as i32) < 0 };
    (down(VK_MENU) as u32) | ((down(VK_CONTROL) as u32) << 1) | ((down(VK_SHIFT) as u32) << 2)
}

pub fn alert(msg: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(msg).as_ptr(),
            w!("Nib"),
            MB_OK | MB_ICONWARNING | MB_TOPMOST,
        );
    }
}

pub fn choose_color(owner: HWND, colors: [u32; 8], index: usize) -> Option<u32> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let swap = |v: u32| v.swap_bytes() >> 8;
    let mut custom = [0xffffff; 16];
    custom[..8].copy_from_slice(&colors.map(swap));
    let mut picker = CHOOSECOLORW {
        lStructSize: size_of::<CHOOSECOLORW>() as _,
        hwndOwner: owner,
        rgbResult: swap(colors[index]),
        lpCustColors: custom.as_mut_ptr(),
        Flags: CC_FULLOPEN | CC_RGBINIT,
        ..Default::default()
    };
    (unsafe { ChooseColorW(&mut picker) } != 0).then(|| swap(picker.rgbResult))
}
