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

/// Older distro yt-dlp packages reject --js-runtimes even on unrelated sites.
/// Probe once off the UI thread; never block playback waiting for this hint.
static NODE: std::sync::OnceLock<String> = std::sync::OnceLock::new();

pub fn probe_node(ytdlp: &str) {
    let binary = ytdlp.to_owned();
    std::thread::spawn(move || {
        let Some(node) = dirs::home_dir()
            .map(|h| h.join(".local/bin/node"))
            .into_iter()
            .chain(
                std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
                    .map(|p| p.join("node")),
            )
            .filter(|p| p.is_absolute() && p.is_file())
            .filter_map(|p| p.into_os_string().into_string().ok())
            .find(|p| !p.contains([',', '\n', '\r', '"', '\\']))
        else {
            return;
        };
        if let Ok(out) = Command::new("timeout")
            .args(["5", &binary, "--ignore-config", "--help"])
            .output()
            && out.status.success()
            && String::from_utf8_lossy(&out.stdout).contains("--js-runtimes")
        {
            let _ = NODE.set(format!("node:{node}"));
        }
    });
}

pub fn youtube(url: &str) -> bool {
    url::Url::parse(url).ok().is_some_and(|u| {
        let host = u.host_str().unwrap_or("");
        ["youtube.com", "youtu.be", "youtube-nocookie.com"]
            .iter()
            .any(|base| {
                host == *base
                    || host
                        .strip_suffix(base)
                        .is_some_and(|prefix| prefix.ends_with('.'))
            })
    })
}

pub fn node_runtime() -> Option<&'static str> {
    NODE.get().map(String::as_str)
}

pub fn metadata_command(url: &str) -> Option<Command> {
    let mut cmd = Command::new(find_yt_dlp()?);
    cmd.args(["--ignore-config", "--no-playlist"]);
    if youtube(url)
        && let Some(runtime) = node_runtime()
    {
        cmd.args(["--js-runtimes", runtime]);
    }
    Some(cmd)
}

/// Returns true if the URL belongs to Odnoklassniki (ok.ru), where our native extractor
/// resolves streams directly in <300ms (bypassing broken yt-dlp desktop JSON parsing).
pub fn is_ok_ru(url: &str) -> bool {
    url::Url::parse(url).ok().is_some_and(|u| {
        let host = u.host_str().unwrap_or("");
        (host == "ok.ru"
            || host.ends_with(".ok.ru")
            || host == "odnoklassniki.ru"
            || host.ends_with(".odnoklassniki.ru"))
            && (u.path().starts_with("/video") || u.path().starts_with("/live"))
    })
}

/// Native, fast Rust extractor for OK.ru videos (supports up to 4K `ultra`, `quad`, `full`, `hd`, `sd`, and HLS).
pub fn resolve_ok_ru(url: &str, quality: QualityPreset) -> Result<ResolvedStream, String> {
    const UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

    // Normalize mobile links (m.ok.ru -> ok.ru)
    let fetch_url = url.replace("://m.ok.ru/", "://ok.ru/");

    let html = ureq::get(&fetch_url)
        .timeout(std::time::Duration::from_secs(15))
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
        QualityPreset::Best | QualityPreset::Q2160 => &[
            "ultra", "quad", "full", "hd", "sd", "low", "lowest", "mobile",
        ],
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
    if youtube(url) {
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
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return None;
    }
    let path = match url::Url::parse(trimmed) {
        Ok(link)
            if matches!(link.scheme(), "http" | "https")
                && link.host().is_some()
                && link.username().is_empty()
                && link.password().is_none() =>
        {
            return Some(link.into());
        }
        Ok(link) if link.scheme() == "file" => link.to_file_path().ok()?,
        Ok(_) => return None,
        Err(_) => PathBuf::from(trimmed),
    };
    if !path.is_file() {
        return None;
    }
    std::path::absolute(path)
        .ok()?
        .into_os_string()
        .into_string()
        .ok()
}

pub fn timed_link(raw: &str, seconds: f64) -> String {
    let Ok(mut u) = url::Url::parse(raw) else {
        return format!("{raw}  {}", format_time(seconds));
    };
    let pairs: Vec<_> = u
        .query_pairs()
        .filter(|(k, _)| k != "t" && k != "start")
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    u.query_pairs_mut()
        .clear()
        .extend_pairs(pairs)
        .append_pair("t", &format!("{}s", seconds as u64));
    u.into()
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
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validate_input() {
        for bad in [
            "",
            "   ",
            "не ссылка",
            "http://",
            "javascript:noop()",
            "https://x.com/\nhttps://y.com",
            "file:///nonexistent/lumina-test",
        ] {
            assert!(sanitize_input_url(bad).is_none(), "{bad}");
        }
        assert!(sanitize_input_url("file:///etc/hosts").is_some());
        assert!(sanitize_input_url("https://example.com/v").is_some());
        assert!(!is_ok_ru("https://badok.ru/video/42"));
        assert!(is_ok_ru("https://m.ok.ru/video/42"));
    }
    #[test]
    fn timestamp_keeps_other_query_pairs() {
        assert_eq!(
            timed_link("https://youtube.com/watch?v=abc&t=4s&start=3", 31.7),
            "https://youtube.com/watch?v=abc&t=31s"
        );
    }
}
