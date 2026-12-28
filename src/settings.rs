use crate::ink::{PALETTE, WIDTHS};
use serde::{Deserialize, Deserializer, Serialize};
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
    Panel,
    Style,
    Color,
    Width,
    Free,
}
pub const COUNT: usize = 13;
pub const SLOTS: usize = 2 * COUNT;
pub const ACTIONS: [Action; COUNT] = [
    Action::Draw,
    Action::Pointer,
    Action::Board,
    Action::Undo,
    Action::Redo,
    Action::Clear,
    Action::Ink,
    Action::Dock,
    Action::Panel,
    Action::Style,
    Action::Color,
    Action::Width,
    Action::Free,
];
pub const LABELS: [&str; COUNT] = [
    "Toggle drawing",
    "Use pointer",
    "Toggle chalkboard",
    "Undo",
    "Redo",
    "Clear all ink",
    "Show or hide ink",
    "Show or hide toolbar",
    "Control center",
    "Next ink style",
    "Next color",
    "Next width",
    "Toggle Free mode",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binding {
    pub mods: u32,
    pub key: u32,
}
impl Binding {
    pub fn mouse(self) -> bool {
        matches!(self.key, 4..=6)
    }
    pub fn valid(self) -> bool {
        self.mods <= 7
            && (self == Self::default()
                || self.mouse()
                || matches!(self.key,112..=122|124..=135|33..=36|45|46|96..=105)
                || (self.mods & 3 != 0 && matches!(self.key,48..=57|65..=90|32|37..=40)))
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
        let key = match self.key {
            0 => return "Unassigned".into(),
            4..=6 => format!("Button {}", self.key - 1),
            32 => "Space".into(),
            33 => "Page Up".into(),
            34 => "Page Down".into(),
            35 => "End".into(),
            36 => "Home".into(),
            37..=40 => ["Left", "Up", "Right", "Down"][self.key as usize - 37].into(),
            45 => "Insert".into(),
            46 => "Delete".into(),
            96..=105 => format!("Num {}", self.key - 96),
            112..=135 => format!("F{}", self.key - 111),
            _ => (self.key as u8 as char).to_string(),
        };
        parts.push(&key);
        parts.join(" + ")
    }
}
fn defaults() -> [Binding; SLOTS] {
    let mut keys = [Binding::default(); SLOTS];
    for (i, &key) in b"DPBZYCVTKINWG".iter().enumerate() {
        keys[i] = Binding {
            mods: 7,
            key: key as u32,
        };
    }
    keys[COUNT] = Binding { mods: 2, key: 5 };
    keys[COUNT + Action::Free as usize] = Binding { mods: 0, key: 6 };
    keys
}
fn load_keys<'de, D: Deserializer<'de>>(deserializer: D) -> Result<[Binding; SLOTS], D::Error> {
    let raw = Vec::<Binding>::deserialize(deserializer)?;
    if matches!(raw.len(), 8 | 24) {
        let mut keys = [Binding::default(); SLOTS];
        let count = raw.len().min(12);
        keys[..count].copy_from_slice(&raw[..count]);
        if raw.len() == 24 {
            keys[COUNT..COUNT + 12].copy_from_slice(&raw[12..]);
        }
        for (i, key) in defaults().into_iter().enumerate() {
            if (i % COUNT >= count || (raw.len() == 8 && i >= COUNT)) && !keys.contains(&key) {
                keys[i] = key;
            }
        }
        Ok(keys)
    } else {
        raw.try_into()
            .map_err(|_| serde::de::Error::custom("Invalid shortcut count"))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Style {
    #[default]
    Solid,
    Fade,
    Liquid,
    Neon,
    Prism,
    Chalk,
    Pulse,
    Laser,
}
pub const STYLES: [Style; 8] = [
    Style::Solid,
    Style::Fade,
    Style::Liquid,
    Style::Neon,
    Style::Prism,
    Style::Chalk,
    Style::Pulse,
    Style::Laser,
];
impl Style {
    pub fn name(self) -> &'static str {
        [
            "Solid", "Fade", "Liquid", "Neon", "Prism", "Chalk", "Pulse", "Laser",
        ][self as usize]
    }
    pub fn hint(self) -> &'static str {
        [
            "A crisp line that stays until you erase it.",
            "Holds briefly, then fades to transparent.",
            "Wet paint runs down and leaves trails.",
            "Bright cores with a soft colored glow.",
            "A full spectrum along each stroke.",
            "Grainy edges and scattered chalk dust.",
            "Fades out and returns on a loop.",
            "A bright tail follows the tip and vanishes.",
        ][self as usize]
    }
}
pub const TIMES: [u8; 8] = [1, 2, 3, 5, 8, 12, 20, 30];
pub const SPEEDS: [f32; 5] = [0.45, 0.7, 1., 1.5, 2.2];
pub const REVEAL: [u64; 5] = [0, 100, 200, 400, 700];
pub const HIDE: [u64; 5] = [350, 700, 1200, 2000, 3500];
pub const EDGES: [&str; 5] = ["Any edge", "Top", "Right", "Bottom", "Left"];

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    #[serde(deserialize_with = "load_keys")]
    pub keys: [Binding; SLOTS],
    pub shade: usize,
    pub palette: [u32; 8],
    pub studio_on_launch: bool,
    pub size: usize,
    pub welcome: bool,
    pub style: Style,
    pub opacity: u8,
    pub lifetime: usize,
    pub speed: usize,
    pub auto_hide: bool,
    pub edge: usize,
    pub reveal: usize,
    pub hide: usize,
    pub board_paper: usize,
    pub grid: bool,
    pub smooth: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            keys: defaults(),
            shade: 0,
            palette: PALETTE,
            studio_on_launch: true,
            size: 1,
            welcome: true,
            style: Style::Solid,
            opacity: 100,
            lifetime: 3,
            speed: 2,
            auto_hide: false,
            edge: 0,
            reveal: 1,
            hide: 2,
            board_paper: 0,
            grid: true,
            smooth: true,
        }
    }
}
impl Settings {
    pub fn valid(&self) -> bool {
        self.shade < PALETTE.len()
            && self.palette.iter().all(|&c| c <= 0xffffff)
            && self.size < WIDTHS.len()
            && (10..=100).contains(&self.opacity)
            && self.lifetime < TIMES.len()
            && self.speed < SPEEDS.len()
            && self.edge < EDGES.len()
            && self.reveal < REVEAL.len()
            && self.hide < HIDE.len()
            && self.board_paper < 4
            && self
                .keys
                .iter()
                .enumerate()
                .all(|(i, k)| k.valid() && (k.key == 0 || !self.keys[..i].contains(k)))
    }
    pub fn label(&self, n: usize) -> String {
        if self.keys[n].key == 0 {
            self.keys[n + COUNT].label()
        } else {
            self.keys[n].label()
        }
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
        assert_eq!(s.keys[COUNT].label(), "Ctrl + Button 4");
        s.keys[0] = s.keys[COUNT];
        assert!(!s.valid());
        s.keys[0] = Binding { key: 65, mods: 4 };
        assert!(!s.valid());
        s.keys[0] = Binding { key: 119, mods: 0 };
        assert!(s.valid());
        s.keys[0].key = 123;
        assert!(!s.valid());
    }
    #[test]
    fn previous_alternates_keep_their_actions() {
        let mut old = defaults()[..12].to_vec();
        old.extend_from_slice(&defaults()[COUNT..COUNT + 12]);
        old[14] = Binding { mods: 0, key: 6 };
        let s: Settings =
            serde_json::from_value(serde_json::json!({"keys":old,"auto_hide":true})).unwrap();
        assert!(s.valid() && s.auto_hide);
        assert_eq!(s.keys[COUNT].label(), "Ctrl + Button 4");
        assert_eq!(s.keys[COUNT + 2].label(), "Button 5");
        assert_eq!(s.keys[COUNT + Action::Free as usize].key, 0);
    }
    #[test]
    fn settings_upgrade_preserves_custom_keys() {
        let mut old = defaults()[..8].to_vec();
        old[0] = defaults()[8];
        let s: Settings = serde_json::from_value(serde_json::json!({"keys":old,"size":4})).unwrap();
        assert!(s.valid());
        assert_eq!(s.keys[8].key, 0);
        assert_eq!(s.keys[0], old[0]);
        assert_eq!(s.size, 4);
        let copy: Settings = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(s.keys, copy.keys);
    }
}
