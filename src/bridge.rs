//! One per-user player instance. Native Messaging has no TCP or web-facing endpoint.
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Read, Write},
    os::unix::{
        fs::DirBuilderExt,
        io::AsRawFd,
        net::{UnixListener, UnixStream},
    },
    sync::mpsc::{self, Receiver},
    time::Duration,
};
#[derive(Debug, Copy, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Play,
    Queue,
    Later,
}
#[derive(Deserialize, Serialize)]
pub struct Request {
    pub action: Action,
    pub url: String,
    pub start: Option<f64>,
}
impl Request {
    fn browser_input(input: &[u8]) -> io::Result<Self> {
        Self::validate(serde_json::from_slice(input)?)
    }
    fn protocol(raw: &str) -> io::Result<Self> {
        let u = url::Url::parse(raw).map_err(|_| io::ErrorKind::InvalidInput)?;
        if u.scheme() != "lumina" || raw.len() > 65536 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let action = match u.host_str() {
            Some("play") => Action::Play,
            Some("queue") => Action::Queue,
            Some("later") => Action::Later,
            _ => return Err(io::ErrorKind::InvalidInput.into()),
        };
        let get = |key: &str| {
            u.query_pairs()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.into_owned())
        };
        Self::validate(Self {
            action,
            url: get("url").ok_or(io::ErrorKind::InvalidInput)?,
            start: get("start").and_then(|s| s.parse().ok()),
        })
    }
    fn validate(req: Self) -> io::Result<Self> {
        if !req.url.starts_with("https://") && !req.url.starts_with("http://")
            || crate::ytdlp::sanitize_input_url(&req.url).is_none()
            || req.start.is_some_and(|n| !n.is_finite() || n < 0.)
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Ok(req)
    }
}
/// Read exactly one bounded browser message; never let GUI output share this pipe.
pub fn native() -> io::Result<()> {
    let result = (|| -> io::Result<()> {
        let mut len = [0; 4];
        let mut stdin = io::stdin().lock();
        stdin.read_exact(&mut len)?;
        let size = u32::from_ne_bytes(len) as usize;
        if size > 65536 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut bytes = vec![0; size];
        stdin.read_exact(&mut bytes)?;
        let req = Request::browser_input(&bytes)?;
        use std::os::unix::process::CommandExt;
        use std::process::{Command, Stdio};
        Command::new(std::env::current_exe()?)
            .args(["--browser", &serde_json::to_string(&req)?])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()?;
        Ok(())
    })();
    let bytes = serde_json::to_vec(&serde_json::json!({"ok":result.is_ok()}))?;
    let mut out = io::stdout().lock();
    out.write_all(&(bytes.len() as u32).to_ne_bytes())?;
    out.write_all(&bytes)
}
pub struct Inbox {
    pub rx: Receiver<Vec<Request>>,
    _lock: std::fs::File,
}
pub fn start(args: Vec<String>) -> io::Result<Option<Inbox>> {
    let batch = if args.first().is_some_and(|a| a.starts_with("lumina://")) {
        vec![Request::protocol(&args[0])?]
    } else if args.first().is_some_and(|a| a == "--browser") {
        vec![Request::browser_input(
            args.get(1).ok_or(io::ErrorKind::InvalidInput)?.as_bytes(),
        )?]
    } else {
        args.into_iter()
            .enumerate()
            .map(|(i, a)| {
                let url = crate::ytdlp::sanitize_input_url(&a).unwrap_or(a);
                Request {
                    action: if i == 0 { Action::Play } else { Action::Queue },
                    url,
                    start: None,
                }
            })
            .collect()
    };
    let dir = dirs::runtime_dir()
        .or_else(dirs::config_dir)
        .ok_or(io::ErrorKind::NotFound)?
        .join("lumina-ipc");
    std::fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(&dir)?;
    let lock = std::fs::File::create(dir.join("instance.lock"))?;
    let path = dir.join("player.sock");
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        for _ in 0..50 {
            if let Ok(mut stream) = UnixStream::connect(&path) {
                stream.set_write_timeout(Some(Duration::from_secs(2)))?;
                stream.write_all(&serde_json::to_vec(&batch)?)?;
                return Ok(None);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        return Err(io::ErrorKind::TimedOut.into());
    }
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(path)?;
    let (tx, rx) = mpsc::channel();
    if !batch.is_empty() {
        let _ = tx.send(batch);
    }
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
            if let Ok(cmd) = serde_json::from_reader(stream.take(4 * 1024 * 1024))
                && tx.send(cmd).is_err()
            {
                break;
            }
        }
    });
    Ok(Some(Inbox { rx, _lock: lock }))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protocol_checks_scheme_and_time() {
        let r = Request::protocol(
            "lumina://play?url=https%3A%2F%2Fexample.com%2Fv%3Fa%3D1%26b%3D2&start=21.5",
        )
        .unwrap();
        assert_eq!(r.url, "https://example.com/v?a=1&b=2");
        assert_eq!(r.start, Some(21.5));
        assert!(Request::protocol("lumina://later?url=file:///etc/hosts").is_err());
        assert!(Request::protocol("lumina://play?url=https://example.com&start=NaN").is_err());
    }
    #[test]
    fn browser_only_sends_web_links() {
        assert!(Request::browser_input(br#"{"action":"play","url":"file:///etc/hosts"}"#).is_err());
        assert!(
            Request::browser_input(
                br#"{"action":"later","url":"https://example.com/v","start":12.5}"#
            )
            .is_ok()
        );
    }
}
