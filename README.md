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

![Lumina home screen with Continue Watching and the video queue](assets/screenshots/home-en.webp)

---

## 1.3.0 — общая библиотека / unified library

[Linux x86_64](https://github.com/Xronni/lumina/releases/tag/v1.3.0) · [Firefox — signed XPI](https://github.com/Xronni/lumina/releases/download/v1.3.0/lumina-firefox-1.3.0.xpi) · [Chromium](browser/README.md)

Resume local and online videos from one home screen. Save a video for later, bookmark a moment with a note, or switch to the mini player. Browser extensions are optional.

`./install.sh --browser` — установить приложение и мост для расширений. [Подключить расширение Firefox / Chromium](browser/README.md). Для выбора файлов нужен системный XDG Desktop Portal, для обложек и кадров — FFmpeg с ffprobe. При первом запуске язык определяется по системной локали; существующие настройки сохраняются.

- `Ctrl+V` — открыть ссылку или путь; при вставке списка (один адрес на строку) остальные ролики попадут в очередь. `Ctrl+O` — выбрать один или несколько файлов.
- «История» и «Вся очередь» открывают библиотеку: очередь, история (до 1000 записей), «Смотреть позже» (`W`), закладки. `B` — запомнить момент, `Ctrl+B` — посмотреть закладки, добавить заметку, найти момент или скопировать ссылку с временем. Для локального файла копируются путь и позиция. Поддержка таймкодов в ссылках зависит от сайта.
- `P` — мини-плеер поверх окон. Перетаскивание за видео, изменение размера за нижний правый угол. `P`, двойной клик или `Esc` возвращают обычное окно. Положение и закрепление зависят от оконного менеджера, особенно на Wayland.
- На шкале времени — главы и кадры при наведении. Превью зависят от возможности чтения и перемотки исходного потока; фоновые запросы не используют cookies браузера. `Z` или «Отмена» в течение 8 секунд после пропуска возвращает к пропущенному моменту.
- Состояние: `~/.config/lumina/state.json`, обложки: `~/.cache/lumina/covers/` (с учётом XDG). При включённом SponsorBlock идентификатор ролика YouTube передаётся API SponsorBlock для получения интервалов. Отключается в настройках. Обложки и метаданные видимых карточек загружаются с сайтов видео.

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
* 🌍 **Bilingual UI:** English and Russian (`English / Русский`) switchable live in Settings.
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
  sudo apt install libmpv2 libmpv-dev ffmpeg pipx
  pipx install 'yt-dlp[default]'   # or: pipx upgrade yt-dlp

  # Arch Linux
  sudo pacman -S mpv ffmpeg yt-dlp

  # Fedora
  sudo dnf install mpv-libs mpv-libs-devel ffmpeg yt-dlp
  ```

For YouTube, use a current yt-dlp with EJS and a supported JavaScript runtime (Deno or Node.js 22+). Lumina detects Node.js on PATH or in `~/.local/bin/`. The browser extension is optional and is **not** needed to play YouTube links.

#### Option A: Prebuilt Release Archive — Recommended
Download `lumina-v1.3.0-linux-x86_64.tar.gz` and `SHA256SUMS` from the [Releases page](https://github.com/Xronni/lumina/releases/latest), verify the archive, then install:
```bash
sha256sum --ignore-missing -c SHA256SUMS
tar -xzf lumina-v1.3.0-linux-x86_64.tar.gz
cd lumina-v1.3.0-linux-x86_64
./install.sh
```

**Browser integration:** run `./install.sh --browser` instead (Python 3). For Firefox 140+, download the [Mozilla-signed XPI](https://github.com/Xronni/lumina/releases/download/v1.3.0/lumina-firefox-1.3.0.xpi) and use `about:addons` → ⚙ → Install Add-on From File. For Chrome/Chromium, enable developer mode at `chrome://extensions` and load `~/.local/share/lumina/browser/chromium` unpacked. [Details](browser/README.md).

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
| `Ctrl+O` | Open video files |
| `W` | Watch later |
| `B` / `Ctrl+B` | Bookmark this moment / open bookmarks |
| `Z` | Undo a SponsorBlock skip within 8 seconds |
| **Drag & Drop** | Drop a URL or local video file(s) onto the window |
| `Space` / `K` / **Click** | Play / Pause |
| **Hold Left Click** | Temporary `2×` playback speed (release to restore) |
| `←` / `→` | Seek ±5s (`Shift` or `J` / `L` for ±10s) |
| `↑` / `↓` / **Scroll Wheel** | Adjust volume ±5% (boost up to 150%) |
| `M` | Mute / Unmute |
| `C` | Toggle Subtitles On / Off |
| `F` / **Double-click** | Toggle Fullscreen |
| `P` | Toggle mini player (PiP) |
| `I` | Toggle Stream Stats overlay (resolution, FPS, codecs, HW/SW decode) |
| `[` / `]` | Playback speed −0.25x / +0.25x |
| `Esc` | Close active popup/drawer or exit fullscreen |

---

## 🇷🇺 Русская версия

![Главный экран Lumina с продолжением просмотра и очередью видео](assets/screenshots/home-ru.webp)

### ✨ Основные возможности
* ⚡ **Режим экономии VRAM (~194 MiB):** прямой zero-copy рендер через `libmpv` OpenGL Render API с включённым по умолчанию режимом Low VRAM (кэш 30 МБ, лёгкий скейлинг; в настройках можно переключить на GPU `hwdec` для 4K60).
* ⏩ **Ускорение `2×` по зажатию ЛКМ:** зажми левую кнопку мыши на видео — скорость плавно ускоряется до `2×` как в YouTube; при отпускании возвращается обратно.
* 🌐 **Поддержка любых сервисов:** YouTube, OK.ru, VK Video, Twitch, Rutube, Vimeo, Дзен, TikTok, Bilibili и локальные файлы. Встроен быстрый **нативный Rust-экстрактор для OK.ru** с поддержкой качества вплоть до 4K (`ultra`).
* 🛡️ **Без рекламы + SponsorBlock:** прямые потоки полностью обходят рекламу веб-плееров, а встроенный **SponsorBlock** отмечает рекламные интеграции на таймлайне и автоматически их пропускает.
* 📋 **Мгновенный запуск по `Ctrl+V`:** просто скопируй ссылку и нажми `Ctrl+V` в любом месте окна.
* 🎞️ **Переключение качества без потери позиции:** смена `Макс`, `4K`, `1440p`, `1080p`, `720p`, `480p` продолжает воспроизведение ровно с той же секунды.
* 🎨 **Минималистичный тёмно-голубой дизайн:** чистая обсидиановая тема, чёткие SVG-иконки, шрифт **Google Sans Flex**, мягкие `ease-out` анимации панелей и HUD, автоскрытие интерфейса и курсора, закрытие всех меню кликом вне области.
* 🕒 **История и очередь:** сохранение позиции просмотра с автоматическим продолжением и выезжающая панель очереди.
* 🌍 **Два языка интерфейса:** английский и русский — переключаются мгновенно в настройках.
* 🍪 **Cookies браузера:** опциональная передача cookies из `Firefox`, `Chrome`, `Chromium`, `Brave`, `Edge` для закрытых или 18+ видео.
* 🎛️ **Системные медиа-контролы (MPRIS2):** отображается в системном виджете медиапотоков (`org.mpris.MediaPlayer2.lumina`) и аудиомикшере как `Lumina`, поддерживает аппаратные медиаклавиши клавиатуры.
* 💬 **Веб- и локальные субтитры:** автоподгрузка субтитров YouTube (`en`, `ru`), меню `CC` (и хоткей `C`), а также Drag & Drop локальных `.srt` / `.ass` / `.vtt` прямо в окно.

---

### 📥 1. Установка и запуск

#### Зависимости:
```bash
# Debian / Ubuntu
sudo apt install libmpv2 libmpv-dev ffmpeg pipx
pipx install 'yt-dlp[default]'   # or: pipx upgrade yt-dlp

# Arch Linux
sudo pacman -S mpv ffmpeg yt-dlp
```

Для YouTube нужны актуальный yt-dlp с EJS и поддерживаемая среда JavaScript (Deno или Node.js 22+). Lumina ищет Node.js в `PATH` и `~/.local/bin/`. Если доступ к профилю браузера или потоку не удался, повтор для YouTube выполняется без cookies браузера. Настройки сохраняются. Расширение для просмотра не требуется.

#### Вариант А: Готовый релизный архив
Скачай `lumina-v1.3.0-linux-x86_64.tar.gz` и `SHA256SUMS` со страницы [Releases](https://github.com/Xronni/lumina/releases/latest), проверь контрольную сумму и установи плеер:
```bash
sha256sum --ignore-missing -c SHA256SUMS
tar -xzf lumina-v1.3.0-linux-x86_64.tar.gz
cd lumina-v1.3.0-linux-x86_64
./install.sh
```

**Интеграция с браузером:** вместо `./install.sh` выполни `./install.sh --browser` (нужен Python 3). Для Firefox 140+ скачай [подписанный Mozilla XPI](https://github.com/Xronni/lumina/releases/download/v1.3.0/lumina-firefox-1.3.0.xpi) и установи через `about:addons` → ⚙ → «Установить дополнение из файла». Для Chromium используй [инструкцию](browser/README.md).

#### Вариант Б: Сборка из исходников
```bash
git clone https://github.com/Xronni/lumina.git
cd lumina
./install.sh
```

Для удаления достаточно запустить `./uninstall.sh`.

---

### Packaging / Сборка для GitHub Releases

`./scripts/package-linux.sh` builds the Linux x86_64 archive with unpacked extensions in `target/dist/`. CI uploads the archive and `SHA256SUMS` as a workflow artifact, not a public release. For GitHub Releases, put the [signed Firefox extension](browser/README.md) in `target/dist/` as `lumina-firefox-<version>.xpi` before packaging. The script includes it in `SHA256SUMS`. Upload the archive, XPI and checksum file together.

## 📄 License & Attributions
* **Lumina** is licensed under the [MIT License](LICENSE).
* Bundled fonts **Google Sans Flex** (`assets/fonts/GoogleSansFlex.ttf`) and **Noto Sans** and **Noto Emoji** (`assets/fonts/NotoEmoji.ttf`) are licensed under the **SIL Open Font License 1.1**.

Home screen photo: [Unsplash](https://images.unsplash.com/photo-1470770841072-f978cf4d019e) ([license](https://unsplash.com/license)). Noto Sans license: [OFL 1.1](assets/fonts/Noto-LICENSE.txt).
