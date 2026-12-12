# 🎬 Lumina — Minimalist Rust Video Player

<p align="center">
  <img src="assets/icon-256.png" width="128" height="128" alt="Lumina Logo">
</p>

<p align="center">
  <strong>Lumina</strong> is an ultra-lightweight, ad-free desktop video player written in Rust. Powered by <code>libmpv</code> OpenGL rendering, <code>yt-dlp</code>, and a native OK.ru extractor, it lets you paste any link (YouTube, OK.ru, VK Video, Twitch, Rutube, Vimeo, or local files) and watch in up to 4K with GPU hardware decoding — without burning 2 GB of RAM/VRAM on a browser.
</p>

<p align="center">
  <a href="https://boosty.to/xronni/single-payment/donation/809763/target?share=target_link"><img src="https://img.shields.io/badge/Boosty-Support%20Project-orange?style=flat&logo=boosty" alt="Support on Boosty"></a>
  <img src="https://img.shields.io/badge/Platform-Linux-FCC624?style=flat&logo=linux&logoColor=black" alt="Platform: Linux">
  <img src="https://img.shields.io/badge/Rust-2024-DEA584?style=flat&logo=rust&logoColor=black" alt="Rust">
  <img src="https://img.shields.io/badge/Engine-libmpv%20%2B%20yt--dlp-38BDF8?style=flat" alt="libmpv + yt-dlp">
  <img src="https://img.shields.io/badge/License-MIT-green?style=flat" alt="License: MIT">
</p>

---

## 🌐 Navigation / Навигация
* 🇺🇸 [English Version](#-english-version)
* 🇷🇺 [Русская версия](#-русская-версия)

---

## 🇺🇸 English Version

### ✨ Key Features
* ⚡ **Ultra-Low VRAM Mode (~194 MiB):** Direct zero-copy OpenGL FBO rendering via `libmpv` Render API with a lightweight Low-VRAM mode enabled by default (trimmed 30 MB cache, lightweight scaling, optional GPU `hwdec` toggle in Settings for 4K60).
* ⏩ **YouTube-Style Hold-to-2×:** Press and hold the left mouse button anywhere on the video to smoothly accelerate to `2×` speed; release to return to normal speed.
* 🌐 **Universal Service Support:** Paste any link from YouTube, OK.ru, VK Video, Twitch, Rutube, Vimeo, Dzen, TikTok, Bilibili, or drag & drop local video files. Includes a fast **native Rust extractor for OK.ru** supporting up to 4K (`ultra`).
* 🛡️ **Ad-Free + SponsorBlock:** Direct media streams bypass web player ads completely, while built-in **SponsorBlock** marks sponsored segments in amber on the timeline and automatically skips them.
* 📋 **Instant `Ctrl+V` Workflow:** Press `Ctrl+V` anywhere in the window to immediately resolve and play a link from your clipboard.
* 🎞️ **Seamless Quality Switching:** Switch between `Max`, `4K`, `1440p`, `1080p`, `720p`, and `480p` on the fly — playback resumes at the exact same second.
* 🎨 **Minimalist Dark-Blue UI:** Clean obsidian aesthetic with crisp Lucide-style SVG icons, **Google Sans Flex** typography, smooth `ease-out` animations, auto-hiding HUD & cursor, animated toggle switches, and click-outside dismissal for menus.
* 🕒 **Watch History & Queue:** Automatically remembers playback position to resume where you left off, plus a slide-over Queue drawer with automatic advance.
* 🌍 **Bilingual UI:** English (default) and Russian (`English / Русский`) switchable live in Settings.
* 🍪 **Browser Cookies Support:** Optional `--cookies-from-browser` (`Firefox`, `Chrome`, `Chromium`, `Brave`, `Edge`) for age-restricted or private videos.
* 🎛️ **System Media Controls (MPRIS2):** Integrates with Linux desktop media widgets (`org.mpris.MediaPlayer2.lumina`), PulseAudio/PipeWire mixer naming, and hardware Play/Pause/Next/Prev keyboard keys.
* 💬 **Web & Local Subtitles:** Auto-fetches YouTube/web subtitles (`en`, `ru`), lets you toggle/switch tracks via `CC` (or `C`), and supports drag & drop for local `.srt` / `.ass` / `.vtt` files.

---

### 📥 1. Installation & Requirements

#### Prerequisites:
* **Operating System:** Linux (X11 or Wayland)
* **Runtime Libraries:** `libmpv` (`libmpv.so.2`), `ffmpeg`, `yt-dlp`
* **System Packages:**
  ```bash
  # Debian / Ubuntu
  sudo apt install libmpv2 libmpv-dev ffmpeg
  pip install -U yt-dlp

  # Arch Linux
  sudo pacman -S mpv ffmpeg yt-dlp

  # Fedora
  sudo dnf install mpv-libs mpv-libs-devel ffmpeg yt-dlp
  ```

#### Option A: Prebuilt Release Archive — Recommended
Download `lumina-v1.2.1-linux-x86_64.tar.gz` and `SHA256SUMS` from the [Releases page](https://github.com/Xronni/lumina/releases/latest), verify the archive, then install:
```bash
sha256sum -c SHA256SUMS
tar -xzf lumina-v1.2.1-linux-x86_64.tar.gz
cd lumina-v1.2.1-linux-x86_64
./install.sh
```

#### Option B: Build from Source
```bash
git clone https://github.com/Xronni/lumina.git
cd lumina
./install.sh
```

> [!TIP]
> Running `./install.sh` installs `lumina` into `~/.local/bin/lumina` and registers the desktop icon in your application launcher. You can also launch a video directly from the terminal: `lumina "https://www.youtube.com/watch?v=..."`.

---

### ⚙️ 2. How It Works

* **Direct `libmpv` OpenGL Render API:** Instead of embedding a WebView or copying decoded frames back to CPU RAM, Lumina initializes `mpv_render_context` over `eframe`/`glow` and renders video directly into an OpenGL FBO only when a new video frame is decoded.
* **Hybrid Extraction Layer:** Uses a fast native Rust HTML/JSON extractor for `ok.ru` (handling both string and object `flashvars.metadata` payloads up to 4K) and delegates all other 1000+ services to `yt-dlp` via `mpv`'s `ytdl_hook`.
* **Zero-Clutter State Persistence:** Settings and watch history are stored locally in `~/.config/lumina/state.json`.

---

### ⌨️ 3. Controls & Hotkeys

| Key / Gesture | Action |
|:---:|---|
| `Ctrl+V` | Paste URL from clipboard and play immediately |
| **Drag & Drop** | Drop a URL or local video file(s) onto the window |
| `Space` / `K` / **Click** | Play / Pause |
| **Hold Left Click** | Temporary `2×` playback speed (release to restore) |
| `←` / `→` | Seek ±5s (`Shift` or `J` / `L` for ±10s) |
| `↑` / `↓` / **Scroll Wheel** | Adjust volume ±5% (boost up to 150%) |
| `M` | Mute / Unmute |
| `C` | Toggle Subtitles On / Off |
| `F` / **Double-click** | Toggle Fullscreen |
| `P` | Toggle Always-on-Top (PiP mode) |
| `I` | Toggle Stream Stats overlay (resolution, FPS, codecs, HW/SW decode) |
| `[` / `]` | Playback speed −0.25x / +0.25x |
| `Esc` | Close active popup/drawer or exit fullscreen |

---

## 🇷🇺 Русская версия

### ✨ Основные возможности
* ⚡ **Режим экономии VRAM (~194 MiB):** прямой zero-copy рендер через `libmpv` OpenGL Render API с включённым по умолчанию режимом Low VRAM (кэш 30 МБ, лёгкий скейлинг; в настройках можно переключить на GPU `hwdec` для 4K60).
* ⏩ **Ускорение `2×` по зажатию ЛКМ:** зажми левую кнопку мыши на видео — скорость плавно ускоряется до `2×` как в YouTube; при отпускании возвращается обратно.
* 🌐 **Поддержка любых сервисов:** YouTube, OK.ru, VK Video, Twitch, Rutube, Vimeo, Дзен, TikTok, Bilibili и локальные файлы. Встроен быстрый **нативный Rust-экстрактор для OK.ru** с поддержкой качества вплоть до 4K (`ultra`).
* 🛡️ **Без рекламы + SponsorBlock:** прямые потоки полностью обходят рекламу веб-плееров, а встроенный **SponsorBlock** отмечает рекламные интеграции на таймлайне и автоматически их пропускает.
* 📋 **Мгновенный запуск по `Ctrl+V`:** просто скопируй ссылку и нажми `Ctrl+V` в любом месте окна.
* 🎞️ **Переключение качества без потери позиции:** смена `Макс`, `4K`, `1440p`, `1080p`, `720p`, `480p` продолжает воспроизведение ровно с той же секунды.
* 🎨 **Минималистичный тёмно-голубой дизайн:** чистая обсидиановая тема, чёткие SVG-иконки, шрифт **Google Sans Flex**, мягкие `ease-out` анимации панелей и HUD, автоскрытие интерфейса и курсора, закрытие всех меню кликом вне области.
* 🕒 **История и очередь:** сохранение позиции просмотра с автоматическим продолжением и выезжающая панель очереди.
* 🌍 **Два языка интерфейса:** английский (по умолчанию) и русский — переключаются мгновенно в настройках.
* 🍪 **Cookies браузера:** опциональная передача cookies из `Firefox`, `Chrome`, `Chromium`, `Brave`, `Edge` для закрытых или 18+ видео.
* 🎛️ **Системные медиа-контролы (MPRIS2):** отображается в системном виджете медиапотоков (`org.mpris.MediaPlayer2.lumina`) и аудиомикшере как `Lumina`, поддерживает аппаратные медиаклавиши клавиатуры.
* 💬 **Веб- и локальные субтитры:** автоподгрузка субтитров YouTube (`en`, `ru`), меню `CC` (и хоткей `C`), а также Drag & Drop локальных `.srt` / `.ass` / `.vtt` прямо в окно.

---

### 📥 1. Установка и запуск

#### Зависимости:
```bash
# Debian / Ubuntu
sudo apt install libmpv2 libmpv-dev ffmpeg
pip install -U yt-dlp

# Arch Linux
sudo pacman -S mpv ffmpeg yt-dlp
```

#### Вариант А: Готовый релизный архив
Скачай `lumina-v1.2.1-linux-x86_64.tar.gz` и `SHA256SUMS` со страницы [Releases](https://github.com/Xronni/lumina/releases/latest), проверь контрольную сумму и установи плеер:
```bash
sha256sum -c SHA256SUMS
tar -xzf lumina-v1.2.1-linux-x86_64.tar.gz
cd lumina-v1.2.1-linux-x86_64
./install.sh
```

#### Вариант Б: Сборка из исходников
```bash
git clone https://github.com/Xronni/lumina.git
cd lumina
./install.sh
```

Для удаления достаточно запустить `./uninstall.sh`.

---

## 📄 License & Attributions
* **Lumina** is licensed under the [MIT License](LICENSE).
* Bundled fonts **Google Sans Flex** (`assets/fonts/GoogleSansFlex.ttf`) and **Noto Emoji** (`assets/fonts/NotoEmoji.ttf`) are licensed under the **SIL Open Font License 1.1**.
