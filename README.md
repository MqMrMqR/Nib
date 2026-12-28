[![Nib — Draw on your screen](Preview/Nib.webp)](#see-it-in-motion)

<div align="center">

**Windows 10 & 11 · x64 · Rust · Win32**

Circle a detail on a playing video. Right-click, press play or switch tabs, and keep the circle in place.
Nib draws on a transparent layer over your live desktop. It never takes a screenshot.

<a href="https://github.com/MqMrMqR/Nib/releases/latest/download/Nib-Setup-x64.msi"><img src="Preview/Install.svg" alt="Windows installer" height="54"></a>
&nbsp;
<a href="https://github.com/MqMrMqR/Nib/releases/latest/download/Nib-Portable-x64.zip"><img src="Preview/Portable.svg" alt="Portable ZIP" height="54"></a>

[Single EXE](https://github.com/MqMrMqR/Nib/releases/latest/download/Nib.exe) · [Release notes](https://github.com/MqMrMqR/Nib/releases/latest) · [SHA-256](https://github.com/MqMrMqR/Nib/releases/latest/download/SHA256SUMS.txt)

</div>

## See it in motion

[![Illustrated tour of drawing over a player, using the pointer with the ink visible and revealing the chalkboard](Preview/Tour.webp)](https://github.com/MqMrMqR/Nib/releases/latest/download/Nib-Tour.mp4)

[Watch the 12-second tour](https://github.com/MqMrMqR/Nib/releases/latest/download/Nib-Tour.mp4) · [Shortcuts](#shortcuts) · [Build](#build)

## Try it in a minute

1. Install Nib or run **Nib.exe** directly. The first launch opens a quick guide. Later launches start in **Pointer** mode.
2. Choose **Draw on screen**. Pick a chalk color and drag over any window. The keyboard stays with the app you were using.
3. **Right-click the drawing surface or press Esc**. Click, type, scroll or switch apps. The ink stays fixed at its screen coordinates as content moves underneath.
4. Choose the **board icon** to put a dotted chalkboard behind your ink. Click it again to keep drawing on the desktop. Esc returns to the pointer.
5. Click the **bin** to clear everything. One **Undo** restores it.

![Nib toolbar with chalk colors, brush width, tools and history](Preview/Tools.png)

Drag the six dots to move the shelf. Use the pen, translucent highlighter, line, arrow, rectangle, ellipse or stroke eraser. Choose one of eight chalk sticks. Click the width dot or scroll over the shelf to cycle through six sizes.

## Shortcuts

Hold **Ctrl + Alt + Shift** and press one letter. Use the sliders icon → **Shortcuts** to change any binding. For a one-key toggle, select **Toggle drawing** and press **F8**.

| Key | What happens |
| :--: | --- |
| **D** | Switch between drawing and the pointer |
| **P** | Return to the pointer from drawing or the board |
| **B** | Add or remove the chalkboard behind your ink |
| **C** | Clear all ink |
| **Z** / **Y** | Undo / redo, including clear and whole eraser drags |
| **V** | Hide or reveal all ink in pointer mode |
| **T** | Hide or show the tool shelf |

<p align="center">
  <a href="Preview/Guide.png"><img width="47%" src="Preview/Guide.png" alt="First launch and drawing controls"></a>
  &nbsp;
  <a href="Preview/Shortcuts.png"><img width="47%" src="Preview/Shortcuts.png" alt="Customizable shortcuts"></a>
</p>

- Letter and number shortcuts require Ctrl or Alt. Function keys can stand alone, except F12. Esc cancels recording. If Windows rejects a change, Nib restores the previous bindings.
- **Lost the toolbar?** Left-click the Nib tray icon or launch Nib again. The shelf returns on the display under the pointer. Right-click the tray icon → **Quit Nib** to exit.
- The installer is per-user. The portable version is a single executable. Neither version needs a separate browser runtime. This release is unsigned.

## What stays local

Ink and up to 128 undo steps stay in memory until you quit. Both packages share the color, width and key bindings in `%LOCALAPPDATA%\Nib\settings.json`. Nib has no account, analytics, screen capture or network service.

The board covers the virtual desktop, including additional displays. Your foreground app can still receive keystrokes. Exclusive fullscreen and protected Windows surfaces may cover overlays. Use windowed or borderless mode when presenting.

## Build

Use stable Rust for **x86_64-pc-windows-msvc**, Visual Studio C++ Build Tools and the Windows SDK.

```powershell
cargo run --locked --release
cargo test --locked --release
cargo clippy --locked --release --all-targets -- -D warnings
```

The executable lands in `target\release\nib.exe`. To build the ZIP, MSI and checksums, install the WiX CLI with a .NET SDK.

```powershell
dotnet tool install wix --version 4.0.6 --tool-path target/tools
./scripts/package.ps1 -Wix ./target/tools/wix.exe
```

Quit Nib before running the interactive desktop checks. They briefly show test windows and register the default shortcuts. The second check needs the packaged executable in `dist`.

```powershell
cargo test --locked --release windows_test -- --ignored --test-threads=1
```

### Project map

| File | Purpose |
| --- | --- |
| [ink.rs](src/ink.rs) | Stroke geometry, marker opacity, erasing and undo history |
| [native.rs](src/native.rs) | Win32 layered windows, DPI, tray menu and global hotkeys |
| [ui.rs](src/ui.rs) | Rust-rendered shelf, quick guide and key editor |
| [main.rs](src/main.rs) | Desktop modes, input and rendering |
| [Windows workflow](.github/workflows/windows.yml) | Formatting, lint, tests and packaging |

The cover and the alpine scene are original AI-generated illustrations. The [tour renderer](scripts/tour.rs) uses Nib’s ink engine and toolbar on an illustrated player. The app uses the local Windows fonts.
