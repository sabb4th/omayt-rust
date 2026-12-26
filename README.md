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

Version 2.0 is a complete rewrite of `omayt` from Python to native **Rust** (2021 edition, MSRV 1.75, `#![forbid(unsafe_code)]`, zero external crates, offline build), keeping 100% compatibility with your existing history, settings and downloads.

- **26× faster startup & 91% less RAM:** Main menu first-frame latency dropped from **119.06 ms** in Python 1.7.0 to **4.51 ms** in `80 × 24`, while resident memory dropped from **43.11 MiB to 4.02 MiB**. `--version` runs in **0.71 ms** (**181×** faster), formatting 300 cached videos takes **1.27 ms** (**103×** faster), opening a 300-track local library takes **9.55 ms** (**17.6×** faster), and compact menus emit **0 idle bytes/s** when stationary.
- **Sub-second direct stream resolution & instant video loading:** `omayt` now queries YouTube's `/youtubei/v1/player` (`IOS_PRODUCER`) directly in Rust, resolving 1080p H.264 MP4 + M4A audio in **~440–500 ms** without spawning Python, downloading the HTML watch page, or running a JS solver. Regular videos, VEVO music videos and live streams open cold in `mpv` in **~1.0–1.7 s** (and **~0.45–0.8 s** from cache), compared to **~8.6–9.1 s** via `yt-dlp`. Top 3 search results are prefetched automatically, and pausing on any row in `fzf` for **180 ms** prefetches its stream in the background before you press `Enter`. `yt-dlp` remains as an automatic fallback for restricted videos and downloads.
- **Portuguese original & dubbed audio priority:** When the UI language is Portuguese (`pt`), foreign multi-audio videos automatically query the `VISIONOS` HLS manifest using session `visitorData` to pair the highest-quality Portuguese dubbed track (`GROUP-ID="234"`, 134 kbps AAC, excluding blind audio description) with 1080p MP4 video in **~3.6 s cold** (vs **~8.6 s** in `yt-dlp`), while `yt-dlp` fallback/downloads prioritize `pt-BR` > `pt` > `pt-*` > `por` non-DRC tracks with `tv_downgraded` and `--alang` in `mpv`.
- **Direct InnerTube search & richer channel navigation:** Removes `ytdlp_worker.py` and queries InnerTube directly for search, channels and `+30` continuations. Adds **`Alt+C`** to open the selected video's channel, accent-insensitive channel matching (`caze tv/` → `CazéTV`), `@handle` with or without `/`, `UC...` IDs, full YouTube channel URLs (without false positives on queries like `AC/DC` or `24/7 lofi`), native channel `"Popular"` chip sorting on `views`, `/shorts` tab support, `Artist - Topic` `VLUU...` uploads fallback, and PT/EN/FR abbreviated view-count parsing.
- **On-disk `.sixel` cache, icon styles & UX upgrades:** Cached `.sixel` thumbnails cut repeat previews from **~57.5 ms to ~2.9 ms** (**20×** faster); persistent **Nerd Fonts / Emoji** switcher in `[7] Settings → i`; independent watch history that never overwrites your last search (`[2] Resume last search`); continuous YouTube queue in Music Mode (`n`/`b`); interactive stream spinner with `q`/`Esc` cancel; and incremental `(inode, size, mtime_ns)` local library indexing with parallel `ffprobe` batches.

### v1.7.0

- The installer and Arch package add **Omayt** to the applications menu and open it in a terminal.
- On Omarchy, the **Papercraft** and **Arcade** icons use the active theme's colors. The script refreshes them during installation. The Arch package applies the selected style at the next Omarchy icon refresh. A default color icon is included.

### v1.6.9

- **Fixed HTTP 403 in Music Mode:** Removed the `ios`/`android` mobile-client shortcut that returned 403 Forbidden audio URLs on VEVO/music videos; in-process resolution now uses `default,-tv_samsung` directly and bumps the stream cache version (`v: 2`) to automatically ignore stale entries.
- **Keeps all v1.6.8 speedups:** In-process `yt_dlp` resolution (`--no-ytdl` in `mpv`), stream URL caching, background prefetch of the next item, cached Chrome cookies, IPv4, and low-latency `mpv` buffering.

---

## 📄 License

[MIT](./LICENSE)
