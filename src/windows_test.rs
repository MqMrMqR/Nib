use super::*;

// Native smoke test. All interaction targets this process, no injected mouse or keyboard input.
#[test]
#[ignore = "briefly shows two test layers on an interactive Windows desktop"]
fn win32_live_overlay() {
    assert!(initialize().unwrap(), "Quit Nib before running this check.");
    let mut app = App::create(Settings::default()).unwrap();
    let mut background = Window::new("Nib test target", false, false).unwrap();
    let mut tile = Pixmap::new(180, 120).unwrap();
    tile.fill(Color::from_rgba8(45, 70, 80, 255));
    background.position(34, 44);
    background.present(&tile).unwrap();
    background.show(false);
    let point = POINT { x: 120, y: 100 };
    let foreground = unsafe { GetForegroundWindow() };
    let handle = app.canvas.window.h;
    let hit = || unsafe { WindowFromPoint(point) };
    let hotkey = |app: &mut App, a: Action| {
        app.dispatch(&MSG {
            hwnd: app.panel.h,
            message: WM_HOTKEY,
            wParam: a as usize + 1,
            ..Default::default()
        })
        .unwrap();
    };
    let mouse = |app: &mut App, msg: u32, x: i32| {
        app.dispatch(&MSG {
            hwnd: handle,
            message: msg,
            wParam: usize::from(msg != WM_LBUTTONUP),
            pt: POINT { x, y: 100 },
            ..Default::default()
        })
        .unwrap();
    };
    assert_eq!(hit(), background.h);
    if let Some(i) = bind(app.panel.h, &app.settings.keys) {
        // Other applications (including another desktop session) can own the defaults.
        // Verify the conflict and retry with explicitly distinct test bindings.
        app.restore_keys();
        assert!(app.controls.notice.contains(&app.settings.keys[i].label()));
        for (n, b) in app.settings.keys[..COUNT].iter_mut().enumerate() {
            if n == 12 {
                b.key = 71;
                b.mods = 3;
            } else {
                b.key = 124 + n as u32;
            }
        }
        assert_eq!(bind(app.panel.h, &app.settings.keys), None);
    }
    assert!(app.buttons.configure(app.panel.h, app.settings.keys, false));
    app.settings.auto_hide = true;
    app.settings.reveal = 0;
    app.settings.edge = 1;
    app.dock_open = false;
    let now = Instant::now();
    let screen = bounds(POINT { x: 0, y: 0 });
    app.check_edge(
        POINT {
            x: screen.right / 2,
            y: screen.top,
        },
        now,
    )
    .unwrap();
    assert!(!app.dock_open && unsafe { IsWindowVisible(app.dock.h) } == 0);
    hotkey(&mut app, Action::Draw);
    let now = Instant::now();
    app.check_edge(
        POINT {
            x: screen.right / 2,
            y: screen.top,
        },
        now,
    )
    .unwrap();
    app.show_frame(now + std::time::Duration::from_millis(250))
        .unwrap();
    assert!(app.dock_open && unsafe { IsWindowVisible(app.dock.h) } != 0);
    assert_eq!(app.dock.y, screen.top);
    assert_eq!(app.side, 1);
    app.check_edge(
        POINT {
            x: screen.right / 2,
            y: screen.bottom / 2,
        },
        now + std::time::Duration::from_secs(2),
    )
    .unwrap();
    assert!(!app.dock_open);
    app.settings.auto_hide = false;
    hotkey(&mut app, Action::Pointer);
    let toggle = MSG {
        hwnd: app.panel.h,
        message: buttons::BUTTON,
        wParam: 5,
        lParam: 2,
        ..Default::default()
    };
    app.dispatch(&toggle).unwrap();
    assert_eq!(app.mode, Mode::Draw);
    assert_eq!(hit(), handle);
    app.dispatch(&toggle).unwrap();
    assert_eq!(app.mode, Mode::Pointer);
    assert_eq!(hit(), background.h);
    app.dispatch(&MSG {
        hwnd: app.panel.h,
        message: buttons::BUTTON,
        wParam: 5,
        lParam: 0,
        ..Default::default()
    })
    .unwrap();
    assert_eq!(app.mode, Mode::Pointer);
    hotkey(&mut app, Action::Draw);
    assert_eq!(hit(), handle);
    assert_eq!(
        unsafe { SendMessageW(handle, WM_MOUSEACTIVATE, 0, 0) },
        MA_NOACTIVATE as isize
    );
    mouse(&mut app, WM_LBUTTONDOWN, 60);
    mouse(&mut app, WM_MOUSEMOVE, 120);
    mouse(&mut app, WM_LBUTTONUP, 180);
    assert!(app.ink.can_undo());
    let pixel = |app: &App| {
        app.canvas
            .base
            .pixel(
                (120. - app.canvas.origin.0) as _,
                (100. - app.canvas.origin.1) as _,
            )
            .unwrap()
            .alpha()
    };
    assert_eq!(pixel(&app), 255);
    let undo = MSG {
        hwnd: app.panel.h,
        message: WM_HOTKEY,
        wParam: commands::FIRST,
        ..Default::default()
    };
    assert_eq!(app.keys.get(commands::FIRST), Some(Hit::Run(Action::Undo)));
    app.dispatch(&undo).unwrap();
    assert_eq!(pixel(&app), 1);
    app.dispatch(&MSG {
        wParam: commands::FIRST + 2,
        ..undo
    })
    .unwrap();
    assert_eq!(pixel(&app), 255);
    let free = MSG {
        hwnd: app.panel.h,
        message: buttons::BUTTON,
        wParam: 6,
        ..Default::default()
    };
    app.dispatch(&free).unwrap();
    assert!(app.ink.free);
    mouse(&mut app, WM_LBUTTONDOWN, 120);
    mouse(&mut app, WM_MOUSEMOVE, 350);
    mouse(&mut app, WM_LBUTTONUP, 350);
    assert_eq!(app.ink.selection_len(), 1);
    assert_eq!(pixel(&app), 1);
    app.dispatch(&undo).unwrap();
    assert_eq!(pixel(&app), 255);
    app.dispatch(&free).unwrap();
    assert_eq!(app.mode, Mode::Draw);
    assert!(!app.ink.free);
    hotkey(&mut app, Action::Pointer);
    assert!(app.keys.get(commands::FIRST).is_none());
    assert_ne!(
        unsafe { RegisterHotKey(app.panel.h, 200, MOD_CONTROL, 90) },
        0
    );
    unsafe {
        UnregisterHotKey(app.panel.h, 200);
    }
    assert_eq!(unsafe { IsWindowVisible(app.dock.h) }, 0);
    assert_eq!(pixel(&app), 255);
    assert_eq!(
        hit(),
        background.h,
        "Ink must not consume clicks over an opaque line."
    );
    assert_eq!(unsafe { GetForegroundWindow() }, foreground);
    assert_eq!(
        unsafe { SendMessageW(handle, WM_NCHITTEST, 0, 0) },
        HTTRANSPARENT as isize
    );
    hotkey(&mut app, Action::Clear);
    assert_eq!(pixel(&app), 0);
    hotkey(&mut app, Action::Undo);
    assert_eq!(pixel(&app), 255);
    hotkey(&mut app, Action::Board);
    assert_eq!(app.mode, Mode::Board);
    mouse(&mut app, WM_RBUTTONUP, 120);
    assert_eq!(app.mode, Mode::Pointer);
    assert_eq!(hit(), background.h);
    hotkey(&mut app, Action::Ink);
    assert_eq!(unsafe { IsWindowVisible(handle) }, 0);
    hotkey(&mut app, Action::Ink);
    assert_eq!(pixel(&app), 255);
    app.settings.style = Style::Fade;
    app.settings.lifetime = 0;
    hotkey(&mut app, Action::Clear);
    hotkey(&mut app, Action::Draw);
    mouse(&mut app, WM_LBUTTONDOWN, 60);
    mouse(&mut app, WM_LBUTTONUP, 180);
    hotkey(&mut app, Action::Pointer);
    app.set_timer();
    assert_eq!(app.timer_ms, 32);
    assert_eq!(pixel(&app), 255);
    std::thread::sleep(std::time::Duration::from_millis(1040));
    app.tick().unwrap();
    app.set_timer();
    assert_eq!(pixel(&app), 0);
    assert_eq!(app.timer_ms, 0);
    hotkey(&mut app, Action::Dock);
    assert_eq!(unsafe { IsWindowVisible(app.dock.h) }, 0);
    app.reopen().unwrap();
    assert_eq!(unsafe { IsWindowVisible(app.dock.h) }, 0);
    assert!(app.panel_open);
    app.pick(Hit::Minimize).unwrap();
    assert!(app.panel.minimized());
    app.reopen().unwrap();
    assert!(!app.panel.minimized());
    hotkey(&mut app, Action::Draw);
    app.dispatch(&MSG {
        hwnd: app.panel.h,
        message: WM_HOTKEY,
        wParam: ESC as usize,
        ..Default::default()
    })
    .unwrap();
    assert!(app.ink.free);
    hotkey(&mut app, Action::Pointer);
    assert_eq!(app.mode, Mode::Pointer);
    app.dispatch(&free).unwrap();
    assert!(app.ink.free);
    app.pick(Hit::Text).unwrap();
    let writer = app.writer.as_ref().unwrap().h;
    unsafe {
        SetWindowTextW(writer, w!("Hello Nib"));
    }
    app.dispatch(&MSG {
        hwnd: writer,
        message: WM_KEYDOWN,
        wParam: VK_RETURN as _,
        ..Default::default()
    })
    .unwrap();
    assert_eq!(app.ink.selected_text(), Some("Hello Nib"));
    app.dispatch(&free).unwrap();
    assert_eq!(app.mode, Mode::Pointer);
}

#[test]
#[ignore = "launches a freshly packaged Nib.exe on an interactive desktop"]
fn packaged_app_message_loop() {
    use std::{process::Command, thread::sleep, time::Duration};
    let find = |name: *const u16| unsafe { FindWindowW(CLASS, name) };
    assert!(find(w!("Nib")).is_null(), "Quit Nib before this check");
    let profile = std::env::current_dir()
        .unwrap()
        .join(format!("target/smoke-{}", std::process::id()));
    let mut child =
        Command::new(std::env::var_os("NIB_PACKAGED_EXE").unwrap_or_else(|| "dist/Nib.exe".into()))
            .env("LOCALAPPDATA", &profile)
            .spawn()
            .unwrap();
    let wait_for = |test: &dyn Fn() -> bool| {
        for _ in 0..125 {
            if test() {
                return true;
            }
            sleep(Duration::from_millis(16));
        }
        false
    };
    let result = std::panic::catch_unwind(|| unsafe {
        assert!(
            wait_for(&|| IsWindowVisible(find(w!("Nib"))) != 0),
            "Guide should open"
        );
        let panel = find(w!("Nib"));
        let tools = find(w!("Nib · Tools"));
        let canvas = find(w!("Nib · Ink"));
        assert!(IsWindowVisible(tools) == 0 && IsWindowVisible(canvas) != 0);
        let mut pid = 0;
        GetWindowThreadProcessId(panel, &mut pid);
        assert_eq!(pid, child.id());
        let through = || GetWindowLongW(canvas, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT != 0;
        assert!(through());
        for expected in [false, true] {
            PostMessageW(panel, buttons::BUTTON, 5, 2);
            assert!(wait_for(&|| through() == expected));
        }
        PostMessageW(panel, WM_HOTKEY, 1, 0);
        assert!(wait_for(&|| !through() && IsWindowVisible(panel) == 0));
        assert!(wait_for(&|| IsWindowVisible(tools) != 0));
        PostMessageW(panel, WM_HOTKEY, Action::Pointer as usize + 1, 0);
        assert!(wait_for(&through));
        PostMessageW(panel, WM_HOTKEY, 8, 0);
        assert!(wait_for(&|| IsWindowVisible(tools) == 0));
        SendMessageW(panel, TRAY, 1, WM_LBUTTONUP as _);
        assert!(wait_for(&|| IsWindowVisible(panel) != 0));
        assert_eq!(IsWindowVisible(tools), 0);
        ShowWindowAsync(panel, SW_MINIMIZE);
        assert!(wait_for(&|| IsIconic(panel) != 0));
        SendMessageW(panel, TRAY, 1, WM_LBUTTONUP as _);
        assert!(wait_for(
            &|| IsIconic(panel) == 0 && IsWindowVisible(panel) != 0
        ));
        SendMessageW(panel, WM_CLOSE, 0, 0);
        assert!(wait_for(&|| IsWindowVisible(panel) == 0));
        PostMessageW(panel, REOPEN, 0, 0);
        assert!(wait_for(&|| IsWindowVisible(panel) != 0));
        assert_eq!(IsWindowVisible(tools), 0);
        PostMessageW(panel, WM_QUIT, 0, 0);
    });
    if !wait_for(&|| find(w!("Nib")).is_null()) {
        let _ = child.kill();
    }
    let status = child.wait().unwrap();
    result.unwrap();
    assert!(status.success());
    let prefs = std::fs::read(profile.join("Nib/settings.json")).unwrap();
    let s: Settings = serde_json::from_slice(&prefs).unwrap();
    assert!(!s.welcome && s.valid());
}
