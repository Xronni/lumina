use std::path::PathBuf;
use std::process::Command;

use crate::storage::QualityPreset;

/// Result of resolving a URL before passing it to libmpv.
#[derive(Debug, Clone)]
pub struct ResolvedStream {
    #[allow(dead_code)]
    pub original_url: String,
    pub stream_url: String,
    pub title: Option<String>,
    pub referrer: Option<String>,
    pub user_agent: Option<String>,
}

/// Locate the best available `yt-dlp` binary, preferring user-local installs (which stay fresher).
pub fn find_yt_dlp() -> Option<String> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Some(home) = dirs::home_dir() {
        candidates.push(home.join(".local/bin/yt-dlp"));
        candidates.push(home.join("bin/yt-dlp"));
    }
    candidates.push(PathBuf::from("/usr/local/bin/yt-dlp"));
    candidates.push(PathBuf::from("/usr/bin/yt-dlp"));

    for path in candidates {
        if path.is_file() {
            return Some(path.to_string_lossy().into_owned());
        }
    }

    if let Ok(out) = Command::new("which").arg("yt-dlp").output()
        && out.status.success()
    {
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !s.is_empty() {
            return Some(s);
        }
    }

    None
}

/// Returns true if the URL belongs to Odnoklassniki (ok.ru), where our native extractor
/// resolves streams directly in <300ms (bypassing broken yt-dlp desktop JSON parsing).
pub fn is_ok_ru(url: &str) -> bool {
    let lower = url.to_lowercase();
    lower.contains("ok.ru/video")
        || lower.contains("ok.ru/live")
        || lower.contains("odnoklassniki.ru/video")
}

/// Native, fast Rust extractor for OK.ru videos (supports up to 4K `ultra`, `quad`, `full`, `hd`, `sd`, and HLS).
pub fn resolve_ok_ru(url: &str, quality: QualityPreset) -> Result<ResolvedStream, String> {
    const UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

    // Normalize mobile links (m.ok.ru -> ok.ru)
    let fetch_url = url.replace("://m.ok.ru/", "://ok.ru/");

    let html = ureq::get(&fetch_url)
        .set("User-Agent", UA)
        .set("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
        .call()
        .map_err(|e| format!("OK.ru HTTP error: {e}"))?
        .into_string()
        .map_err(|e| format!("OK.ru read error: {e}"))?;

    let raw_attr = extract_data_options(&html)
        .ok_or_else(|| "Не найдены данные видео (data-options) на странице OK.ru".to_string())?;
    let unescaped = html_unescape(&raw_attr);

    let root: serde_json::Value =
        serde_json::from_str(&unescaped).map_err(|e| format!("OK.ru JSON parse error: {e}"))?;

    let metadata_val = root
        .get("flashvars")
        .and_then(|fv| fv.get("metadata"))
        .ok_or_else(|| "В ответе OK.ru отсутствует flashvars.metadata".to_string())?;

    // OK.ru switched `metadata` from a JSON string to a JSON object; handle both cleanly!
    let metadata: serde_json::Value = match metadata_val {
        serde_json::Value::String(s) => {
            serde_json::from_str(s).map_err(|e| format!("OK.ru metadata JSON error: {e}"))?
        }
        other => other.clone(),
    };

    let title = metadata
        .get("movie")
        .and_then(|m| m.get("title"))
        .and_then(|t| t.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    // Map QualityPreset to preferred OK.ru quality ladder (highest acceptable first)
    let ladder: &[&str] = match quality {
        QualityPreset::Best | QualityPreset::Q2160 => &["ultra", "quad", "full", "hd", "sd", "low", "lowest", "mobile"],
        QualityPreset::Q1440 => &["quad", "full", "hd", "sd", "low", "lowest", "mobile"],
        QualityPreset::Q1080 => &["full", "hd", "sd", "low", "lowest", "mobile"],
        QualityPreset::Q720 => &["hd", "sd", "low", "lowest", "mobile"],
        QualityPreset::Q480 => &["sd", "low", "lowest", "mobile"],
    };

    let mut chosen_url: Option<String> = None;

    if let Some(videos) = metadata.get("videos").and_then(|v| v.as_array()) {
        for &pref in ladder {
            if let Some(found) = videos.iter().find(|v| {
                v.get("name")
                    .and_then(|n| n.as_str())
                    .map(|n| n.eq_ignore_ascii_case(pref))
                    .unwrap_or(false)
            }) && let Some(u) = found.get("url").and_then(|u| u.as_str())
                && !u.is_empty()
            {
                chosen_url = Some(u.to_string());
                break;
            }
        }
    }

    // Fallback to HLS manifest if direct MP4 list wasn't present
    if chosen_url.is_none() {
        chosen_url = metadata
            .get("hlsManifestUrl")
            .and_then(|u| u.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
    }

    let stream_url = chosen_url.ok_or_else(|| {
        "OK.ru не вернул ссылки на видеопоток (возможно, видео приватное или удалено)".to_string()
    })?;

    Ok(ResolvedStream {
        original_url: url.to_string(),
        stream_url,
        title,
        referrer: Some("https://ok.ru/".to_string()),
        user_agent: Some(UA.to_string()),
    })
}

fn extract_data_options(html: &str) -> Option<String> {
    let needle = "data-options=\"";
    let start = html.find(needle)? + needle.len();
    let rest = &html[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn html_unescape(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&amp;", "&")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

/// Detect human-readable service name and brand accent color from a URL or file path.
pub fn detect_service(url: &str) -> (&'static str, egui::Color32) {
    let lower = url.to_lowercase();
    if lower.contains("youtube.com") || lower.contains("youtu.be") {
        ("YouTube", egui::Color32::from_rgb(248, 113, 113))
    } else if lower.contains("ok.ru") || lower.contains("odnoklassniki") {
        ("OK.ru", egui::Color32::from_rgb(251, 146, 60))
    } else if lower.contains("vk.com") || lower.contains("vkvideo.ru") {
        ("VK Video", egui::Color32::from_rgb(96, 165, 250))
    } else if lower.contains("twitch.tv") {
        ("Twitch", egui::Color32::from_rgb(192, 132, 252))
    } else if lower.contains("rutube.ru") {
        ("Rutube", egui::Color32::from_rgb(56, 189, 248))
    } else if lower.contains("vimeo.com") {
        ("Vimeo", egui::Color32::from_rgb(56, 189, 248))
    } else if lower.contains("dzen.ru") || lower.contains("zen.yandex") {
        ("Дзен", egui::Color32::from_rgb(226, 232, 240))
    } else if lower.contains("tiktok.com") {
        ("TikTok", egui::Color32::from_rgb(251, 113, 133))
    } else if lower.contains("bilibili.com") {
        ("Bilibili", egui::Color32::from_rgb(56, 189, 248))
    } else if lower.starts_with("http://") || lower.starts_with("https://") {
        ("Web", egui::Color32::from_rgb(125, 211, 252))
    } else {
        ("Файл", egui::Color32::from_rgb(110, 231, 183))
    }
}

/// Clean user-pasted text to extract a usable URL or local path.
pub fn sanitize_input_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches('"').trim_matches('\'');
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.contains('\n') {
        for line in trimmed.lines() {
            let l = line.trim();
            if l.starts_with("http://") || l.starts_with("https://") {
                return Some(l.to_string());
            }
        }
    }
    if let Some(stripped) = trimmed.strip_prefix("file://") {
        return Some(stripped.to_string());
    }
    Some(trimmed.to_string())
}

/// Strip non-rendering emoji variation selectors, ZWJ joiners, and skin-tone modifiers
/// that single-glyph font rasterizers cannot combine (preventing stray hollow squares).
pub fn clean_display_text(s: &str) -> String {
    s.chars()
        .filter(|&c| {
            !matches!(
                c,
                '\u{FE0E}'
                    | '\u{FE0F}'
                    | '\u{200D}'
                    | '\u{20E3}'
                    | '\u{1F3FB}'..='\u{1F3FF}'
                    | '\u{E0020}'..='\u{E007F}'
            )
        })
        .collect::<String>()
        .trim()
        .to_string()
}

/// Format seconds into `MM:SS` or `H:MM:SS`.
pub fn format_time(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "0:00".into();
    }
    let total = seconds.floor() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}
