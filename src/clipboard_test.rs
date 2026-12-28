//! Clipboard round trip for a disposable Windows CI runner only.
use super::*;
#[test]
#[ignore = "Overwrites the clipboard on an ephemeral GitHub-hosted Windows runner"]
fn hosted_windows_clipboard() {
    assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
    assert_eq!(std::env::var("NIB_RUNNER").as_deref(), Ok("github-hosted"));
    assert_eq!(std::env::var("NIB_CLIPBOARD_TEST").as_deref(), Ok("1"));
    let design = Design::load().unwrap();
    let mut pic = Pixmap::new(90, 60).unwrap();
    pic.fill(Color::from_rgba8(100, 200, 30, 255));
    media::put(pic.clone()).unwrap();
    let read = media::read(&design, 0xffffff).expect("image transfer");
    assert_eq!(read.frames[0].1.data(), pic.data());
    let mut ink = Ink::default();
    ink.insert(read, Pt(90., 80.), Pt(500., 500.), false);
    ink.start(Mark::new(Tool::Pen, 0xffffff, 5., Pt(25., 25.)));
    ink.finish();
    ink.edit(Edit::All);
    assert!(ink.copy_selection());
    assert!(ink.paste_local(media::sequence(), Pt(150., 130.)));
    assert_eq!(ink.selection_len(), 2);
    arboard::Clipboard::new()
        .unwrap()
        .set_text("Pasted from another app")
        .unwrap();
    assert!(!ink.paste_local(media::sequence(), Pt(150., 130.)));
    let paste = media::read(&design, 0x123456).unwrap();
    assert_eq!(paste.text.as_deref(), Some("Pasted from another app"));
}
