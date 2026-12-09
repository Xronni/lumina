# Contributing to Lumina

Thank you for your interest in contributing to **Lumina**!

## Development Setup

1. Install Rust (`rustup`) and system dependencies:
   ```bash
   # Debian / Ubuntu
   sudo apt install libmpv-dev mpv ffmpeg pkg-config
   ```
2. Install or update `yt-dlp`:
   ```bash
   pip install -U yt-dlp
   ```
3. Clone and run in debug or release mode:
   ```bash
   git clone https://github.com/Xronni/lumina.git
   cd lumina
   cargo run --release
   ```

## Guidelines

- Keep the UI clean, minimal, and low-overhead — avoid heavy dependencies or browser engines.
- Format code with `cargo fmt` and check for warnings with `cargo clippy`.
- Use clear, Conventional Commit messages (`feat:`, `fix:`, `refactor:`, `docs:`).
- Open an issue first for large architectural changes so we can align on the design.
