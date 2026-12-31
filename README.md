> [!IMPORTANT]
> **This project has moved to [Vellayer](https://github.com/MqMrMqR/Vellayer).** Nib now lives in Vellayer as the drawing and whiteboard tool.
> [Download Vellayer for Windows](https://github.com/MqMrMqR/Vellayer/releases/latest) · [Read the guide](https://github.com/MqMrMqR/Vellayer#readme) · [Report an issue](https://github.com/MqMrMqR/Vellayer/issues)
>
> This repository is archived for reference. Future updates and support are available in Vellayer.

[![Nib — Draw on your screen](Preview/Nib.webp)](#see-it-in-motion)

<div align="center">

**Windows 10 & 11 · x64 · Rust · Win32**

Press **Ctrl + Button 4** to draw on your live desktop. Press it again to click through your drawing.
Press **Button 5** to select, move or resize. Paste an image with **Ctrl + V** and draw over it.

<a href="https://github.com/MqMrMqR/Nib/releases/latest/download/Nib-Setup-x64.msi"><img src="Preview/Install.svg" alt="Windows installer" height="54"></a>
&nbsp;
<a href="https://github.com/MqMrMqR/Nib/releases/latest/download/Nib-Portable-x64.zip"><img src="Preview/Portable.svg" alt="Portable ZIP" height="54"></a>

[Single EXE](https://github.com/MqMrMqR/Nib/releases/latest/download/Nib.exe) · [Release notes](https://github.com/MqMrMqR/Nib/releases/latest) · [SHA-256](https://github.com/MqMrMqR/Nib/releases/latest/download/SHA256SUMS.txt)

</div>

## See it in motion

[![Illustrated tour of drawing over a player, using the pointer with the ink visible and revealing the chalkboard](Preview/Tour.webp)](https://github.com/MqMrMqR/Nib/releases/latest/download/Nib-Tour.mp4)

[Watch the 16-second tour](https://github.com/MqMrMqR/Nib/releases/latest/download/Nib-Tour.mp4) · [Shortcuts](#shortcuts) · [Build](#build)

## Draw on your screen

1. Install Nib or run **Nib.exe** directly. If you already have an older version running, open its control center with **Ctrl + Alt + Shift + K** and choose **Quit Nib** first. Quitting discards unsaved ink.
2. Sketch in **Ink studio** to try a style. Right-click any color to replace it. Select **Draw on screen** to start.
3. Press **Ctrl + Button 4** (the Back button on your mouse) to switch between drawing and using your apps. Right-click anywhere on the canvas to use the pointer.
4. Click the **bin** to clear the screen. One **Undo** restores the drawing. Ink stays pinned to the screen if the document underneath scrolls.

![Tool shelf with pens, shapes, editable colors, width and style controls](Preview/Tools.png)

Drag the dotted grip to dock the toolbar at the nearest screen edge. Choose the pen, translucent highlighter, line, arrow, rectangle, ellipse or stroke eraser. Scroll on the shelf to cycle through six widths. The style button changes the ink for the next stroke.

## Free mode

Press **Button 5** (Forward) from the desktop, drawing mode or the chalkboard. Press it again to return to where you started. While drawing, **V**, **S** or **Esc** switches to selection. **P** or **B** returns to the pencil.

![Free mode with a selected object and a duplicate shortcut](Preview/Free.png)

- **Paste** an image or text with **Ctrl + V**. Nib switches to Free mode and selects the new object. **G** opens a file picker for PNG, JPEG, BMP and animated GIF files. **T** creates text or edits a selected text object. Enter places the text and Shift + Enter inserts a line break.
- **Select** an object or drag a box across several. Shift-click to add or remove objects. Drag to move, pull a corner to scale proportionally or drag the round handle above to rotate. Hold Shift to snap rotation to 15° steps.
- **Edit** with **Ctrl + C / X / V**, duplicate with **Ctrl + D**, or delete with **Backspace** or **Delete**. Nib copies a transparent image for other apps and keeps an editable copy in memory while the clipboard is unchanged.
- **Arrange** with **Ctrl + G** to group, **Ctrl + Shift + G** to ungroup and **Ctrl + ] / [** to move to the front or back. Arrow keys nudge by one pixel. Hold Shift for ten.
- **Navigate** with **Space + drag** and **Ctrl + plus / minus**. **Ctrl + 0** resets the view. Only the Nib canvas moves.
- **Undo** with **Ctrl + Z**. Redo with **Ctrl + Shift + Z** or **Ctrl + Y**. Each drag counts as a single edit.

Press **Ctrl + /** to open the canvas key reference. These keys are active while drawing or editing. Switching to the pointer releases them to your apps.

<details>
<summary>View canvas shortcuts</summary>

![Canvas key reference](Preview/CanvasKeys.png)

</details>

## Ink studio

Open the sliders on the shelf or press **Ctrl + Alt + Shift + K**. Draw a test stroke in the preview, then try the eight styles on your own handwriting. Change smoothing, opacity, timing and drip speed. Turn off **Open studio on launch** to start in the tray. Use **–** to minimize to the taskbar, or **×** to hide in the tray. A single click on the tray icon restores the control center. Right-click for commands and Quit.

![Ink studio with the liquid brush and its live preview](Preview/Studio.png)

![Animated comparison of all eight ink styles](Preview/Effects.webp)

| Ink | Behavior |
| --- | --- |
| Solid | Stays in place until erased. |
| Fade | Holds briefly and fades away after the selected lifetime. |
| Liquid | Forms rivulets and hanging beads. Larger droplets break free and fall. Try a slower or faster flow. |
| Neon | Adds a bright core and a soft glow. |
| Prism | Spans the stroke with a spectrum of colors. |
| Chalk | Adds speckled edges and a dry, grainy texture. |
| Pulse | Disappears and reappears on a repeating cycle. |
| Laser | A luminous tip leaves a shortening tail that fades out. |

The timing control ranges from **1 to 30 seconds**. It sets the lifetime for Fade and Laser and the cycle length for Pulse. Every stroke remembers its own settings. Expired ink stays gone when you undo another edit.

## Shortcuts

Each global action has two independent slots. Choose a slot, hold any modifiers and press a key or mouse button. **Backspace** clears it and **Esc** cancels. You can keep both a keyboard and a mouse binding for the same action.

![Primary and alternate shortcuts including Ctrl + Button 4](Preview/Shortcuts.png)

**Button 3** is middle, **Button 4** is Back and **Button 5** is Forward. Nib uses **Ctrl + Button 4** and **Button 5** by default. Clear the alternate Free mode slot to give Forward back to your browser. If your mouse software remaps its buttons, bind the actual input it sends.

For the default keyboard shortcuts, hold **Ctrl + Alt + Shift** and press one letter.

| Key | Action |
| :--: | --- |
| **D** | Toggle drawing |
| **G** | Toggle Free mode |
| **P** | Return to the pointer |
| **B** | Add or remove the chalkboard behind your ink |
| **C** | Clear all ink |
| **Z** / **Y** | Undo / redo |
| **V** | Hide or reveal all ink in pointer mode |
| **T** | Hide or show the tool shelf |
| **K** | Open the control center |
| **I** | Cycle through ink styles |
| **N** | Next color |
| **W** | Next stroke width |

For global bindings, letters and top-row numbers require Ctrl or Alt. You can assign a function key such as **F8** on its own. F12 is reserved. Duplicate or unavailable bindings leave the previous shortcuts in place.

## Auto Hide and chalkboard

<p align="center">
  <a href="Preview/AutoHide.png"><img width="48%" src="Preview/AutoHide.png" alt="Edge selection and independent timing controls"></a>
  <a href="Preview/Board.png"><img width="48%" src="Preview/Board.png" alt="Four chalkboard backgrounds and a dot grid toggle"></a>
</p>

**Toolbar → Auto Hide** lets you bring back the shelf from any screen edge or just one you choose. Move to the edge of the display and pause briefly. Set the reveal and hide delays separately. The toolbar slides in and out only while drawing or editing. It sits horizontally at the top or bottom and vertically at the sides, with tool names facing into the display. The pointer and control center always hide it.

[Top edge](Preview/Top.png) · [Left edge](Preview/Left.png) · [Right edge](Preview/Right.png)

**Chalkboard** gives you Evergreen, Midnight, Graphite and Ivory backgrounds with an optional dot grid. The board and desktop share the same drawing. Right-click to return to the pointer.

## What stays local

Ink and up to 128 undo steps stay in memory until you quit. Both packages share preferences in `%LOCALAPPDATA%\Nib\settings.json`. Nib has no account, analytics, screen capture or network service.

Mouse shortcuts use a Windows mouse hook while assigned or being recorded. Only middle and side button combinations are matched. Nib does not log input. The per-user installer and portable executable are unsigned.

The board covers the virtual desktop, including additional displays. Keys outside the canvas shortcuts can still reach the foreground app. Exclusive fullscreen and protected Windows surfaces may cover overlays. Use windowed or borderless mode when presenting.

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
| [editor.rs](src/editor.rs) | Selection, transforms, grouping and layers |
| [commands.rs](src/commands.rs) | Canvas shortcuts and mode switching |
| [media.rs](src/media.rs) | Windows clipboard, image files, GIFs and text entry |
| [dock.rs](src/dock.rs) | Horizontal and vertical drawing and selection controls |
| [native.rs](src/native.rs) | Win32 layered windows, DPI, tray menu and global hotkeys |
| [effects.rs](src/effects.rs) | Animated ink, glow, gradients and liquid motion |
| [buttons.rs](src/buttons.rs) | Side and middle mouse shortcuts |
| [edge.rs](src/edge.rs) | Toolbar placement and timing |
| [panel.rs](src/panel.rs) | Rust-rendered control center and live preview |
| [main.rs](src/main.rs) | Desktop modes, input and rendering |
| [Windows workflow](.github/workflows/windows.yml) | Formatting, lint, tests and packaging |

The cover and the alpine scene are original AI-generated illustrations. The [tour renderer](scripts/tour.rs) uses Nib’s ink engine and toolbar on an illustrated player. The app uses the local Windows fonts.
