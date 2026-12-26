<div align="center">

<img src="./omayt.png" alt="omayt logo" width="104" />

# omayt

**A visual YouTube client for the terminal, built for [Omarchy Linux](https://omarchy.org). No API key required.**

**English** • [Português (Brasil)](./README.pt-BR.md) • [Français](./README.fr.md)

[![Version](https://img.shields.io/badge/version-v2.0.0-89b4fa?style=for-the-badge)](https://github.com/sabb4th/omayt/releases)
[![Platform](https://img.shields.io/badge/platform-Omarchy%20%7C%20Arch%20Linux-a6e3a1?style=for-the-badge)](https://omarchy.org)
[![Rust](https://img.shields.io/badge/rust-Zero%20external%20crates-fab387?style=for-the-badge)](./Cargo.toml)
[![License](https://img.shields.io/badge/license-MIT-f9e2af?style=for-the-badge)](./LICENSE)

<br />

<a href="./assets/screenrecording-2026-12-12_14-36-27.mp4"><img src="./assets/demo.gif" alt="Animated preview of the omayt main menu in the Ethereal theme" width="800" /></a>

**[Watch the demo (MP4)](./assets/screenrecording-2026-12-12_14-36-27.mp4)**

</div>

---

## 🚀 Quick start

```bash
git clone https://github.com/sabb4th/omayt.git && cd omayt && ./install.sh
omayt                      # interactive menu
omayt "omarchy linux"      # search YouTube directly
omayt "raimundo/"          # list videos from a channel
omayt -b                   # open the Downloads Library
```

---

## 🎨 Omarchy themes

The menu, `fzf`, preview pane and Cava visualizer follow your active Omarchy theme. `omayt` reads `~/.local/state/omarchy/current/theme/colors.toml` at startup.

| | |
| :---: | :---: |
| [![omayt main menu in the Last Horizon theme](./assets/screenshot-2026-12-12_14-35-26-omayt.png)](./assets/screenshot-2026-12-12_14-35-26-omayt.png)<br>**Last Horizon** | [![omayt main menu in the Tokyo Night theme](./assets/screenshot-2026-12-12_14-35-51-omayt.png)](./assets/screenshot-2026-12-12_14-35-51-omayt.png)<br>**Tokyo Night** |
| [![omayt main menu in the Gruvbox theme](./assets/screenshot-2026-12-12_14-36-10-omayt.png)](./assets/screenshot-2026-12-12_14-36-10-omayt.png)<br>**Gruvbox** | [![omayt main menu in the Retro 82 theme](./assets/screenshot-2026-12-12_14-37-01-omayt.png)](./assets/screenshot-2026-12-12_14-37-01-omayt.png)<br>**Retro 82** |

*The screenshots and demo were captured on v1.6.9.*

---

## ✨ Highlights

- **Zero API key, zero external crates:** Single native Rust binary (`#![forbid(unsafe_code)]`, offline build) talking directly to YouTube InnerTube alongside `fzf`, `mpv`, `ffmpeg`, `curl` and `yt-dlp`.
- **HD thumbnails (Sixel / Kitty):** Parallel prefetch with cached `.sixel` encoding (Foot) and `kitten icat` (Kitty/Ghostty), plus `chafa` fallback.
- **Hardware-accelerated playback & fast stream opening:** Direct InnerTube stream resolution (`IOS_PRODUCER` + `VISIONOS`), excludes AV1 (`[vcodec!^=av01]`), prefers **H.264/VP9** with **VA-API**, and bypasses `tv_samsung` 403 blocks with an `Ad-Wait Guard`.
- **Built-in 60 FPS Cava visualizer (`Alt+A`):** Native Rust Radix-2 stereo FFT capturing PipeWire/PulseAudio monitor audio, with 3 visual styles (`v`) and `mpv` IPC controls.
- **Downloads & offline Library (`Alt+D` / `Ctrl+B` / `omayt -b`):** Download **MP4 (1080p)**, **MP3 (V0)** or **M4A (AAC)** with embedded cover art (square-cropped 1:1 for music), tags and chapters; browse by tab (`All` / `Videos` / `Music`), play playlists (`Alt+P`), repair missing metadata (`Alt+R`) or edit tags (`Alt+E`).
- **Channel search, filters & i18n:** `channel/`, `@handle`, full channel URLs and `channel/topic` search, `Alt+C` to jump to the selected video's channel, `Alt+F` filters, +30 pagination (`Alt+M`), and full **English / Portuguese / French** UI following Omarchy's language.

---

## 📦 Installation

**Dependencies (Omarchy / Arch Linux):**

```bash
omarchy pkg add rust fzf yt-dlp mpv ffmpeg curl
```

*Optional:* `wl-clipboard`, `libnotify`, `chafa`, PipeWire/PulseAudio (`pw-record` / `parec`).

- **Installer script:** `./install.sh` (builds or uses the prebuilt release binary, installs to `~/.local/bin/omayt` and configures `yt-dlp`)
- **Arch package:** `(cd packaging && makepkg -si)`

---

## ⌨️ Essential shortcuts

| Context | Key | Action |
| :--- | :--- | :--- |
| **Search TUI** | `Enter` / `Alt+A` | Watch in **MPV (VA-API)** / listen in **Cava** |
| | `Ctrl+S` / `Alt+F` / `Alt+M` | Search YouTube / filter / load +30 results |
| | `Alt+D` / `Alt+C` / `Alt+L` | Download (MP4/MP3/M4A + cover & tags) / open channel / copy link |
| | `Ctrl+B` / `Ctrl+H` | Open **Downloads Library** / **Watch History** |
| **Library TUI** | `Enter` / `Alt+A` / `Alt+W` | Smart play / Cava / MPV window |
| | `Alt+T` / `Alt+S` / `Alt+P` | Switch tab (All/Videos/Music) / sort / play all |
| | `Alt+R` / `Alt+E` / `Alt+D` | Repair cover & metadata / edit tags / delete |
| **Cava Player** | `Space` / `←` `→` / `↑` `↓` | Play-pause / seek ±5s / volume (`m` mute, `v` style, `n`/`b` playlist) |

---

## 🚀 CLI & local storage

```bash
omayt --filter views "omarchy linux"   # filtered search
omayt --lang en|pt|fr                  # override UI language for one run
omayt -H / --history                   # open watch history
omayt -b / --library                   # open Downloads Library
omayt --fix-ytdlp                      # apply global yt-dlp & mpv VA-API config
```

- **Downloads:** `~/Videos/omayt/` (override with `OMAYT_DOWNLOAD_DIR`)
- **Cache & config:** `~/.cache/omayt/` and `~/.config/omayt/` (manageable in `[7] Settings & Diagnostics`, fully compatible with v1.x)

---

## 🆕 What's new in v2.0.0

Version 2.0 replaces the previous Python implementation with a native executable written in Rust (2021 edition, MSRV 1.75), compiled offline using only the Rust standard library (`#![forbid(unsafe_code)]`, zero external crates). This release takes over the entire project while preserving full read/write compatibility with existing files in `~/.config/omayt`, `~/.cache/omayt` and `~/Videos/omayt`.

### Technical rationale for the rewrite

In an `fzf`-driven terminal interface, moving the selection spawns a preview subprocess, changing a filter rebuilds the result list and the audio player runs continuous stereo spectral analysis at 60 Hz. Under the Python architecture, two structural bottlenecks limited responsiveness. First, every short command or preview invocation paid the fixed startup cost of the CPython interpreter (~120 ms and ~43 MiB of resident memory). Second, relying solely on `yt-dlp` for channel browsing and stream extraction meant loading the Python extractor suite, downloading the HTML watch page, running an external JavaScript solver and negotiating player clients before `mpv` could even start, which required 8.6 s to 9.1 s on cold playback.

Migrating to Rust removes both constraints. The compiled binary starts in under a millisecond for local operations and embeds a native HTTP/JSON client for YouTube's InnerTube API (using `curl` for TLS transport), taking over video search, channel browsing, pagination and primary stream resolution. The `ytdlp_worker.py` helper process has been removed; `yt-dlp` remains installed only for media downloads and as an automatic fallback for age-gated or regionally restricted videos.

### Startup latency, memory footprint and terminal I/O

In local Linux benchmarks (p50 medians across 30 cold-process runs per scenario, with 100 history entries and 300 cached search results), operational overhead dropped across wall time, resident memory (RSS) and pseudoterminal (PTY) traffic:

| Measured metric | Python 1.7.0 | Rust 2.0.0 | Speedup / delta |
| :--- | ---: | ---: | ---: |
| Main menu first frame (`80 × 24`, p50) | 119.06 ms | 4.51 ms | 26.4× faster |
| Main process resident memory (RSS) | 43.11 MiB | 4.02 MiB | -90.7% RAM |
| Short CLI command (`omayt --version`, p50) | 128.31 ms | 0.71 ms | 181.1× faster |
| Cached list formatting (300 videos, p50) | 130.63 ms | 1.27 ms | 103.0× faster |
| Local library startup (300 tracks, p50) | 168.09 ms | 9.55 ms | 17.6× faster |
| Repeat Sixel preview (`60 × 32` pane) | 131.10 ms | 2.86 ms | 45.8× faster |
| Idle PTY output (`80 × 24`, 1 s stationary) | 55,622 B/s | 0 B/s | Event-driven redraw |
| Cold regular video startup into `mpv` | ~8.6 to 9.1 s | ~1.0 to 1.7 s | ~5× to 8× faster |

In compact windows (`80 × 24`), the event loop blocks until keyboard input or a terminal resize arrives, avoiding redundant frame writes to the terminal emulator. Unix timestamps are converted to local civil dates by parsing system TZif tables directly (without spawning `date`), and column width calculation handles ANSI escapes, combining marks and wide glyphs natively.

### Direct stream resolution and video loading speed

When opening a video or music track, `omayt` queries `/youtubei/v1/player` directly using the `IOS_PRODUCER` profile in Rust. This request yields direct 1080p H.264 MP4 video (`itag=137`) and AAC M4A audio (`itag=140`) URLs in roughly 440 to 500 ms, without fetching the HTML watch page or invoking a JavaScript solver. Regular videos, VEVO music videos (free of HTTP 403 errors) and live streams begin playing in `mpv` within 1.0 s to 1.7 s cold, or 0.45 s to 0.8 s when served from the session cache.

Two background prefetch mechanisms further cut perceived latency during interactive browsing. As soon as a search completes, a background worker resolves streams for the top three results. As you move through the remaining items in `fzf`, resting the cursor on any entry for more than 180 ms (a debounce window that suppresses requests during rapid scrolling) spawns a lightweight background helper that resolves and records the stream URL in `stream_url_cache.json` before you press `Enter` or `Alt+A`.

At playback time, `mpv` runs with `--hls-bitrate=max` and `--demuxer-lavf-o=http_persistent=1` to reuse HTTP connections and lock onto the highest available HLS rendition immediately. When playing an external audio stream (`--audio-file`), `check_window` monitors `mpv` error output: if a signed URL expires prematurely, the stale cache entry is evicted and playback retries automatically via `--ytdl=yes`, preventing silent video playback. Whenever stream extraction exceeds 150 ms, an interactive terminal spinner displays elapsed time and accepts immediate cancellation via `q`, `Esc` or `Ctrl+C` while restoring TTY state cleanly.

### Original and dubbed Portuguese audio selection

When the interface language is set to Portuguese (`pt`), track selection distinguishes three cases from the API metadata. Videos recorded originally in Portuguese and single-track videos play directly from the `IOS_PRODUCER` MP4/M4A streams without extra round trips. Foreign videos carrying multiple audio tracks reuse the session `visitorData` to query the `VISIONOS` HLS manifest, select the highest-bitrate Portuguese dubbed rendition (`GROUP-ID="234"`, 134 kbps AAC), exclude blind audio-description tracks (`desc`) and pair that audio with 1080p MP4 video in roughly 3.6 s cold, down from ~8.6 s under `yt-dlp`.

For media downloads (`Alt+D`) and `yt-dlp` fallback invocations, the format selector enforces the hierarchy `pt-BR`, `pt`, regional `pt-*` variants and ISO `por`, preferring tracks without Dynamic Range Compression (DRC) and excluding audio description. The binary detects installed `node`, `quickjs` or `bun` executables automatically for `--js-runtimes`, configures `youtube:player_client=tv_downgraded,default,-tv_samsung;lang=pt`, matches `User-Agent` headers across video and external audio streams and passes `--alang=pt-BR,pt-br,pt,por,pt-PT,pt-pt` to `mpv`.

### InnerTube search and channel navigation

Video search, channel browsing and incremental +30 pagination (`Alt+M`, using `continuation` tokens and `X-Goog-Visitor-Id` headers) run directly against the InnerTube API. In both search results and watch history, the new `Alt+C` shortcut opens all videos from the selected item's channel using its cached `channel_id`.

The query parser accepts `@handle` with or without a trailing slash (`@channel` and `@channel/`), 24-character `UC...` identifiers, `channel/UC...`, `c/Name/term`, `user/Name/term` paths and full percent-encoded YouTube channel URLs, while keeping ordinary slash queries (such as `AC/DC`, `24/7 lofi`, `CI/CD`, `TCP/IP` and `GNU/Linux`) routed to standard video search. Channel name lookup performs accent-insensitive folding (`caze tv/` matches `CazéTV`) and breaks ties using verification badges and exact `@handle` matches.

The JSON parser covers current YouTube response schemas (`lockupViewModel`, `shortsLockupViewModel`, `reelItemRenderer`, `gridVideoRenderer`, `playlistVideoRenderer` and continuations nested inside `commandExecutorCommand`). Inside channels, the `views` filter triggers YouTube's server-side `"Popular"` sort chip, the `short` filter queries the dedicated `/shorts` tab, auto-generated `"Artist - Topic"` channels without a videos tab fall back automatically to their `VLUU...` uploads playlist, upcoming scheduled streams/premieres in English, Portuguese and French are filtered out and abbreviated view counts (`450 mil`, `1,2 mi`, `12.3K`) are parsed into exact integers for sorting.

### Graphics preview, music mode and library indexing

Encoded Sixel thumbnails are now cached on disk per pane width under `thumbs_hd` and `library_covers`; revisiting a video skips FFmpeg re-encoding and cuts thumbnail rendering from 57.5 ms to 2.86 ms (20× faster than uncached Sixel conversion). In `[7] Settings & Diagnostics`, pressing `i` persistently toggles between **Nerd Fonts** and **Emoji** icon sets across every screen. Watch history (`[3]`, `Ctrl+H` or `-H`) now operates strictly read-only without overwriting `last_list.json`, preserving your query, active filter and pagination in `[2] Resume last search`. Input dialogs support word deletion (`Ctrl+W` and `Alt+Backspace`), clipboard paste (`Ctrl+V`) and grapheme-safe Unicode `Backspace`.

In music mode (`[4]` or `Alt+A`), the native Rust Radix-2 stereo FFT precomputes Hann window coefficients and twiddle factors once to sustain 60 frames per second without requiring the external `cava` binary, and now supports continuous queue playback with next/previous track navigation (`n` and `b`) directly on YouTube search results. In the local library (`~/Videos/omayt`), incremental indexing validates files by `(inode, size, mtime_ns)`, runs `ffprobe` in parallel batches only on new or modified files, follows valid symlinks with `(dev, ino)` cycle protection, tolerates unreadable subdirectories and prunes orphaned cover art. All remote strings strip ANSI/OSC terminal control sequences, read-only `XDG_*` environments fall back automatically to a private (`0700`) temporary directory and normal execution leaves global `~/.config/mpv/mpv.conf` and `~/.config/yt-dlp/config` files untouched.

---

## 📄 License

[MIT](./LICENSE)
