use egui::{Color32, Image, ImageSource, Vec2};

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SvgIcon {
    Bookmark,
    Logo,
    Play,
    Pause,
    Rewind,
    Forward,
    Volume,
    VolumeMute,
    Fullscreen,
    ExitFullscreen,
    Pin,
    Settings,
    Queue,
    Minimize,
    Plus,
    Clipboard,
    Stats,
    Close,
    ArrowUp,
    Sidebar,
    Clock,
    Sparkles,
    ChevronDown,
    Check,
}

impl SvgIcon {
    pub fn source(self) -> ImageSource<'static> {
        match self {
            Self::Bookmark=>ImageSource::Bytes{uri:"bytes://bookmark.svg".into(),bytes:br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" stroke="white" stroke-width="2" fill="none"><path d="M5 3H19V21L12 16L5 21Z"/></svg>"#.as_slice().into()},
            Self::Logo => ImageSource::Bytes {
                uri: "bytes://lumina_logo.svg".into(),
                bytes: LOGO_SVG.as_bytes().into(),
            },
            Self::Play => ImageSource::Bytes {
                uri: "bytes://play.svg".into(),
                bytes: PLAY_SVG.as_bytes().into(),
            },
            Self::Pause => ImageSource::Bytes {
                uri: "bytes://pause.svg".into(),
                bytes: PAUSE_SVG.as_bytes().into(),
            },
            Self::Rewind => ImageSource::Bytes {
                uri: "bytes://rewind.svg".into(),
                bytes: REWIND_SVG.as_bytes().into(),
            },
            Self::Forward => ImageSource::Bytes {
                uri: "bytes://forward.svg".into(),
                bytes: FORWARD_SVG.as_bytes().into(),
            },
            Self::Volume => ImageSource::Bytes {
                uri: "bytes://volume.svg".into(),
                bytes: VOLUME_SVG.as_bytes().into(),
            },
            Self::VolumeMute => ImageSource::Bytes {
                uri: "bytes://volume_mute.svg".into(),
                bytes: VOLUME_MUTE_SVG.as_bytes().into(),
            },
            Self::Fullscreen => ImageSource::Bytes {
                uri: "bytes://fullscreen.svg".into(),
                bytes: FULLSCREEN_SVG.as_bytes().into(),
            },
            Self::ExitFullscreen => ImageSource::Bytes {
                uri: "bytes://exit_fullscreen.svg".into(),
                bytes: EXIT_FULLSCREEN_SVG.as_bytes().into(),
            },
            Self::Pin => ImageSource::Bytes {
                uri: "bytes://pin.svg".into(),
                bytes: PIN_SVG.as_bytes().into(),
            },
            Self::Settings => ImageSource::Bytes {
                uri: "bytes://settings.svg".into(),
                bytes: SETTINGS_SVG.as_bytes().into(),
            },
            Self::Minimize => ImageSource::Bytes {
                uri: "bytes://minimize.svg".into(),
                bytes: MINIMIZE_SVG.as_bytes().into(),
            },
            Self::Queue => ImageSource::Bytes {
                uri: "bytes://queue.svg".into(),
                bytes: QUEUE_SVG.as_bytes().into(),
            },
            Self::Plus => ImageSource::Bytes {
                uri: "bytes://plus.svg".into(),
                bytes: PLUS_SVG.as_bytes().into(),
            },
            Self::Clipboard => ImageSource::Bytes {
                uri: "bytes://clipboard.svg".into(),
                bytes: CLIPBOARD_SVG.as_bytes().into(),
            },
            Self::Stats => ImageSource::Bytes {
                uri: "bytes://stats.svg".into(),
                bytes: STATS_SVG.as_bytes().into(),
            },
            Self::Close => ImageSource::Bytes {
                uri: "bytes://close.svg".into(),
                bytes: CLOSE_SVG.as_bytes().into(),
            },
            Self::ArrowUp => ImageSource::Bytes {
                uri: "bytes://arrow_up.svg".into(),
                bytes: ARROW_UP_SVG.as_bytes().into(),
            },
            Self::Sidebar => ImageSource::Bytes {
                uri: "bytes://sidebar.svg".into(),
                bytes: SIDEBAR_SVG.as_bytes().into(),
            },
            Self::Clock => ImageSource::Bytes {
                uri: "bytes://clock.svg".into(),
                bytes: CLOCK_SVG.as_bytes().into(),
            },
            Self::Sparkles => ImageSource::Bytes {
                uri: "bytes://sparkles.svg".into(),
                bytes: SPARKLES_SVG.as_bytes().into(),
            },
            Self::ChevronDown => ImageSource::Bytes {
                uri: "bytes://chevron_down.svg".into(),
                bytes: CHEVRON_DOWN_SVG.as_bytes().into(),
            },
            Self::Check => ImageSource::Bytes {
                uri: "bytes://check.svg".into(),
                bytes: CHECK_SVG.as_bytes().into(),
            },
        }
    }

    pub fn image(self, size: f32, tint: Color32) -> Image<'static> {
        Image::new(self.source())
            .fit_to_exact_size(Vec2::splat(size))
            .tint(tint)
    }
}

const LOGO_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64" fill="none">
  <defs>
    <linearGradient id="g" x1="32" y1="8" x2="32" y2="56" gradientUnits="userSpaceOnUse">
      <stop offset="0%" stop-color="#93C5FD" stop-opacity="0.95"/>
      <stop offset="55%" stop-color="#38BDF8" stop-opacity="0.65"/>
      <stop offset="100%" stop-color="#1E3A8A" stop-opacity="0.18"/>
    </linearGradient>
  </defs>
  <path d="M32 10C26.5 10 22 22 14 48C13.3 50.2 15.2 52 17.3 51C22.4 48.5 26.8 41.5 32 41.5C37.2 41.5 41.6 48.5 46.7 51C48.8 52 50.7 50.2 50 48C42 22 37.5 10 32 10Z" fill="url(#g)"/>
</svg>"##;

const PLAY_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="#FFFFFF" stroke="#FFFFFF" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><polygon points="6 4 20 12 6 20 6 4"/></svg>"##;

const PAUSE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="#FFFFFF" stroke="#FFFFFF" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><rect x="6" y="4" width="4" height="16" rx="1"/><rect x="14" y="4" width="4" height="16" rx="1"/></svg>"##;

const REWIND_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12a9 9 0 1 0 3-6.7L3 8"/><path d="M3 3v5h5"/><path d="M12 9v6"/><path d="M9.5 10.5 12 9"/></svg>"##;

const FORWARD_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 1 1-3-6.7L21 8"/><path d="M21 3v5h-5"/><path d="M12 9v6"/><path d="M14.5 10.5 12 9"/></svg>"##;

const VOLUME_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/><path d="M19.07 4.93a10 10 0 0 1 0 14.14"/></svg>"##;

const VOLUME_MUTE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><line x1="22" y1="9" x2="16" y2="15"/><line x1="16" y1="9" x2="22" y2="15"/></svg>"##;

const FULLSCREEN_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M8 3H5a2 2 0 0 0-2 2v3"/><path d="M21 8V5a2 2 0 0 0-2-2h-3"/><path d="M3 16v3a2 2 0 0 0 2 2h3"/><path d="M16 21h3a2 2 0 0 0 2-2v-3"/></svg>"##;

const EXIT_FULLSCREEN_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M8 3v3a2 2 0 0 1-2 2H3"/><path d="M21 8h-3a2 2 0 0 1-2-2V3"/><path d="M3 16h3a2 2 0 0 1 2 2v3"/><path d="M16 21v-3a2 2 0 0 1 2-2h3"/></svg>"##;

const PIN_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="4" width="20" height="16" rx="2.5"/><rect x="12" y="11" width="7" height="6" rx="1" fill="#FFFFFF" stroke="none"/></svg>"##;

const SETTINGS_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.85 1 1.51 1H21a2 2 0 0 1 0 4h-.09c-.66 0-1.25.4-1.51 1z"/></svg>"##;

const MINIMIZE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="#FFFFFF">
  <rect x="4" y="9" width="8" height="2"/>
</svg>"##;

const QUEUE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16" fill="#FFFFFF">
  <path d="M5 3h10v2H5z M5 7h10v2H5z M5 11h10v2H5z"/>
  <circle cx="2" cy="4" r="1.25"/>
  <circle cx="2" cy="8" r="1.25"/>
  <circle cx="2" cy="12" r="1.25"/>
</svg>"##;

const PLUS_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/></svg>"##;

const CLIPBOARD_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="8" y="2" width="8" height="4" rx="1"/><path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2"/></svg>"##;

const STATS_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><polyline points="22 12 18 12 15 21 9 3 6 12 2 12"/></svg>"##;

const CLOSE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/></svg>"##;

const ARROW_UP_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#06080D" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><line x1="12" y1="19" x2="12" y2="5"/><polyline points="5 12 12 5 19 12"/></svg>"##;

const SIDEBAR_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="18" height="18" rx="2.5"/><line x1="9" y1="3" x2="9" y2="21"/></svg>"##;

const CLOCK_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><polyline points="12 7 12 12 15.5 14"/></svg>"##;

const SPARKLES_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9L12 3z"/><path d="M19 3v4"/><path d="M21 5h-4"/></svg>"##;

const CHEVRON_DOWN_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="6 9 12 15 18 9"/></svg>"##;

const CHECK_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#FFFFFF" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>"##;
