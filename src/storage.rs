use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Language {
    #[default]
    En,
    Ru,
}

impl Language {
    pub fn label(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Ru => "Русский",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum QualityPreset {
    Best,
    Q2160,
    Q1440,
    #[default]
    Q1080,
    Q720,
    Q480,
}

impl QualityPreset {
    pub const ALL: [QualityPreset; 6] = [
        QualityPreset::Best,
        QualityPreset::Q2160,
        QualityPreset::Q1440,
        QualityPreset::Q1080,
        QualityPreset::Q720,
        QualityPreset::Q480,
    ];

    pub fn label(self, lang: Language) -> &'static str {
        match (self, lang) {
            (Self::Best, Language::En) => "Max",
            (Self::Best, Language::Ru) => "Макс",
            (Self::Q2160, _) => "4K",
            (Self::Q1440, _) => "1440p",
            (Self::Q1080, _) => "1080p",
            (Self::Q720, _) => "720p",
            (Self::Q480, _) => "480p",
        }
    }

    pub fn long_label(self, lang: Language) -> &'static str {
        match (self, lang) {
            (Self::Best, Language::En) => "Best available (Auto)",
            (Self::Best, Language::Ru) => "Максимальное (Авто)",
            (Self::Q2160, _) => "2160p (4K UHD)",
            (Self::Q1440, _) => "1440p (2K QHD)",
            (Self::Q1080, _) => "1080p (Full HD)",
            (Self::Q720, _) => "720p (HD)",
            (Self::Q480, Language::En) => "480p (Data saver)",
            (Self::Q480, Language::Ru) => "480p (Эконом)",
        }
    }

    pub fn ytdl_format(self) -> &'static str {
        match self {
            Self::Best => "bestvideo+bestaudio/best",
            Self::Q2160 => "bestvideo[height<=2160]+bestaudio/best[height<=2160]/best",
            Self::Q1440 => "bestvideo[height<=1440]+bestaudio/best[height<=1440]/best",
            Self::Q1080 => "bestvideo[height<=1080]+bestaudio/best[height<=1080]/best",
            Self::Q720 => "bestvideo[height<=720]+bestaudio/best[height<=720]/best",
            Self::Q480 => "bestvideo[height<=480]+bestaudio/best[height<=480]/best",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum BrowserCookieSource {
    #[default]
    None,
    Firefox,
    Chrome,
    Chromium,
    Brave,
    Edge,
}

impl BrowserCookieSource {
    pub const ALL: [BrowserCookieSource; 6] = [
        Self::None,
        Self::Firefox,
        Self::Chrome,
        Self::Chromium,
        Self::Brave,
        Self::Edge,
    ];

    pub fn label(self, lang: Language) -> &'static str {
        match (self, lang) {
            (Self::None, Language::En) => "Off",
            (Self::None, Language::Ru) => "Выкл",
            (Self::Firefox, _) => "Firefox",
            (Self::Chrome, _) => "Chrome",
            (Self::Chromium, _) => "Chromium",
            (Self::Brave, _) => "Brave",
            (Self::Edge, _) => "Edge",
        }
    }

    pub fn cli_name(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Firefox => Some("firefox"),
            Self::Chrome => Some("chrome"),
            Self::Chromium => Some("chromium"),
            Self::Brave => Some("brave"),
            Self::Edge => Some("edge"),
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub language: Language,
    pub quality: QualityPreset,
    pub cookies: BrowserCookieSource,
    pub sponsorblock: bool,
    pub hwdec: bool,
    #[serde(default = "default_true")]
    pub low_vram: bool,
    pub volume: f64,
    pub resume_playback: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            language: Language::En,
            quality: QualityPreset::Q1080,
            cookies: BrowserCookieSource::None,
            sponsorblock: true,
            hwdec: true,
            low_vram: true,
            volume: 100.0,
            resume_playback: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub url: String,
    pub title: String,
    pub service: String,
    pub last_pos: f64,
    pub duration: f64,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppStorage {
    pub config: AppConfig,
    pub history: Vec<HistoryEntry>,
}

impl AppStorage {
    fn storage_path() -> Option<PathBuf> {
        let dir = dirs::config_dir()?.join("lumina");
        let _ = fs::create_dir_all(&dir);
        Some(dir.join("state.json"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::storage_path() else {
            return Self::default();
        };
        match fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) {
        if let Some(path) = Self::storage_path()
            && let Ok(json) = serde_json::to_string_pretty(self)
        {
            let _ = fs::write(path, json);
        }
    }

    pub fn find_resume_pos(&self, url: &str) -> Option<f64> {
        if !self.config.resume_playback {
            return None;
        }
        self.history.iter().find(|h| h.url == url).and_then(|h| {
            // Don't resume if near the very end (> 95%) or very beginning (< 5s)
            if h.last_pos > 5.0 && (h.duration <= 0.0 || h.last_pos < h.duration * 0.95) {
                Some(h.last_pos)
            } else {
                None
            }
        })
    }

    pub fn upsert_history(&mut self, url: &str, title: &str, service: &str, pos: f64, duration: f64) {
        if url.trim().is_empty() {
            return;
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        if let Some(existing) = self.history.iter_mut().find(|h| h.url == url) {
            if !title.is_empty() && title != url {
                existing.title = title.to_string();
            }
            existing.service = service.to_string();
            existing.last_pos = pos;
            if duration > 0.0 {
                existing.duration = duration;
            }
            existing.updated_at = now;
        } else {
            self.history.insert(
                0,
                HistoryEntry {
                    url: url.to_string(),
                    title: if title.is_empty() {
                        url.to_string()
                    } else {
                        title.to_string()
                    },
                    service: service.to_string(),
                    last_pos: pos,
                    duration,
                    updated_at: now,
                },
            );
        }

        self.history.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        self.history.truncate(24);
    }

    pub fn remove_history(&mut self, url: &str) {
        self.history.retain(|h| h.url != url);
        self.save();
    }
}
