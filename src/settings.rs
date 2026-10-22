//! Persistent settings + download history (JSON in %APPDATA%\NovaStreamPro).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Lang {
    En,
    Fr,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Palette {
    Blue,
    Green,
    Pink,
    Orange,
}

impl Palette {
    pub const ALL: [Palette; 4] = [Palette::Blue, Palette::Green, Palette::Pink, Palette::Orange];
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Browser {
    None,
    Chrome,
    Edge,
    Firefox,
    Brave,
}

impl Browser {
    pub const ALL: [Browser; 5] = [
        Browser::None,
        Browser::Chrome,
        Browser::Edge,
        Browser::Firefox,
        Browser::Brave,
    ];
    pub fn arg(self) -> Option<&'static str> {
        match self {
            Browser::None => None,
            Browser::Chrome => Some("chrome"),
            Browser::Edge => Some("edge"),
            Browser::Firefox => Some("firefox"),
            Browser::Brave => Some("brave"),
        }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub dark: bool,
    pub palette: Palette,
    pub lang: Lang,
    pub mp3_kbps: u32,
    pub auto_open: bool,
    pub show_speed: bool,
    pub embed_meta: bool,
    pub auto_update: bool,
    pub download_dir: String,
    pub audio: bool,
    pub quality: String,
    pub sub_en: bool,
    pub sub_fr: bool,
    pub cookies_browser: Browser,
    pub cookies_file: String,
}

impl Default for Settings {
    fn default() -> Self {
        let home = std::env::var("USERPROFILE")
            .or_else(|_| std::env::var("HOME"))
            .unwrap_or_else(|_| ".".into());
        Self {
            dark: true,
            palette: Palette::Blue,
            lang: Lang::En,
            mp3_kbps: 128,
            auto_open: false,
            show_speed: true,
            embed_meta: true,
            auto_update: true,
            download_dir: PathBuf::from(home).join("Downloads").to_string_lossy().into_owned(),
            audio: false,
            quality: "best".into(),
            sub_en: false,
            sub_fr: false,
            cookies_browser: Browser::None,
            cookies_file: String::new(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct HistoryItem {
    pub name: String,
    pub path: String,
    pub audio: bool,
    pub when: u64,
}

pub fn config_dir() -> PathBuf {
    let base = std::env::var("APPDATA")
        .or_else(|_| std::env::var("XDG_CONFIG_HOME"))
        .or_else(|_| std::env::var("HOME").map(|h| format!("{h}/.config")))
        .unwrap_or_else(|_| ".".into());
    let dir = PathBuf::from(base).join("NovaStreamPro");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

impl Settings {
    pub fn load() -> Self {
        let p = config_dir().join("settings.json");
        let mut s: Settings = std::fs::read_to_string(p)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        if ![96, 128, 192, 320].contains(&s.mp3_kbps) {
            s.mp3_kbps = 128;
        }
        s
    }
    pub fn save(&self) {
        if let Ok(t) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(config_dir().join("settings.json"), t);
        }
    }
}

pub fn load_history() -> Vec<HistoryItem> {
    std::fs::read_to_string(config_dir().join("history.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save_history(h: &[HistoryItem]) {
    if let Ok(t) = serde_json::to_string(h) {
        let _ = std::fs::write(config_dir().join("history.json"), t);
    }
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// "YYYY-MM-DD HH:MM" (UTC) without external crates.
pub fn fmt_time(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (h, m) = (rem / 3600, (rem % 3600) / 60);
    // civil-from-days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if mo <= 2 { y + 1 } else { y };
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{m:02}")
}
