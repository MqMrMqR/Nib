use crate::ink::{PALETTE, WIDTHS};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[repr(usize)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Draw,
    Pointer,
    Board,
    Undo,
    Redo,
    Clear,
    Ink,
    Dock,
}
pub const ACTIONS: [Action; 8] = [
    Action::Draw,
    Action::Pointer,
    Action::Board,
    Action::Undo,
    Action::Redo,
    Action::Clear,
    Action::Ink,
    Action::Dock,
];
pub const LABELS: [&str; 8] = [
    "Toggle drawing",
    "Use pointer",
    "Toggle chalkboard",
    "Undo",
    "Redo",
    "Clear all ink",
    "Hide or show ink",
    "Hide or show toolbar",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binding {
    pub mods: u32,
    pub key: u32,
}
impl Binding {
    pub fn valid(self) -> bool {
        self.mods <= 7
            && (matches!(self.key,112..=122|124..=135)
                || (self.mods & 3 != 0 && matches!(self.key,48..=57|65..=90)))
    }
    pub fn label(self) -> String {
        let mut parts = vec![];
        if self.mods & 2 != 0 {
            parts.push("Ctrl");
        }
        if self.mods & 1 != 0 {
            parts.push("Alt");
        }
        if self.mods & 4 != 0 {
            parts.push("Shift");
        }
        let key = if self.key >= 112 {
            format!("F{}", self.key - 111)
        } else {
            (self.key as u8 as char).to_string()
        };
        parts.push(&key);
        parts.join(" + ")
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub keys: [Binding; 8],
    pub shade: usize,
    pub size: usize,
    pub welcome: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            keys: (*b"DPBZYCVT").map(|key| Binding {
                mods: 7,
                key: key as u32,
            }),
            shade: 0,
            size: 1,
            welcome: true,
        }
    }
}
impl Settings {
    pub fn valid(&self) -> bool {
        self.shade < PALETTE.len()
            && self.size < WIDTHS.len()
            && self
                .keys
                .iter()
                .enumerate()
                .all(|(i, k)| k.valid() && !self.keys[..i].contains(k))
    }
    fn location() -> Option<PathBuf> {
        Some(
            PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
                .join("Nib")
                .join("settings.json"),
        )
    }
    pub fn load() -> Self {
        Self::location()
            .and_then(|p| fs::read(p).ok())
            .and_then(|v| serde_json::from_slice::<Self>(&v).ok())
            .filter(Self::valid)
            .unwrap_or_default()
    }
    pub fn save(&self) -> std::io::Result<()> {
        let path =
            Self::location().ok_or_else(|| std::io::Error::other("LOCALAPPDATA is missing"))?;
        fs::create_dir_all(path.parent().unwrap())?;
        let temp = path.with_extension("tmp");
        fs::write(&temp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(temp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn avoid_typing_conflicts_and_duplicate_keys() {
        let mut s = Settings::default();
        assert!(s.valid());
        assert_eq!(s.keys[0].label(), "Ctrl + Alt + Shift + D");
        s.keys[0] = s.keys[1];
        assert!(!s.valid());
        s.keys[0] = Binding { key: 65, mods: 4 };
        assert!(!s.valid());
        s.keys[0] = Binding { key: 119, mods: 0 };
        assert!(s.valid());
        s.keys[0].key = 123;
        assert!(!s.valid());
    }
}
