//! Bounded background work: metadata and cover art never block playback.
use crate::{
    storage::{AppStorage, MediaInfo},
    ytdlp::metadata_command,
};
use egui::{ColorImage, Context, TextureHandle};
use std::{
    collections::{HashSet, VecDeque},
    hash::{Hash, Hasher},
    io::Read,
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};

fn run(cmd: &mut Command, seconds: u64, limit: u64) -> Option<Vec<u8>> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let mut pipe = child.stdout.take()?.take(limit);
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        pipe.read_to_end(&mut buf).ok()?;
        Some(buf)
    });
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().ok()? {
            return status
                .success()
                .then(|| reader.join().ok().flatten())
                .flatten();
        }
        if start.elapsed().as_secs() >= seconds {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}
// V excludes album covers and attached pictures. Run on the picker worker,
// never on the UI thread. Without ffprobe keep the native extension filter.
pub fn has_video_track(path: &std::path::Path) -> bool {
    let Some(probe) = std::env::var_os("PATH").and_then(|path| {
        std::env::split_paths(&path)
            .map(|p| p.join("ffprobe"))
            .find(|p| p.is_file())
    }) else {
        return true;
    };
    let data = run(
        Command::new(probe)
            .args([
                "-v",
                "error",
                "-protocol_whitelist",
                "file,crypto",
                "-select_streams",
                "V:0",
                "-show_entries",
                "stream=index:format=format_name",
                "-of",
                "json",
                "-i",
            ])
            .arg(path),
        6,
        32768,
    );
    let Some(info) = data.and_then(|data| serde_json::from_slice::<serde_json::Value>(&data).ok())
    else {
        return false;
    };
    let fmt = info["format"]["format_name"].as_str().unwrap_or_default();
    info["streams"][0]["index"].is_number()
        && !fmt.ends_with("_pipe")
        && !matches!(fmt, "image2" | "gif" | "apng")
}
fn web(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}
fn frame(url: &str, time: f64, w: u32) -> Option<Vec<u8>> {
    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-nostdin",
        "-loglevel",
        "error",
        "-threads",
        "2",
        "-protocol_whitelist",
        if web(url) {
            "http,https,tcp,tls,crypto"
        } else {
            "file,crypto"
        },
    ]);
    if web(url) {
        cmd.args(["-rw_timeout", "4000000"]);
    }
    run(
        cmd.args([
            "-ss",
            &format!("{time:.2}"),
            "-i",
            url,
            "-an",
            "-sn",
            "-frames:v",
            "1",
            "-vf",
            &format!("scale={w}:-2"),
            "-threads",
            "1",
            "-f",
            "image2pipe",
            "-vcodec",
            "mjpeg",
            "-",
        ]),
        8,
        6_000_000,
    )
}
fn color(bytes: &[u8]) -> Option<ColorImage> {
    let mut decoder = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(96 * 1024 * 1024);
    decoder.limits(limits);
    let img = decoder.decode().ok()?;
    let img = if img.width() > 1400 || img.height() > 950 {
        img.thumbnail(1400, 950)
    } else {
        img
    };
    Some(ColorImage::from_rgb(
        [img.width() as usize, img.height() as usize],
        img.to_rgb8().as_raw(),
    ))
}
fn youtube_id(url: &str) -> Option<String> {
    let u = url::Url::parse(url).ok()?;
    let host = u.host_str()?;
    let id = if host == "youtu.be" {
        u.path().trim_matches('/').to_owned()
    } else if host == "youtube.com" || host.ends_with(".youtube.com") {
        u.query_pairs()
            .find(|(k, _)| k == "v")
            .map(|(_, v)| v.into_owned())
            .or_else(|| u.path().strip_prefix("/shorts/").map(String::from))?
    } else {
        return None;
    };
    (id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
    .then_some(id)
}
pub fn sponsors(url: &str) -> Option<Receiver<Vec<(f64, f64)>>> {
    let id = youtube_id(url)?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let endpoint = "https://sponsor.ajay.app/api/skipSegments";
        let Ok(response) = ureq::get(endpoint)
            .query("videoID", &id)
            .query("categories", r#"["sponsor","selfpromo"]"#)
            .timeout(Duration::from_secs(8))
            .call()
        else {
            return;
        };
        let Ok(list) = serde_json::from_reader::<_, Vec<serde_json::Value>>(
            response.into_reader().take(512000),
        ) else {
            return;
        };
        let _ = tx.send(
            list.iter()
                .filter_map(|s| {
                    let a = s["segment"][0].as_f64()?;
                    let b = s["segment"][1].as_f64()?;
                    (a >= 0. && b > a).then_some((a, b))
                })
                .collect(),
        );
    });
    Some(rx)
}
fn cover_path(url: &str) -> Option<std::path::PathBuf> {
    let dir = dirs::cache_dir()?.join("lumina/covers");
    std::fs::create_dir_all(&dir).ok()?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut h);
    if !web(url) {
        std::fs::metadata(url).ok()?.modified().ok()?.hash(&mut h);
    }
    Some(dir.join(format!("{:016x}.jpg", h.finish())))
}
fn info(url: &str) -> Option<serde_json::Value> {
    let data = if web(url) {
        run(
            metadata_command(url)?.args([
                "--socket-timeout",
                "5",
                "--retries",
                "0",
                "-J",
                "--",
                url,
            ]),
            20,
            20_000_000,
        )?
    } else {
        run(
            Command::new("ffprobe").args([
                "-v",
                "error",
                "-show_entries",
                "format=duration:format_tags=title,artist",
                "-of",
                "json",
                url,
            ]),
            6,
            200000,
        )?
    };
    serde_json::from_slice(&data).ok()
}
fn fetch(url: &str, known: bool) -> (Option<MediaInfo>, Option<ColorImage>) {
    let path = cover_path(url);
    let cached = path
        .as_ref()
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| color(&b));
    if known && cached.is_some() {
        return (None, cached);
    }
    let json = info(url).unwrap_or_default();
    let format = &json["format"];
    let text = |v: &serde_json::Value| {
        v.as_str()
            .unwrap_or_default()
            .chars()
            .take(512)
            .collect::<String>()
    };
    let meta = MediaInfo {
        title: text(if web(url) {
            &json["title"]
        } else {
            &format["tags"]["title"]
        }),
        author: text(if web(url) {
            &json["uploader"]
        } else {
            &format["tags"]["artist"]
        }),
        duration: json["duration"]
            .as_f64()
            .or_else(|| format["duration"].as_str()?.parse().ok())
            .unwrap_or_default(),
    };
    let cover = cached.or_else(|| {
        let img = if web(url) {
            let thumb = json["thumbnail"]
                .as_str()
                .filter(|s| web(s))
                .map(String::from)
                .or_else(|| {
                    youtube_id(url).map(|id| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"))
                })?;
            frame(&thumb, 0., 1280)?
        } else {
            frame(url, (meta.duration * 0.1).min(60.), 1120)?
        };
        let pixels = color(&img)?;
        if let Some(path) = path {
            let _ = std::fs::write(path, img);
        }
        Some(pixels)
    });
    (Some(meta), cover)
}
type CoverReply = (String, Option<MediaInfo>, Option<ColorImage>);
#[derive(Default)]
pub struct Covers {
    jobs: Vec<Receiver<CoverReply>>,
    tried: HashSet<String>,
    textures: VecDeque<(String, TextureHandle)>,
}
impl Covers {
    pub fn poll(&mut self, ctx: &Context, storage: &mut AppStorage) {
        self.jobs.retain(|job| match job.try_recv() {
            Ok((url, meta, img)) => {
                if let Some(meta) = meta
                    && (!meta.title.is_empty() || meta.duration > 0.)
                {
                    storage.media.insert(url.clone(), meta);
                    storage.save();
                }
                if let Some(img) = img {
                    self.textures
                        .push_front((url, ctx.load_texture("cover", img, Default::default())));
                    if self.textures.len() > 24
                        && let Some((old, _)) = self.textures.pop_back()
                    {
                        self.tried.remove(&old);
                    }
                }
                false
            }
            Err(mpsc::TryRecvError::Empty) => true,
            _ => false,
        });
    }
    pub fn get(&mut self, ctx: &Context, url: &str, known: bool) -> Option<TextureHandle> {
        if let Some(i) = self.textures.iter().position(|(key, _)| key == url) {
            let item = self.textures.remove(i)?;
            let tex = item.1.clone();
            self.textures.push_front(item);
            return Some(tex);
        }
        if self.jobs.len() < 2 && self.tried.insert(url.to_owned()) {
            let url = url.to_owned();
            let (tx, rx) = mpsc::channel();
            self.jobs.push(rx);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let (meta, pix) = if crate::ytdlp::sanitize_input_url(&url).is_some() {
                    fetch(&url, known)
                } else {
                    (None, None)
                };
                let _ = tx.send((url, meta, pix));
                ctx.request_repaint();
            });
        }
        None
    }
}
#[derive(Default)]
pub struct Preview {
    source: String,
    resolved: Option<String>,
    target: Option<(u64, Instant)>,
    job: Option<Receiver<(u64, String, Option<ColorImage>)>>,
    frames: VecDeque<(u64, Option<TextureHandle>)>,
}
impl Preview {
    pub fn reset(&mut self, url: &str) {
        *self = Self {
            source: url.to_string(),
            ..Default::default()
        };
    }
    pub fn at(&mut self, ctx: &Context, time: f64) -> Option<TextureHandle> {
        let sec = time.floor() as u64;
        if let Some(rx) = &self.job {
            match rx.try_recv() {
                Ok((t, url, img)) => {
                    self.resolved = Some(url);
                    self.frames.push_front((
                        t,
                        img.map(|img| ctx.load_texture("timeline", img, Default::default())),
                    ));
                    self.frames.truncate(24);
                    self.job = None
                }
                Err(mpsc::TryRecvError::Disconnected) => self.job = None,
                _ => (),
            }
        }
        if let Some((_, img)) = self.frames.iter().find(|(t, _)| *t == sec) {
            return img.clone();
        }
        if self.target.is_none_or(|(t, _)| t != sec) {
            self.target = Some((sec, Instant::now()));
        }
        if self.job.is_none()
            && self
                .target
                .is_some_and(|(_, since)| since.elapsed() >= Duration::from_millis(125))
        {
            let (tx, rx) = mpsc::channel();
            self.job = Some(rx);
            let orig = self.source.clone();
            let resolved = self.resolved.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let url = resolved
                    .or_else(|| {
                        if !web(&orig) {
                            return None;
                        }
                        let data = run(
                            metadata_command(&orig)?.args([
                                "-f",
                                "worstvideo[protocol^=http]/worst",
                                "-g",
                                "--",
                                &orig,
                            ]),
                            12,
                            64000,
                        )?;
                        let s = String::from_utf8(data)
                            .ok()?
                            .lines()
                            .next()?
                            .trim()
                            .to_owned();
                        web(&s).then_some(s)
                    })
                    .unwrap_or(orig);
                let img = frame(&url, sec as f64, 320).and_then(|b| color(&b));
                let _ = tx.send((sec, url, img));
                ctx.request_repaint();
            });
        } else if self.job.is_none() {
            ctx.request_repaint_after(Duration::from_millis(130));
        }
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sponsor_id_is_scoped_to_youtube() {
        let id = "abcdefg1234";
        for prefix in [
            "https://youtu.be/",
            "https://www.youtube.com/watch?v=",
            "https://youtube.com/shorts/",
        ] {
            assert_eq!(youtube_id(&format!("{prefix}{id}")).as_deref(), Some(id));
        }
        assert!(youtube_id("https://notyoutube.com/watch?v=abcdefg1234").is_none());
    }
}
