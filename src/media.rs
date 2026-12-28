use crate::{ink::*, native::*, ui::Design};
use arboard::{Clipboard, ImageData};
use image::{AnimationDecoder, ImageDecoder};
use std::{
    fs::File,
    io::BufReader,
    path::Path,
    ptr::{null, null_mut},
};
use tiny_skia::{IntSize, Pixmap};
use windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber;

pub fn sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}
pub fn put(pic: Pixmap) -> Option<u32> {
    let bytes = pic
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect::<Vec<_>>();
    let mut clipboard = Clipboard::new().ok()?;
    clipboard
        .set_image(ImageData {
            width: pic.width() as _,
            height: pic.height() as _,
            bytes: bytes.into(),
        })
        .ok()?;
    drop(clipboard);
    Some(sequence())
}
fn bitmap(w: u32, h: u32, mut bytes: Vec<u8>) -> Option<Pixmap> {
    if w as u64 * h as u64 > 32_000_000 {
        return None;
    }
    for p in bytes.as_chunks_mut::<4>().0 {
        for i in 0..3 {
            p[i] = ((p[i] as u16 * p[3] as u16 + 127) / 255) as u8;
        }
    }
    Pixmap::from_vec(bytes, IntSize::from_wh(w, h)?)
}
pub fn read(design: &Design, color: u32) -> Option<Media> {
    let mut clipboard = Clipboard::new().ok()?;
    if let Ok(img) = clipboard.get_image() {
        return bitmap(img.width as _, img.height as _, img.bytes.into_owned()).map(Media::still);
    }
    if let Ok(files) = clipboard.get().file_list() {
        if let Some(file) = files.first() {
            return decode(file);
        }
    }
    design.lettering(&clipboard.get_text().ok()?, color)
}

fn decode(file: &Path) -> Option<Media> {
    let f = File::open(file).ok()?;
    if f.metadata().ok()?.len() > 64 * 1024 * 1024 {
        return None;
    }
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(160 * 1024 * 1024);
    limits.max_image_width = Some(10000);
    limits.max_image_height = Some(10000);
    let mut reader = image::ImageReader::new(BufReader::new(f))
        .with_guessed_format()
        .ok()?;
    reader.limits(limits.clone());
    if reader.format() != Some(image::ImageFormat::Gif) {
        let rgba = reader.decode().ok()?.into_rgba8();
        return bitmap(rgba.width(), rgba.height(), rgba.into_raw()).map(Media::still);
    }
    let mut decoder = image::codecs::gif::GifDecoder::new(reader.into_inner()).ok()?;
    decoder.set_limits(limits).ok()?;
    let mut frames = vec![];
    let mut clock = 0.;
    let mut bytes = 0;
    for frame in decoder.into_frames() {
        let frame = frame.ok()?;
        let (n, d) = frame.delay().numer_denom_ms();
        clock += (n as f32 / d as f32 / 1000.).max(0.02);
        let buf = frame.into_buffer();
        bytes += buf.len();
        if bytes > 128 * 1024 * 1024 || frames.len() >= 600 {
            return None;
        }
        frames.push((clock, bitmap(buf.width(), buf.height(), buf.into_raw())?));
    }
    (!frames.is_empty()).then_some(Media { frames, text: None })
}
pub fn choose(owner: HWND) -> Option<Option<Media>> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    unsafe {
        let mut name = [0u16; 32768];
        let filter: Vec<u16> = "Images and GIFs\0*.png;*.jpg;*.jpeg;*.bmp;*.gif\0\0"
            .encode_utf16()
            .collect();
        let mut dlg = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as _,
            hwndOwner: owner,
            lpstrFile: name.as_mut_ptr(),
            nMaxFile: name.len() as _,
            lpstrFilter: filter.as_ptr(),
            lpstrTitle: w!("Insert an image or GIF"),
            Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER,
            ..Default::default()
        };
        if GetOpenFileNameW(&mut dlg) == 0 {
            return None;
        }
        let filename = String::from_utf16_lossy(&name[..name.iter().position(|&n| n == 0)?]);
        Some(decode(Path::new(&filename)))
    }
}
pub struct Writer {
    pub h: HWND,
    pub at: Pt,
    pub replace: bool,
}
impl Writer {
    pub fn new(at: Pt, selected: Option<&str>) -> Option<Self> {
        let content: Vec<u16> = selected.unwrap_or("").encode_utf16().chain([0]).collect();
        let screen = monitor(POINT {
            x: at.0 as _,
            y: at.1 as _,
        })
        .0;
        unsafe {
            let h = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_CLIENTEDGE,
                w!("EDIT"),
                content.as_ptr(),
                WS_POPUP
                    | WS_VISIBLE
                    | WS_VSCROLL
                    | (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32,
                (at.0 as i32 - 180).clamp(screen.left, (screen.right - 360).max(screen.left)),
                (at.1 as i32 - 50).clamp(screen.top, (screen.bottom - 100).max(screen.top)),
                360,
                100,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            if h.is_null() {
                return None;
            }
            SendMessageW(h, WM_SETFONT, GetStockObject(DEFAULT_GUI_FONT) as _, 1);
            SendMessageW(h, 0x00c5, 4096, 0); // EM_SETLIMITTEXT
            SendMessageW(h, 0x00b1, 0, -1); // EM_SETSEL
            SetForegroundWindow(h);
            SetFocus(h);
            Some(Self {
                h,
                at,
                replace: selected.is_some(),
            })
        }
    }
    pub fn value(&self) -> String {
        let mut buffer = [0u16; 4097];
        let count = unsafe { GetWindowTextW(self.h, buffer.as_mut_ptr(), buffer.len() as _) };
        String::from_utf16_lossy(&buffer[..count as usize])
    }
}
impl Drop for Writer {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.h);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn animated_gif_retains_frame_delays() {
        use image::{codecs::gif::GifEncoder, Delay, Frame, Rgba, RgbaImage};
        let file = std::env::temp_dir().join(format!("nib-frames-{}.gif", std::process::id()));
        {
            let mut encoder = GifEncoder::new(File::create_new(&file).unwrap());
            for color in [[250, 0, 0, 255], [0, 240, 0, 255]] {
                let img = RgbaImage::from_pixel(3, 4, Rgba(color));
                encoder
                    .encode_frame(Frame::from_parts(
                        img,
                        0,
                        0,
                        Delay::from_numer_denom_ms(100, 1),
                    ))
                    .unwrap();
            }
        }
        let gif = decode(&file).unwrap();
        std::fs::remove_file(file).unwrap();
        assert_eq!(gif.frames.len(), 2);
        assert_eq!(gif.frames[0].0, 0.1);
        assert_eq!(gif.frames[1].0, 0.2);
    }
    #[test]
    fn image_channels_and_alpha() {
        let pic = bitmap(1, 1, vec![230, 100, 20, 128]).unwrap();
        assert_eq!(pic.data(), &[115, 50, 10, 128]);
        assert!(bitmap(50000, 50000, vec![]).is_none());
        assert!(decode(Path::new("assets/Chalk.png")).is_some());
    }
}
