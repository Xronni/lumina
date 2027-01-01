use std::ffi::{CStr, CString, c_char, c_double, c_int, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use eframe::glow::{self, HasContext};

use crate::mpv_ffi::*;
use crate::storage::{BrowserCookieSource, QualityPreset};

#[derive(Debug, Clone, Default)]
pub struct MediaTrack {
    pub id: i64,
    pub title: String,
    pub lang: String,
    pub codec: String,
    pub selected: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Chapter {
    pub title: String,
    pub time: f64,
    pub is_sponsor: bool,
}

#[derive(Debug, Clone)]
pub struct PlaybackState {
    pub is_idle: bool,
    pub is_loading: bool,
    pub is_buffering: bool,
    pub is_paused: bool,
    pub eof_reached: bool,
    pub time_pos: f64,
    pub duration: f64,
    pub cache_end: f64,
    pub volume: f64,
    pub muted: bool,
    pub speed: f64,
    pub media_title: String,
    pub video_width: i64,
    pub video_height: i64,
    pub fps: f64,
    pub video_codec: String,
    pub audio_codec: String,
    pub hwdec_current: String,
    pub audio_tracks: Vec<MediaTrack>,
    pub sub_tracks: Vec<MediaTrack>,
    pub chapters: Vec<Chapter>,
    pub sponsors: Vec<(f64, f64)>,
    pub last_error: Option<String>,
}

impl Default for PlaybackState {
    fn default() -> Self {
        Self {
            is_idle: true,
            is_loading: false,
            is_buffering: false,
            is_paused: false,
            eof_reached: false,
            time_pos: 0.0,
            duration: 0.0,
            cache_end: 0.0,
            volume: 100.0,
            muted: false,
            speed: 1.0,
            media_title: String::new(),
            video_width: 0,
            video_height: 0,
            fps: 0.0,
            video_codec: String::new(),
            audio_codec: String::new(),
            hwdec_current: String::new(),
            audio_tracks: Vec::new(),
            sub_tracks: Vec::new(),
            chapters: Vec::new(),
            sponsors: Vec::new(),
            last_error: None,
        }
    }
}

struct GlProcLoaders {
    egl_get_proc: Option<unsafe extern "C" fn(*const c_char) -> *mut c_void>,
    glx_get_proc: Option<unsafe extern "C" fn(*const c_char) -> *mut c_void>,
}

unsafe impl Send for GlProcLoaders {}
unsafe impl Sync for GlProcLoaders {}

static GL_LOADERS: OnceLock<GlProcLoaders> = OnceLock::new();

fn get_gl_loaders() -> &'static GlProcLoaders {
    GL_LOADERS.get_or_init(|| unsafe {
        let mut egl_get_proc = None;
        let mut glx_get_proc = None;

        let egl_handle = libc::dlopen(c"libEGL.so.1".as_ptr(), libc::RTLD_LAZY | libc::RTLD_GLOBAL);
        if !egl_handle.is_null() {
            let sym = libc::dlsym(egl_handle, c"eglGetProcAddress".as_ptr());
            if !sym.is_null() {
                egl_get_proc = Some(std::mem::transmute::<
                    *mut c_void,
                    unsafe extern "C" fn(*const c_char) -> *mut c_void,
                >(sym));
            }
        }

        let gl_handle = libc::dlopen(c"libGL.so.1".as_ptr(), libc::RTLD_LAZY | libc::RTLD_GLOBAL);
        if !gl_handle.is_null() {
            let sym = libc::dlsym(gl_handle, c"glXGetProcAddressARB".as_ptr());
            if !sym.is_null() {
                glx_get_proc = Some(std::mem::transmute::<
                    *mut c_void,
                    unsafe extern "C" fn(*const c_char) -> *mut c_void,
                >(sym));
            }
        }

        GlProcLoaders {
            egl_get_proc,
            glx_get_proc,
        }
    })
}

unsafe extern "C" fn mpv_gl_get_proc_address(
    _ctx: *mut c_void,
    name: *const c_char,
) -> *mut c_void {
    let loaders = get_gl_loaders();
    if let Some(f) = loaders.glx_get_proc {
        let ptr = unsafe { f(name) };
        if !ptr.is_null() {
            return ptr;
        }
    }
    if let Some(f) = loaders.egl_get_proc {
        let ptr = unsafe { f(name) };
        if !ptr.is_null() {
            return ptr;
        }
    }
    unsafe { libc::dlsym(libc::RTLD_DEFAULT, name) }
}

struct UpdateCallbackData {
    needs_render: Arc<AtomicBool>,
    egui_ctx: egui::Context,
}

unsafe extern "C" fn on_mpv_render_update(cb_ctx: *mut c_void) {
    if cb_ctx.is_null() {
        return;
    }
    let data = unsafe { &*(cb_ctx as *const UpdateCallbackData) };
    data.needs_render.store(true, Ordering::Release);
    data.egui_ctx.request_repaint();
}

/// Thread-safe handle wrapper around `mpv_handle`.
struct RawMpvHandle(*mut mpv_handle);
unsafe impl Send for RawMpvHandle {}
unsafe impl Sync for RawMpvHandle {}

/// OpenGL FBO renderer for libmpv. Must only be used on the OpenGL thread.
pub struct MpvGlRenderer {
    mpv_handle: *mut mpv_handle,
    render_ctx: *mut mpv_render_context,
    callback_data: Option<Box<UpdateCallbackData>>,
    needs_render: Arc<AtomicBool>,
    fbo: Option<glow::Framebuffer>,
    color_tex: Option<glow::Texture>,
    fbo_size: (i32, i32),
    initialized: bool,
}

unsafe impl Send for MpvGlRenderer {}

impl MpvGlRenderer {
    fn new(mpv_handle: *mut mpv_handle) -> Self {
        Self {
            mpv_handle,
            render_ctx: std::ptr::null_mut(),
            callback_data: None,
            needs_render: Arc::new(AtomicBool::new(true)),
            fbo: None,
            color_tex: None,
            fbo_size: (0, 0),
            initialized: false,
        }
    }

    pub fn ensure_initialized(&mut self, egui_ctx: &egui::Context) -> Result<(), String> {
        if self.initialized {
            return Ok(());
        }
        unsafe {
            let api_type = c"opengl";
            let mut gl_init = mpv_opengl_init_params {
                get_proc_address: Some(mpv_gl_get_proc_address),
                get_proc_address_ctx: std::ptr::null_mut(),
            };
            let mut params = [
                mpv_render_param {
                    param_type: MPV_RENDER_PARAM_API_TYPE,
                    data: api_type.as_ptr() as *mut c_void,
                },
                mpv_render_param {
                    param_type: MPV_RENDER_PARAM_OPENGL_INIT_PARAMS,
                    data: &mut gl_init as *mut mpv_opengl_init_params as *mut c_void,
                },
                mpv_render_param {
                    param_type: MPV_RENDER_PARAM_INVALID,
                    data: std::ptr::null_mut(),
                },
            ];

            let err = mpv_render_context_create(
                &mut self.render_ctx,
                self.mpv_handle,
                params.as_mut_ptr(),
            );
            if err < 0 {
                let msg = CStr::from_ptr(mpv_error_string(err)).to_string_lossy();
                return Err(format!("mpv_render_context_create failed: {msg}"));
            }

            let cb_box = Box::new(UpdateCallbackData {
                needs_render: Arc::clone(&self.needs_render),
                egui_ctx: egui_ctx.clone(),
            });
            let cb_ptr = &*cb_box as *const UpdateCallbackData as *mut c_void;
            mpv_render_context_set_update_callback(
                self.render_ctx,
                Some(on_mpv_render_update),
                cb_ptr,
            );
            self.callback_data = Some(cb_box);
            self.initialized = true;
        }
        Ok(())
    }

    fn ensure_fbo(&mut self, gl: &glow::Context, w: i32, h: i32) -> bool {
        if w <= 0 || h <= 0 {
            return false;
        }
        if self.fbo.is_some() && self.fbo_size == (w, h) {
            return false;
        }

        unsafe {
            if let Some(old_tex) = self.color_tex.take() {
                gl.delete_texture(old_tex);
            }
            if let Some(old_fbo) = self.fbo.take() {
                gl.delete_framebuffer(old_fbo);
            }

            let tex = gl.create_texture().expect("create GL texture");
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                w,
                h,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MIN_FILTER,
                glow::LINEAR as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MAG_FILTER,
                glow::LINEAR as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_S,
                glow::CLAMP_TO_EDGE as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_T,
                glow::CLAMP_TO_EDGE as i32,
            );
            gl.bind_texture(glow::TEXTURE_2D, None);

            let fbo = gl.create_framebuffer().expect("create GL framebuffer");
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(tex),
                0,
            );
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);

            self.color_tex = Some(tex);
            self.fbo = Some(fbo);
            self.fbo_size = (w, h);
        }
        true
    }

    pub fn paint(
        &mut self,
        gl: &glow::Context,
        egui_ctx: &egui::Context,
        viewport_x: i32,
        viewport_y: i32,
        width: i32,
        height: i32,
    ) {
        if width <= 0 || height <= 0 {
            return;
        }
        if let Err(e) = self.ensure_initialized(egui_ctx) {
            eprintln!("[Lumina] {e}");
            return;
        }
        if self.render_ctx.is_null() {
            return;
        }

        unsafe {
            // Save current GL state that egui_glow relies on
            let prev_draw_fbo = gl.get_parameter_i32(glow::DRAW_FRAMEBUFFER_BINDING);
            let prev_read_fbo = gl.get_parameter_i32(glow::READ_FRAMEBUFFER_BINDING);
            let scissor_was_enabled = gl.is_enabled(glow::SCISSOR_TEST);

            let resized = self.ensure_fbo(gl, width, height);
            let fbo_id = match self.fbo {
                Some(f) => f.0.get() as c_int,
                None => return,
            };

            // egui uses premultiplied blending and a widget clip rect. The
            // libmpv OpenGL API requires both disabled, including for the
            // intermediate, differently sized FBOs used by multi-pass scaling.
            let blend_was_enabled = gl.is_enabled(glow::BLEND);
            gl.disable(glow::BLEND);
            gl.disable(glow::SCISSOR_TEST);
            let update_flags = mpv_render_context_update(self.render_ctx);
            let should_render = resized
                || self.needs_render.swap(false, Ordering::AcqRel)
                || (update_flags & MPV_RENDER_UPDATE_FRAME) != 0;

            if should_render {
                let mut fbo_param = mpv_opengl_fbo {
                    fbo: fbo_id,
                    w: width,
                    h: height,
                    internal_format: glow::RGBA8 as c_int,
                };
                let mut flip_y: c_int = 1;
                let mut params = [
                    mpv_render_param {
                        param_type: MPV_RENDER_PARAM_OPENGL_FBO,
                        data: &mut fbo_param as *mut mpv_opengl_fbo as *mut c_void,
                    },
                    mpv_render_param {
                        param_type: MPV_RENDER_PARAM_FLIP_Y,
                        data: &mut flip_y as *mut c_int as *mut c_void,
                    },
                    mpv_render_param {
                        param_type: MPV_RENDER_PARAM_INVALID,
                        data: std::ptr::null_mut(),
                    },
                ];

                mpv_render_context_render(self.render_ctx, params.as_mut_ptr());
                mpv_render_context_report_swap(self.render_ctx);
            }

            // Blit our mpv FBO into egui's target framebuffer
            let target_draw_fbo =
                std::num::NonZeroU32::new(prev_draw_fbo as u32).map(glow::NativeFramebuffer);
            let target_read_fbo =
                std::num::NonZeroU32::new(prev_read_fbo as u32).map(glow::NativeFramebuffer);

            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, self.fbo);
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, target_draw_fbo);
            gl.blit_framebuffer(
                0,
                0,
                width,
                height,
                viewport_x,
                viewport_y,
                viewport_x + width,
                viewport_y + height,
                glow::COLOR_BUFFER_BIT,
                glow::NEAREST,
            );

            // Restore GL state cleanly for egui
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, target_read_fbo);
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, target_draw_fbo);
            if blend_was_enabled {
                gl.enable(glow::BLEND);
            }
            if scissor_was_enabled {
                gl.enable(glow::SCISSOR_TEST);
            }
        }
    }

    pub fn destroy(&mut self, gl: Option<&glow::Context>) {
        unsafe {
            if !self.render_ctx.is_null() {
                mpv_render_context_set_update_callback(self.render_ctx, None, std::ptr::null_mut());
                mpv_render_context_free(self.render_ctx);
                self.render_ctx = std::ptr::null_mut();
            }
            self.callback_data = None;
            if let Some(gl) = gl {
                if let Some(tex) = self.color_tex.take() {
                    gl.delete_texture(tex);
                }
                if let Some(fbo) = self.fbo.take() {
                    gl.delete_framebuffer(fbo);
                }
            }
            self.initialized = false;
        }
    }
}

pub struct MpvPlayer {
    handle: RawMpvHandle,
    pub renderer: Arc<Mutex<MpvGlRenderer>>,
    pub state: PlaybackState,
    ytdl_path: Option<String>,
    destroyed: bool,
    load_error: Option<c_int>,
    last_skipped_chapter: Option<f64>,
}

impl MpvPlayer {
    pub fn new(
        ytdl_path: Option<String>,
        hwdec: bool,
        low_vram: bool,
        initial_volume: f64,
    ) -> Result<Self, String> {
        unsafe {
            // libmpv requires LC_NUMERIC="C" (crucial on Russian/European locales)
            libc::setlocale(libc::LC_NUMERIC, c"C".as_ptr());

            let handle = mpv_create();
            if handle.is_null() {
                return Err("Failed to create libmpv instance".into());
            }

            let set_opt = |k: &str, v: &str| {
                let ck = CString::new(k).unwrap();
                let cv = CString::new(v).unwrap();
                mpv_set_option_string(handle, ck.as_ptr(), cv.as_ptr());
            };

            // Core video output & quality/VRAM tuning
            let use_hwdec = hwdec && !low_vram;
            set_opt("vo", "libmpv");
            set_opt("hwdec", if use_hwdec { "auto-safe" } else { "no" });
            if low_vram {
                // Lightweight GPU pipeline: no extra intermediate FBO passes
                set_opt("scale", "bilinear");
                set_opt("dscale", "bilinear");
                set_opt("cscale", "bilinear");
                set_opt("correct-downscaling", "no");
                set_opt("linear-downscaling", "no");
                set_opt("sigmoid-upscaling", "no");
                set_opt("dither-depth", "no");
            } else {
                set_opt("scale", "spline36");
                set_opt("dscale", "mitchell");
                set_opt("cscale", "spline36");
                set_opt("correct-downscaling", "yes");
                set_opt("linear-downscaling", "yes");
                set_opt("sigmoid-upscaling", "yes");
                set_opt("dither-depth", "auto");
            }
            set_opt("keep-open", "yes");
            set_opt("idle", "yes");
            set_opt("osd-level", "0");

            // Network & cache tuning
            set_opt("cache", "yes");
            if low_vram {
                set_opt("demuxer-max-bytes", "30MiB");
                set_opt("demuxer-max-back-bytes", "10MiB");
                set_opt("demuxer-readahead-secs", "12");
            } else {
                set_opt("demuxer-max-bytes", "80MiB");
                set_opt("demuxer-max-back-bytes", "30MiB");
                set_opt("demuxer-readahead-secs", "25");
            }
            set_opt("network-timeout", "20");

            // Audio
            set_opt("audio-client-name", "Lumina");
            set_opt("volume-max", "150");
            set_opt(
                "volume",
                &format!("{:.0}", initial_volume.clamp(0.0, 150.0)),
            );
            set_opt("audio-pitch-correction", "yes");

            // Subtitles (clean typography & auto-discovery)
            set_opt("sub-auto", "fuzzy");
            set_opt("sub-font", "Noto Sans");
            set_opt("sub-font-size", "38");
            set_opt("sub-border-size", "2.2");
            set_opt("sub-shadow-offset", "1.5");
            set_opt("sub-margin-y", "56");
            set_opt("sub-color", "#F4F7FC");
            set_opt("slang", "en,eng,ru,rus");
            set_opt("sid", "no");

            // yt-dlp integration
            set_opt("ytdl", "yes");
            if let Some(ref path) = ytdl_path {
                set_opt("script-opts", &format!("ytdl_hook-ytdl_path={path}"));
            }
            let err = mpv_initialize(handle);
            if err < 0 {
                let msg = CStr::from_ptr(mpv_error_string(err))
                    .to_string_lossy()
                    .into_owned();
                mpv_terminate_destroy(handle);
                return Err(format!("mpv_initialize failed: {msg}"));
            }

            let renderer = Arc::new(Mutex::new(MpvGlRenderer::new(handle)));
            Ok(Self {
                handle: RawMpvHandle(handle),
                renderer,
                state: PlaybackState {
                    volume: initial_volume,
                    ..Default::default()
                },
                ytdl_path,
                destroyed: false,
                load_error: None,
                last_skipped_chapter: None,
            })
        }
    }

    pub fn ytdl_path(&self) -> Option<&str> {
        self.ytdl_path.as_deref()
    }

    pub fn apply_ytdl_options(
        &self,
        url: &str,
        quality: QualityPreset,
        cookies: BrowserCookieSource,
        retry_at: Option<f64>,
    ) {
        let (format, options) = playback_options(
            url,
            quality,
            cookies,
            retry_at,
            crate::ytdlp::node_runtime(),
        );
        self.set_property_string("ytdl-format", &format);
        self.set_property_string("ytdl-raw-options", &options);
    }

    pub fn retryable_load_error(&self) -> bool {
        matches!(
            self.load_error,
            Some(MPV_ERROR_LOADING_FAILED | MPV_ERROR_UNKNOWN_FORMAT | MPV_ERROR_NOTHING_TO_PLAY)
        )
    }
    pub fn apply_performance_mode(&self, hwdec: bool, low_vram: bool) {
        let use_hwdec = hwdec && !low_vram;
        self.set_property_string("hwdec", if use_hwdec { "auto-safe" } else { "no" });
        if low_vram {
            self.set_property_string("scale", "bilinear");
            self.set_property_string("dscale", "bilinear");
            self.set_property_string("cscale", "bilinear");
            self.set_property_string("correct-downscaling", "no");
            self.set_property_string("linear-downscaling", "no");
            self.set_property_string("sigmoid-upscaling", "no");
            self.set_property_string("dither-depth", "no");
            self.set_property_string("demuxer-max-bytes", "30MiB");
            self.set_property_string("demuxer-max-back-bytes", "10MiB");
        } else {
            self.set_property_string("scale", "spline36");
            self.set_property_string("dscale", "mitchell");
            self.set_property_string("cscale", "spline36");
            self.set_property_string("correct-downscaling", "yes");
            self.set_property_string("linear-downscaling", "yes");
            self.set_property_string("sigmoid-upscaling", "yes");
            self.set_property_string("dither-depth", "auto");
            self.set_property_string("demuxer-max-bytes", "80MiB");
            self.set_property_string("demuxer-max-back-bytes", "30MiB");
        }
    }

    pub fn load_url(
        &mut self,
        url: &str,
        start_seconds: Option<f64>,
        force_title: Option<&str>,
        referrer: Option<&str>,
        user_agent: Option<&str>,
    ) {
        self.state = PlaybackState {
            volume: self.state.volume,
            muted: self.state.muted,
            speed: self.state.speed,
            is_loading: true,
            is_idle: false,
            ..Default::default()
        };
        self.state.eof_reached = false;
        self.state.last_error = None;
        self.load_error = None;
        self.last_skipped_chapter = None;

        if let Some(title) = force_title {
            self.set_property_string("force-media-title", title);
            self.state.media_title = title.to_string();
        } else {
            self.set_property_string("force-media-title", "");
        }

        if let Some(r) = referrer {
            self.set_property_string("referrer", r);
        } else {
            self.set_property_string("referrer", "");
        }

        if let Some(ua) = user_agent {
            self.set_property_string("user-agent", ua);
        }

        if let Some(sec) = start_seconds
            && sec > 0.0
        {
            self.set_property_string("start", &format!("{sec:.1}"));
        } else {
            self.set_property_string("start", "none");
        }

        self.command_async(&["loadfile", url, "replace"]);
        self.set_paused(false);
    }

    pub fn stop(&mut self) {
        self.command_async(&["stop"]);
        self.state = PlaybackState {
            volume: self.state.volume,
            muted: self.state.muted,
            speed: self.state.speed,
            ..PlaybackState::default()
        };
    }

    pub fn toggle_pause(&mut self) {
        let next = !self.state.is_paused;
        self.set_paused(next);
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.state.is_paused = paused;
        self.set_property_flag("pause", paused);
    }

    pub fn seek_absolute(&self, seconds: f64) {
        let clamped = seconds.max(0.0);
        let s = format!("{clamped:.2}");
        self.command_async(&["seek", &s, "absolute+exact"]);
    }

    pub fn seek_relative(&self, delta: f64) {
        let s = format!("{delta:.2}");
        self.command_async(&["seek", &s, "relative"]);
    }

    pub fn set_volume(&mut self, vol: f64) {
        let clamped = vol.clamp(0.0, 150.0);
        self.state.volume = clamped;
        self.set_property_double("volume", clamped);
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.state.muted = muted;
        self.set_property_flag("mute", muted);
    }

    pub fn toggle_mute(&mut self) {
        let next = !self.state.muted;
        self.set_muted(next);
    }

    pub fn set_speed(&mut self, speed: f64) {
        let clamped = speed.clamp(0.25, 4.0);
        self.state.speed = clamped;
        self.set_property_double("speed", clamped);
    }

    pub fn set_audio_track(&self, id: i64) {
        self.set_property_string("aid", &id.to_string());
    }

    pub fn set_sub_track(&self, id: Option<i64>) {
        match id {
            Some(id) => self.set_property_string("sid", &id.to_string()),
            None => self.set_property_string("sid", "no"),
        }
    }

    pub fn add_subtitle_file(&mut self, path: &str) {
        self.command_async(&["sub-add", path, "select"]);
    }

    /// Poll mpv events and refresh lightweight playback properties.
    /// Returns the playback position immediately before an automatic skip.
    pub fn poll(&mut self, auto_skip_sponsor: bool) -> Option<f64> {
        let mut sponsor_skipped = None;

        unsafe {
            loop {
                let ev = mpv_wait_event(self.handle.0, 0.0);
                if ev.is_null() {
                    break;
                }
                let event = &*ev;
                match event.event_id {
                    MPV_EVENT_NONE => break,
                    MPV_EVENT_START_FILE => {
                        self.state.is_loading = true;
                        self.state.is_idle = false;
                        self.state.last_error = None;
                        self.load_error = None;
                    }
                    MPV_EVENT_FILE_LOADED => {
                        self.state.is_loading = false;
                        self.state.is_idle = false;
                        self.state.eof_reached = false;
                        self.refresh_tracks_and_chapters();
                        self.refresh_media_info();
                    }
                    MPV_EVENT_PLAYBACK_RESTART => {
                        self.state.is_loading = false;
                    }
                    MPV_EVENT_END_FILE => {
                        self.state.is_loading = false;
                        if !event.data.is_null() {
                            let end = &*(event.data as *const mpv_event_end_file);
                            if end.reason == MPV_END_FILE_REASON_ERROR {
                                let err_str = CStr::from_ptr(mpv_error_string(end.error))
                                    .to_string_lossy()
                                    .into_owned();
                                self.load_error = Some(end.error);
                                self.state.last_error = Some(err_str);
                                self.state.is_idle = true;
                            } else if end.reason == MPV_END_FILE_REASON_EOF {
                                self.state.eof_reached = true;
                            }
                        }
                    }
                    MPV_EVENT_IDLE if !self.state.is_loading => {
                        self.state.is_idle = true;
                    }
                    _ => {}
                }
            }
        }

        if !self.state.is_idle && !self.state.is_loading {
            if let Some(pos) = self.get_property_double("time-pos") {
                self.state.time_pos = pos.max(0.0);
            }
            if let Some(dur) = self.get_property_double("duration") {
                self.state.duration = dur.max(0.0);
            }
            if let Some(cache_end) = self.get_property_double("demuxer-cache-time") {
                self.state.cache_end = cache_end.max(self.state.time_pos);
            }
            if let Some(paused) = self.get_property_flag("pause") {
                self.state.is_paused = paused;
            }
            if let Some(buffering) = self.get_property_flag("paused-for-cache") {
                self.state.is_buffering = buffering;
            }
            if let Some(eof) = self.get_property_flag("eof-reached") {
                self.state.eof_reached = eof;
            }
            if let Some(title) = self.get_property_string("media-title")
                && !title.is_empty()
            {
                self.state.media_title = title;
            }
            if self.state.video_width == 0 {
                self.refresh_media_info();
            }

            if auto_skip_sponsor && !self.state.is_paused {
                let pos = self.state.time_pos;
                let marked = self
                    .state
                    .chapters
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.is_sponsor)
                    .map(|(i, c)| {
                        (
                            c.time,
                            self.state
                                .chapters
                                .get(i + 1)
                                .map_or(self.state.duration, |n| n.time),
                        )
                    });
                if let Some((start, end)) = self
                    .state
                    .sponsors
                    .iter()
                    .copied()
                    .chain(marked)
                    .find(|&(a, b)| pos >= a && pos < b - 0.25)
                    && self.last_skipped_chapter != Some(start)
                {
                    self.last_skipped_chapter = Some(start);
                    self.seek_absolute(end);
                    sponsor_skipped = Some(pos);
                }
            }
        }

        sponsor_skipped
    }

    pub fn refresh_media_info(&mut self) {
        self.state.video_width = self.get_property_i64("video-params/w").unwrap_or(0);
        self.state.video_height = self.get_property_i64("video-params/h").unwrap_or(0);
        self.state.fps = self
            .get_property_double("container-fps")
            .or_else(|| self.get_property_double("estimated-vf-fps"))
            .unwrap_or(0.0);
        self.state.video_codec = self
            .get_property_string("video-codec")
            .unwrap_or_default()
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_uppercase();
        self.state.audio_codec = self
            .get_property_string("audio-codec-name")
            .unwrap_or_default()
            .to_uppercase();
        self.state.hwdec_current = self
            .get_property_string("hwdec-current")
            .unwrap_or_else(|| "no".into());
    }

    pub fn refresh_tracks_and_chapters(&mut self) {
        self.state.audio_tracks.clear();
        self.state.sub_tracks.clear();
        self.state.chapters.clear();

        if let Some(count) = self.get_property_i64("track-list/count") {
            for i in 0..count {
                let kind = self
                    .get_property_string(&format!("track-list/{i}/type"))
                    .unwrap_or_default();
                let id = self
                    .get_property_i64(&format!("track-list/{i}/id"))
                    .unwrap_or(0);
                let title = self
                    .get_property_string(&format!("track-list/{i}/title"))
                    .unwrap_or_default();
                let lang = self
                    .get_property_string(&format!("track-list/{i}/lang"))
                    .unwrap_or_default();
                let codec = self
                    .get_property_string(&format!("track-list/{i}/codec"))
                    .unwrap_or_default();
                let selected = self
                    .get_property_flag(&format!("track-list/{i}/selected"))
                    .unwrap_or(false);

                let track = MediaTrack {
                    id,
                    title,
                    lang,
                    codec,
                    selected,
                };
                match kind.as_str() {
                    "audio" => self.state.audio_tracks.push(track),
                    "sub" => self.state.sub_tracks.push(track),
                    _ => {}
                }
            }
        }

        if let Some(ch_count) = self.get_property_i64("chapter-list/count") {
            for i in 0..ch_count {
                let title = self
                    .get_property_string(&format!("chapter-list/{i}/title"))
                    .unwrap_or_default();
                let time = self
                    .get_property_double(&format!("chapter-list/{i}/time"))
                    .unwrap_or(0.0);
                let lower = title.to_lowercase();
                let is_sponsor = lower.contains("[sponsorblock]")
                    || matches!(lower.trim(), "sponsor" | "selfpromo" | "sponsored segment");
                self.state.chapters.push(Chapter {
                    title,
                    time,
                    is_sponsor,
                });
            }
        }
    }

    pub fn shutdown(&mut self, gl: Option<&glow::Context>) {
        if self.destroyed {
            return;
        }
        self.destroyed = true;
        if let Ok(mut r) = self.renderer.lock() {
            r.destroy(gl);
        }
        unsafe {
            mpv_terminate_destroy(self.handle.0);
        }
    }

    fn command_async(&self, args: &[&str]) {
        let cstrings: Vec<CString> = args.iter().filter_map(|s| CString::new(*s).ok()).collect();
        let mut ptrs: Vec<*const c_char> = cstrings.iter().map(|s| s.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        unsafe {
            mpv_command_async(self.handle.0, 0, ptrs.as_ptr());
        }
    }

    fn set_property_string(&self, name: &str, val: &str) {
        if let (Ok(cn), Ok(cv)) = (CString::new(name), CString::new(val)) {
            unsafe {
                mpv_set_property_string(self.handle.0, cn.as_ptr(), cv.as_ptr());
            }
        }
    }

    fn set_property_flag(&self, name: &str, val: bool) {
        if let Ok(cn) = CString::new(name) {
            let mut flag: c_int = if val { 1 } else { 0 };
            unsafe {
                mpv_set_property(
                    self.handle.0,
                    cn.as_ptr(),
                    MPV_FORMAT_FLAG,
                    &mut flag as *mut c_int as *mut c_void,
                );
            }
        }
    }

    fn set_property_double(&self, name: &str, mut val: f64) {
        if let Ok(cn) = CString::new(name) {
            unsafe {
                mpv_set_property(
                    self.handle.0,
                    cn.as_ptr(),
                    MPV_FORMAT_DOUBLE,
                    &mut val as *mut c_double as *mut c_void,
                );
            }
        }
    }

    fn get_property_double(&self, name: &str) -> Option<f64> {
        let cn = CString::new(name).ok()?;
        let mut val: c_double = 0.0;
        let res = unsafe {
            mpv_get_property(
                self.handle.0,
                cn.as_ptr(),
                MPV_FORMAT_DOUBLE,
                &mut val as *mut c_double as *mut c_void,
            )
        };
        (res >= 0).then_some(val)
    }

    fn get_property_i64(&self, name: &str) -> Option<i64> {
        let cn = CString::new(name).ok()?;
        let mut val: i64 = 0;
        let res = unsafe {
            mpv_get_property(
                self.handle.0,
                cn.as_ptr(),
                MPV_FORMAT_INT64,
                &mut val as *mut i64 as *mut c_void,
            )
        };
        (res >= 0).then_some(val)
    }

    fn get_property_flag(&self, name: &str) -> Option<bool> {
        let cn = CString::new(name).ok()?;
        let mut val: c_int = 0;
        let res = unsafe {
            mpv_get_property(
                self.handle.0,
                cn.as_ptr(),
                MPV_FORMAT_FLAG,
                &mut val as *mut c_int as *mut c_void,
            )
        };
        (res >= 0).then_some(val != 0)
    }

    fn get_property_string(&self, name: &str) -> Option<String> {
        let cn = CString::new(name).ok()?;
        unsafe {
            let ptr = mpv_get_property_string(self.handle.0, cn.as_ptr());
            if ptr.is_null() {
                return None;
            }
            let s = CStr::from_ptr(ptr).to_string_lossy().into_owned();
            mpv_free(ptr as *mut c_void);
            Some(s)
        }
    }
}

impl Drop for MpvPlayer {
    fn drop(&mut self) {
        self.shutdown(None);
    }
}

// None = initial open; Some(seconds) = the single retry at the original position.
fn playback_options(
    url: &str,
    quality: QualityPreset,
    cookies: BrowserCookieSource,
    retry_at: Option<f64>,
    runtime: Option<&str>,
) -> (String, String) {
    let youtube = crate::ytdlp::youtube(url);
    let mut parts = vec![
        "write-subs=".to_string(),
        "write-auto-subs=".to_string(),
        "sub-langs=en.*|ru.*".to_string(),
    ];
    if youtube && let Some(node) = runtime {
        parts.push(format!("js-runtimes={node}"));
    }
    // A locked/missing browser profile can itself be the reason the first
    // extraction failed. Do not persist the anonymous fallback in settings.
    if !(youtube && retry_at.is_some())
        && let Some(browser) = cookies.cli_name()
    {
        parts.push(format!("cookies-from-browser={browser}"));
    }
    let normal = quality.ytdl_format();
    let format = match retry_at {
        None => normal.to_owned(),
        Some(pos) if youtube => {
            // Some direct URLs report 403 only at first read. Prefer HLS for
            // fresh starts, but not for deep seeks in long VOD playlists.
            if pos <= 0. && cookies == BrowserCookieSource::None {
                let hls = normal
                    .split('/')
                    .next()
                    .unwrap_or(normal)
                    .replace("bestvideo", "bestvideo[protocol^=m3u8]")
                    .replace("bestaudio", "bestaudio[protocol^=m3u8]");
                format!("{hls}/{normal}")
            } else {
                parts
                    .extend(["check-formats=", "socket-timeout=8", "retries=1"].map(str::to_owned));
                normal.to_owned()
            }
        }
        Some(_) => {
            let muxed = normal.split('/').nth(1).unwrap_or("best");
            format!("{muxed}/{normal}")
        }
    };
    (format, parts.join(","))
}

#[cfg(test)]
mod stream_tests {
    use super::*;
    const URL: &str = "https://www.youtube.com/watch?v=abcdefg1234";
    #[test]
    fn youtube_retry_is_anonymous_and_does_not_change_resume_quality() {
        let opts = |retry| {
            playback_options(
                URL,
                QualityPreset::Q720,
                BrowserCookieSource::Firefox,
                retry,
                Some("node:/bin/node"),
            )
        };
        let (fmt, raw) = opts(None);
        assert!(raw.contains("cookies-from-browser=firefox"));
        assert!(raw.contains("js-runtimes=node:/bin/node"));
        let (retry, flags) = opts(Some(2169.));
        assert_eq!(retry, fmt);
        assert!(flags.contains("check-formats="));
        assert!(!flags.contains("cookies-from-browser"));
        assert_eq!(opts(None).1, raw);
    }
    #[test]
    fn youtube_hls_keeps_resolution_and_audio() {
        let (fmt, _) = playback_options(
            "https://youtu.be/abcdefg1234",
            QualityPreset::Q480,
            BrowserCookieSource::None,
            Some(0.),
            None,
        );
        assert!(
            fmt.starts_with("bestvideo[protocol^=m3u8][height<=480]+bestaudio[protocol^=m3u8]/")
        );
        assert!(fmt.ends_with(QualityPreset::Q480.ytdl_format()));
    }
    #[test]
    fn other_services_keep_their_cookie_and_muxed_fallback() {
        let (fmt, flags) = playback_options(
            "https://notyoutube.com/v",
            QualityPreset::Best,
            BrowserCookieSource::Firefox,
            Some(0.),
            Some("node"),
        );
        assert!(fmt.starts_with("best/"));
        assert!(flags.contains("cookies-from-browser=firefox"));
        assert!(!flags.contains("js-runtimes"));
    }
}
