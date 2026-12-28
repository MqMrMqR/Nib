//! Only middle and side button messages reach the shortcut matcher.
//! The hook thread never paints, reads files or blocks on the main window.
use crate::{native::*, settings::*};
use std::{
    ptr::{null, null_mut},
    sync::{mpsc, Mutex},
    thread::{self, JoinHandle},
};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;

pub const BUTTON: u32 = WM_APP + 9;
#[derive(Default)]
struct Router {
    owner: usize,
    keys: [Binding; SLOTS],
    recording: bool,
    held: u8,
}

impl Router {
    fn route(
        &mut self,
        button: u32,
        mods: u32,
        down: bool,
        focused: bool,
    ) -> (bool, Option<Binding>) {
        let mask = 1u8 << button;
        let held = self.held & mask != 0;
        if !down {
            self.held &= !mask;
            return (held, None);
        }
        if held {
            return (true, None);
        }
        let key = Binding { key: button, mods };
        if (self.recording && focused) || (!self.recording && self.keys.contains(&key)) {
            self.held |= mask;
            (true, Some(key))
        } else {
            (false, None)
        }
    }
}
static ROUTER: Mutex<Router> = Mutex::new(Router {
    owner: 0,
    keys: [Binding { key: 0, mods: 0 }; SLOTS],
    recording: false,
    held: 0,
});

fn button(msg: u32, data: u32) -> Option<(u32, bool)> {
    match msg {
        WM_MBUTTONDOWN | WM_MBUTTONUP => Some((4, msg == WM_MBUTTONDOWN)),
        WM_XBUTTONDOWN | WM_XBUTTONUP => match (data >> 16) as u16 {
            XBUTTON1 => Some((5, msg == WM_XBUTTONDOWN)),
            XBUTTON2 => Some((6, msg == WM_XBUTTONDOWN)),
            _ => None,
        },
        _ => None,
    }
}

unsafe extern "system" fn hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == 0
        && matches!(
            w as u32,
            WM_MBUTTONDOWN | WM_MBUTTONUP | WM_XBUTTONDOWN | WM_XBUTTONUP
        )
    {
        let data = (*(l as *const MSLLHOOKSTRUCT)).mouseData;
        if let Some((key, pressed)) = button(w as u32, data) {
            let down = |vk: u16| GetAsyncKeyState(vk as i32) < 0;
            let mods = (down(VK_MENU) as u32)
                | ((down(VK_CONTROL) as u32) << 1)
                | ((down(VK_SHIFT) as u32) << 2)
                | (((down(VK_LWIN) || down(VK_RWIN)) as u32) << 3);
            let foreground = GetForegroundWindow() as usize;
            let (owner, swallow, event) = {
                let Ok(mut r) = ROUTER.lock() else {
                    return CallNextHookEx(null_mut(), code, w, l);
                };
                let owner = r.owner;
                let (swallow, event) = r.route(key, mods, pressed, foreground == owner);
                (owner, swallow, event)
            };
            if let Some(b) = event {
                PostMessageW(owner as HWND, BUTTON, b.key as usize, b.mods as isize);
            }
            if swallow {
                return 1;
            }
        }
    }
    CallNextHookEx(null_mut(), code, w, l)
}

#[derive(Default)]
pub struct MouseKeys(Option<(u32, JoinHandle<()>)>);
impl MouseKeys {
    pub fn configure(&mut self, owner: HWND, keys: [Binding; SLOTS], recording: bool) -> bool {
        {
            let mut r = ROUTER.lock().unwrap();
            r.owner = owner as usize;
            r.keys = keys;
            r.recording = recording;
        }
        if !recording && !keys.iter().any(|k| k.mouse()) {
            self.stop();
            return true;
        }
        if self.0.is_some() {
            return true;
        }
        let (send, recv) = mpsc::sync_channel(1);
        let worker = thread::spawn(move || unsafe {
            let mut msg = MSG::default();
            PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);
            let handle = SetWindowsHookExW(WH_MOUSE_LL, Some(hook), GetModuleHandleW(null()), 0);
            if handle.is_null() {
                return;
            }
            if send.send(GetCurrentThreadId()).is_ok() {
                while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                    DispatchMessageW(&msg);
                }
            }
            UnhookWindowsHookEx(handle);
        });
        if let Ok(id) = recv.recv() {
            self.0 = Some((id, worker));
            true
        } else {
            let _ = worker.join();
            false
        }
    }
    pub fn stop(&mut self) {
        if let Some((id, worker)) = self.0.take() {
            unsafe {
                PostThreadMessageW(id, WM_QUIT, 0, 0);
            }
            let _ = worker.join();
            *ROUTER.lock().unwrap() = Router::default();
        }
    }
}
impl Drop for MouseKeys {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn side_buttons_suppress_only_matching_pairs() {
        let mut r = Router {
            keys: Settings::default().keys,
            ..Default::default()
        };
        assert_eq!(button(WM_XBUTTONDOWN, 1 << 16), Some((5, true)));
        assert_eq!(button(WM_XBUTTONDOWN, 2 << 16), Some((6, true)));
        assert_eq!(button(WM_MBUTTONDOWN, 0), Some((4, true)));
        assert_eq!(button(WM_MOUSEMOVE, 0), None);
        assert_eq!(r.route(5, 0, true, false), (false, None));
        assert_eq!(r.route(5, 2, false, false), (false, None));
        assert_eq!(r.route(5, 2, true, false), (true, Some(r.keys[COUNT])));
        assert_eq!(r.route(5, 2, true, false), (true, None));
        assert_eq!(r.route(5, 0, false, false), (true, None));
        assert_eq!(r.route(5, 2, true, false), (true, Some(r.keys[COUNT])));
        assert_eq!(r.route(6, 2, true, false), (false, None));
        r.recording = true;
        assert_eq!(r.route(4, 4, true, false), (false, None));
        assert_eq!(
            r.route(4, 4, true, true),
            (true, Some(Binding { mods: 4, key: 4 }))
        );
    }
}
