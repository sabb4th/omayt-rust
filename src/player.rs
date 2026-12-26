use crate::audio::{self, End};
use crate::config::{load, now, save, App};
use crate::json::Value;
use crate::terminal::{check, clean, installed, RESET};
use crate::youtube::{self, valid_id, watch_url};
use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, IsTerminal, Read, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub(crate) mod streams;

pub const AUDIO: &str = "bestaudio/best";
pub const VIDEO: &str =
    "bestvideo[height<=?1080][vcodec!^=av01]+bestaudio/best[vcodec!^=av01]/best";
const STREAM_CACHE_VERSION: u64 = 4;
const PT_ALANG: &str = "--alang=pt-BR,pt-br,pt,por,pt-PT,pt-pt";
static PREFETCH: Mutex<()> = Mutex::new(());
static CACHE_LOCK: Mutex<()> = Mutex::new(());

pub fn extractor_args(lang: &str) -> String {
    format!("youtube:player_client=tv_downgraded,default,-tv_samsung;lang={lang}")
}

pub fn js_runtimes() -> &'static [&'static str] {
    static RUNTIMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    RUNTIMES.get_or_init(|| {
        let mut out = Vec::new();
        if installed("node") {
            out.push("node");
        }
        if installed("qjs") || installed("quickjs") {
            out.push("quickjs");
        }
        if installed("bun") {
            out.push("bun");
        }
        out
    })
}

pub fn format_for(lang: &str, fmt: &str) -> String {
    if lang != "pt" {
        return fmt.to_string();
    }
    const AUDIO_PT: [&str; 8] = [
        "[language^=pt][language!*=desc][format_id!*=?drc][language^=pt-BR]",
        "[language^=pt][language!*=desc][format_id!*=?drc][language^=pt-br]",
        "[language^=pt][language!*=desc][format_id!*=?drc][language=pt]",
        "[language^=pt][language!*=desc][format_id!*=?drc]",
        "[language^=pt][language!*=desc]",
        "[language^=por][language!*=desc]",
        "[format_note*=Portugu][format_note!*=?desc]",
        "[format_note*=portugu][format_note!*=?desc]",
    ];
    const MUXED_PT: [&str; 5] = [
        "[language^=pt-BR][language!*=desc]",
        "[language^=pt-br][language!*=desc]",
        "[language^=pt][language!*=desc]",
        "[language^=por][language!*=desc]",
        "[format_note*=Portugu][format_note!*=?desc]",
    ];
    let mut list = Vec::new();
    for part in fmt.split('/') {
        if part.contains("bestaudio") {
            for clause in AUDIO_PT {
                list.push(part.replacen("bestaudio", &format!("bestaudio{clause}"), 1));
            }
        } else if part.starts_with("best[") || part == "best" {
            for clause in MUXED_PT {
                list.push(part.replacen("best", &format!("best{clause}"), 1));
            }
        }
    }
    list.push(fmt.to_string());
    list.join("/")
}

fn available(info: &Value, include_all: bool) -> Value {
    let formats = if include_all {
        info["formats"].list()
    } else {
        &[]
    };
    std::iter::once(info)
        .chain(info["requested_formats"].list())
        .chain(formats)
        .map(|item| &item["available_at"])
        .max_by(|a, b| seconds(a).total_cmp(&seconds(b)))
        .cloned()
        .unwrap_or_default()
}

fn seconds(value: &Value) -> f64 {
    value.text().parse().unwrap_or(0.)
}

fn wait_until(app: &App, ts: &Value) {
    let ts = seconds(ts);
    let clock = || {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs_f64()
    };
    if !(0.0..=90.0).contains(&(ts - clock())) {
        return;
    }
    let warn = app.theme.bold_fg("yellow");
    let accent = app.theme.bold_fg("accent");
    let label = app.tr(
        "Waiting for YouTube ad release:",
        "Attente de la fin de la publicité YouTube :",
        "Aguardando a liberação do anúncio do YouTube:",
    );
    let remaining = app.tr("remaining...", "restantes...", "restantes...");
    loop {
        let left = ts + 0.4 - clock();
        if left <= 0.0 {
            break;
        }
        eprint!("\r  {warn}⏳ [omayt]{RESET} {label} {accent}{left:.1}s{RESET} {remaining}   ");
        thread::sleep(Duration::from_secs_f64(left.min(0.1)));
    }
    let released = app.tr(
        "Stream released! Starting playback...",
        "Flux libéré ! Démarrage de la lecture...",
        "Stream liberado! Iniciando a reprodução...",
    );
    eprintln!(
        "\r  {}✓ [omayt]{RESET} {released}\x1b[K",
        app.theme.bold_fg("green")
    );
}

pub fn hook(app: &App, args: &[String]) -> io::Result<i32> {
    let mut cmd = Command::new("yt-dlp");
    if !args.iter().any(|s| s == "--version") {
        if !args.iter().any(|s| s.starts_with("--js-runtimes")) {
            for rt in js_runtimes() {
                cmd.args(["--js-runtimes", rt]);
            }
        }
        if !args.iter().any(|s| s.starts_with("--extractor-args")) {
            cmd.args(["--extractor-args", &extractor_args(app.lang)]);
        }
        if !args
            .iter()
            .any(|s| s == "-S" || s.starts_with("--format-sort"))
        {
            cmd.args(["-S", "vcodec:h264"]);
        }
    }
    let out = cmd.args(args).output()?;
    io::stderr().write_all(&out.stderr)?;
    if out.status.success() {
        if let Ok(v) = Value::parse(&out.stdout) {
            wait_until(app, &available(&v, true));
        }
    }
    io::stdout().write_all(&out.stdout)?;
    Ok(out.status.code().unwrap_or(1))
}

fn expiry(url: &str) -> Option<u64> {
    if let Some((_, query)) = url.split_once('?') {
        if let Some(ts) = query
            .split('&')
            .find_map(|s| s.strip_prefix("expire=")?.parse().ok())
        {
            return Some(ts);
        }
    }
    let path = url.split('?').next().unwrap_or(url);
    let mut parts = path.split('/');
    while let Some(seg) = parts.next() {
        if seg == "expire" {
            if let Some(ts) = parts.next().and_then(|s| s.parse().ok()) {
                return Some(ts);
            }
        }
    }
    None
}

fn direct_url(s: &str) -> bool {
    s.starts_with("https://") || s.starts_with("http://")
}

fn video_id_from_url(url: &str) -> Option<&str> {
    for prefix in [
        "https://www.youtube.com/watch?v=",
        "https://youtube.com/watch?v=",
        "https://m.youtube.com/watch?v=",
        "https://youtu.be/",
    ] {
        if let Some(rest) = url.strip_prefix(prefix) {
            let id = rest.split(['&', '?', '#', '/']).next().unwrap_or(rest);
            if valid_id(id) {
                return Some(id);
            }
        }
    }
    None
}

fn stream_key(app: &App, url: &str, audio: bool) -> String {
    let mode = if audio { "audio" } else { "window" };
    format!("audio-{}:{mode}:{url}", app.lang)
}

fn resolve(app: &App, url: &str, audio: bool) -> Option<Value> {
    if env::var_os("OMAYT_DISABLE_DIRECT_RESOLVE").is_some() {
        return None;
    }
    let key = stream_key(app, url, audio);
    app.streams
        .get_or_resolve(&key, || resolve_uncached(app, url, audio, &key))
}

fn has_fresh_cached_stream(app: &App, url: &str, audio: bool) -> bool {
    let key = stream_key(app, url, audio);
    let cached = load(&app.cache.join("stream_url_cache.json"));
    let stream = &cached[key.as_str()];
    stream["v"].num() == STREAM_CACHE_VERSION
        && stream["expires_at"].num() > now() + 120
        && direct_url(stream[if audio { "audio_url" } else { "video_url" }].text())
}

pub fn prefetch_first(app: &App, videos: &[Value], audio: bool) {
    if env::var_os("OMAYT_NO_PREFETCH").is_some()
        || env::var_os("OMAYT_DISABLE_DIRECT_RESOLVE").is_some()
    {
        return;
    }
    let ids: Vec<String> = videos
        .iter()
        .filter_map(|v| {
            let id = v["id"].text();
            valid_id(id).then(|| id.to_string())
        })
        .take(3)
        .collect();
    if ids.is_empty() {
        return;
    }
    let app = app.clone();
    thread::spawn(move || {
        if let Ok(_permit) = PREFETCH.try_lock() {
            for id in ids {
                let _ = resolve(&app, &watch_url(&id), audio);
            }
        }
    });
}

pub fn spawn_hover_prefetch(app: &App, id: &str, audio: bool) {
    if !valid_id(id)
        || env::var_os("OMAYT_NO_PREFETCH").is_some()
        || env::var_os("OMAYT_DISABLE_DIRECT_RESOLVE").is_some()
    {
        return;
    }
    let url = watch_url(id);
    if has_fresh_cached_stream(app, &url, audio) {
        return;
    }
    let stamp = format!("{}:{id}", if audio { "a" } else { "v" });
    let _ = std::fs::write(app.cache.join("prefetch_hover"), stamp);
    let Ok(exe) = env::current_exe() else {
        return;
    };
    let mut cmd = Command::new(exe);
    cmd.args(["--lang", app.lang, "--internal-stream-prefetch"]);
    if audio {
        cmd.arg("--audio");
    }
    let _ = cmd
        .arg(id)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

pub fn run_hover_prefetch(app: &App, id: &str, audio: bool) {
    if !valid_id(id)
        || env::var_os("OMAYT_NO_PREFETCH").is_some()
        || env::var_os("OMAYT_DISABLE_DIRECT_RESOLVE").is_some()
    {
        return;
    }
    let expected = format!("{}:{id}", if audio { "a" } else { "v" });
    thread::sleep(Duration::from_millis(180));
    let current = std::fs::read_to_string(app.cache.join("prefetch_hover")).unwrap_or_default();
    if current.trim() != expected {
        return;
    }
    let url = watch_url(id);
    if !has_fresh_cached_stream(app, &url, audio) {
        let _ = resolve(app, &url, audio);
    }
}

struct RawTtyGuard(String);
impl Drop for RawTtyGuard {
    fn drop(&mut self) {
        let _ = Command::new("stty")
            .args(["-F", "/dev/tty", &self.0])
            .status();
    }
}

fn resolve_interactive(app: &App, url: &str, audio: bool) -> io::Result<Option<Value>> {
    if env::var_os("OMAYT_DISABLE_DIRECT_RESOLVE").is_some() {
        return Ok(None);
    }
    if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        return Ok(resolve(app, url, audio));
    }
    let (tx, rx) = mpsc::channel();
    let app_bg = app.clone();
    let url_bg = url.to_string();
    thread::spawn(move || {
        let _ = tx.send(resolve(&app_bg, &url_bg, audio));
    });
    // Cached hits and fast stubs return without touching /dev/tty or stty.
    if let Ok(done) = rx.recv_timeout(Duration::from_millis(150)) {
        return Ok(done);
    }
    let saved = Command::new("stty")
        .args(["-F", "/dev/tty", "-g"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    let mut tty = saved.as_deref().and_then(|_| {
        Command::new("stty")
            .args(["-F", "/dev/tty", "raw", "-echo", "min", "0", "time", "0"])
            .status()
            .ok()
            .filter(|s| s.success())
            .and_then(|_| File::open("/dev/tty").ok())
    });
    let _guard = saved.filter(|_| tty.is_some()).map(RawTtyGuard);
    let frames = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
    let accent = app.theme.bold_fg("accent");
    let muted = app.theme.fg("muted");
    let label = if app.lang == "pt" {
        "Preparando stream (áudio PT)"
    } else {
        app.tr(
            "Resolving stream",
            "Préparation du flux",
            "Preparando stream",
        )
    };
    let cancel_hint = app.tr("[q/Esc cancel]", "[q/Échap annuler]", "[q/Esc cancelar]");
    let started = Instant::now();
    let mut step = 0usize;
    loop {
        let secs = started.elapsed().as_secs_f64() + 0.15;
        let spin = frames[step % frames.len()];
        step += 1;
        eprint!(
            "\r  {accent}{spin} omayt{RESET} · {label}… {accent}{secs:.1}s{RESET}  {muted}{cancel_hint}{RESET}\x1b[K"
        );
        let _ = io::stderr().flush();
        if let Some(ref mut f) = tty {
            let mut b = [0u8; 4];
            if let Ok(n) = f.read(&mut b) {
                if b[..n]
                    .iter()
                    .any(|&c| matches!(c, b'q' | b'Q' | 0x1b | 0x03))
                {
                    eprint!("\r\x1b[K");
                    let _ = io::stderr().flush();
                    return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
                }
            }
        }
        match rx.recv_timeout(Duration::from_millis(80)) {
            Ok(done) => {
                eprint!("\r\x1b[K");
                let _ = io::stderr().flush();
                return Ok(done);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                eprint!("\r\x1b[K");
                let _ = io::stderr().flush();
                return Ok(None);
            }
        }
    }
}

fn matching_client_video<'a>(info: &'a Value, target_ua: &str) -> Option<&'a str> {
    if target_ua.is_empty() {
        return None;
    }
    info["formats"]
        .list()
        .iter()
        .filter(|f| {
            direct_url(f["url"].text())
                && !matches!(f["vcodec"].text(), "" | "none")
                && !f["vcodec"].text().starts_with("av01")
                && f["height"].num() <= 1080
                && f["http_headers"]["User-Agent"].text() == target_ua
        })
        .max_by_key(|f| {
            let h264 = u64::from(f["vcodec"].text().starts_with("avc"));
            (f["height"].num(), h264, f["tbr"].num())
        })
        .map(|f| f["url"].text())
}

fn persist_stream_entry(path: &std::path::Path, key: &str, entry: &Value) {
    if entry["expires_at"].num() <= now() + 120 {
        return;
    }
    let Ok(_lock) = CACHE_LOCK.lock() else {
        return;
    };
    let mut db = load(path);
    if let Value::Object(map) = &mut db {
        map.retain(|_, item| item["expires_at"].num() > now());
        while map.len() >= 100 {
            let Some(oldest) = map
                .iter()
                .min_by_key(|(_, item)| item["expires_at"].num())
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            map.remove(&oldest);
        }
    }
    db.set(key, entry.clone());
    let _ = save(path, &db);
}

fn resolve_uncached(app: &App, url: &str, audio: bool, key: &str) -> Option<Value> {
    let path = app.cache.join("stream_url_cache.json");
    {
        let cached = load(&path);
        let stream = &cached[key];
        if stream["v"].num() == STREAM_CACHE_VERSION
            && stream["expires_at"].num() > now() + 120
            && direct_url(stream[if audio { "audio_url" } else { "video_url" }].text())
        {
            return Some(stream.clone());
        }
    }
    if let Some(vid) = video_id_from_url(url) {
        if let Some(ds) = crate::innertube::resolve_stream(app, vid, audio) {
            let mut expires = if ds.is_live { 0 } else { now() + 4 * 3600 };
            if !ds.is_live {
                for link in [ds.video_url.as_str(), ds.audio_url.as_str()] {
                    if let Some(ts) = expiry(link) {
                        expires = expires.min(ts.saturating_sub(180));
                    }
                }
            }
            let entry = obj!(
                "v" => STREAM_CACHE_VERSION,
                "video_url" => ds.video_url,
                "audio_url" => ds.audio_url,
                "http_headers" => obj!("User-Agent" => ds.user_agent),
                "available_at" => Value::Null,
                "expires_at" => expires,
                "cached_at" => now()
            );
            persist_stream_entry(&path, key, &entry);
            return Some(entry);
        }
    }
    let fmt = format_for(app.lang, if audio { AUDIO } else { VIDEO });
    let info = youtube::info(app, url, Some(&fmt)).ok()?;
    let (mut video, mut sound) = ("", "");
    let (mut video_ua, mut audio_ua) = ("", "");
    let root_ua = info["http_headers"]["User-Agent"].text();
    for f in info["requested_formats"].list() {
        if !direct_url(f["url"].text()) {
            continue;
        }
        let ua = f["http_headers"]["User-Agent"].text();
        if !matches!(f["vcodec"].text(), "" | "none") {
            video = f["url"].text();
            video_ua = if ua.is_empty() { root_ua } else { ua };
        } else {
            sound = f["url"].text();
            audio_ua = if ua.is_empty() { root_ua } else { ua };
        }
    }
    let chosen_ua;
    if audio {
        if sound.is_empty() {
            if !video.is_empty() {
                sound = video;
                audio_ua = video_ua;
            } else {
                sound = info["url"].text();
                audio_ua = root_ua;
            }
        }
        if !direct_url(sound) {
            return None;
        }
        video = "";
        chosen_ua = audio_ua;
    } else {
        if video.is_empty() {
            video = info["url"].text();
            video_ua = root_ua;
        }
        if !direct_url(video) {
            return None;
        }
        if !sound.is_empty() && !video_ua.is_empty() && !audio_ua.is_empty() && video_ua != audio_ua
        {
            video = matching_client_video(&info, audio_ua)?;
            chosen_ua = audio_ua;
        } else {
            chosen_ua = if !video_ua.is_empty() {
                video_ua
            } else {
                audio_ua
            };
        }
    }
    let mut expires = now() + 4 * 3600;
    for link in [video, sound] {
        if let Some(ts) = expiry(link) {
            expires = expires.min(ts.saturating_sub(180));
        }
    }
    if info["is_live"].yes() || info["live_status"].text() == "is_live" {
        expires = 0;
    }
    let entry = obj!("v" => STREAM_CACHE_VERSION, "video_url" => video, "audio_url" => sound,
        "http_headers" => obj!("User-Agent" => chosen_ua),
        "available_at" => available(&info, false), "expires_at" => expires, "cached_at" => now());
    persist_stream_entry(&path, key, &entry);
    Some(entry)
}

fn remote_cmd(app: &App, url: &str, audio: bool, title: &str, stream: Option<&Value>) -> Command {
    let mut cmd = Command::new("mpv");
    cmd.args(["--cache=yes", "--demuxer-readahead-secs=3", "--demuxer-cache-wait=no",
        "--hls-bitrate=max", "--demuxer-lavf-o=http_persistent=1",
        "--stream-lavf-o=reconnect=1,reconnect_streamed=1,reconnect_on_http_error=4xx,reconnect_delay_max=5"])
        .arg(format!("--force-media-title={}", clean(title)))
        .arg(if audio { "--no-video" } else { "--hwdec=vaapi,vaapi-copy" });
    if app.lang == "pt" {
        cmd.arg(PT_ALANG);
    }
    if let Some(stream) = stream {
        wait_until(app, &stream["available_at"]);
        cmd.arg("--no-ytdl");
        let ua = stream["http_headers"]["User-Agent"].text();
        if !ua.is_empty() {
            cmd.arg(format!("--user-agent={}", clean(ua)));
        }
        let sound = stream["audio_url"].text();
        if audio {
            cmd.arg(sound);
        } else {
            if direct_url(sound) {
                cmd.arg(format!("--audio-file={sound}"));
            }
            cmd.arg(stream["video_url"].text());
        }
    } else {
        for rt in js_runtimes() {
            cmd.arg(format!("--ytdl-raw-options-append=js-runtimes={rt}"));
        }
        cmd.arg(format!(
            "--ytdl-raw-options-append=extractor-args={}",
            extractor_args(app.lang)
        ))
        .arg("--ytdl-raw-options-append=force-ipv4=")
        .arg("--ytdl-raw-options-append=format-sort=vcodec:h264")
        .arg(format!(
            "--ytdl-format={}",
            format_for(app.lang, if audio { AUDIO } else { VIDEO })
        ));
        cmd.args(["--ytdl=yes", url]);
    }
    cmd
}

fn check_window(cmd: &mut Command, has_external_audio: bool) -> io::Result<()> {
    if !has_external_audio {
        return check(cmd);
    }
    let mut child = cmd.stderr(Stdio::piped()).spawn()?;
    let stderr = child.stderr.take().unwrap();
    let audio_failed = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&audio_failed);
    let reader = thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if line.contains("Can not open external file")
                || line.contains("Failed to open https://")
                || line.contains("Failed to open http://")
            {
                flag.store(true, Ordering::Relaxed);
            }
            eprintln!("{line}");
        }
    });
    loop {
        if audio_failed.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = reader.join();
            return Err(io::Error::other("mpv external audio stream failed"));
        }
        if let Some(status) = child.try_wait()? {
            let _ = reader.join();
            if status.success() && !audio_failed.load(Ordering::Relaxed) {
                return Ok(());
            }
            return Err(io::Error::other(format!("mpv ({status})")));
        }
        thread::sleep(Duration::from_millis(25));
    }
}

fn remote_track(
    app: &App,
    video: &Value,
    audio: bool,
    next: Option<&Value>,
    queue: Option<(usize, usize)>,
) -> io::Result<End> {
    let id = video["id"].text();
    let url = if valid_id(id) {
        app.record(video)?;
        watch_url(id)
    } else {
        video["url"].text().to_string()
    };
    if !direct_url(&url) {
        return Err(io::Error::other("URL"));
    }
    let title = video.first(&["title", "id", "url"]);
    app.message(title);
    let stream = resolve_interactive(app, &url, audio)?;
    let external_audio = !audio
        && stream
            .as_ref()
            .is_some_and(|s| direct_url(s["audio_url"].text()));
    let mut cmd = remote_cmd(app, &url, audio, title, stream.as_ref());
    if env::var_os("OMAYT_NO_PREFETCH").is_none() {
        if let Some(next_id) = next.map(|v| v["id"].text()).filter(|s| valid_id(s)) {
            let next_url = watch_url(next_id);
            let app = app.clone();
            thread::spawn(move || {
                // One speculative extraction is enough, even when rapidly skipping.
                if let Ok(_permit) = PREFETCH.try_lock() {
                    resolve(&app, &next_url, audio);
                }
            });
        }
    }
    let play = |cmd: &mut Command, ext_aud: bool| {
        if audio {
            audio::play(app, cmd, video, queue)
        } else {
            check_window(cmd, ext_aud).map(|()| End::Done)
        }
    };
    match play(&mut cmd, external_audio) {
        Ok(end) => Ok(end),
        Err(e) => {
            let Some(stream) = stream else { return Err(e) };
            if e.kind() != io::ErrorKind::Other {
                return Err(e);
            }
            // A signed URL can stop working before its advertised expiration.
            // Only evict the failed entry, never a newer URL from prefetch.
            let key = stream_key(app, &url, audio);
            {
                let _guard = CACHE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
                let path = app.cache.join("stream_url_cache.json");
                let mut db = load(&path);
                if db[key.as_str()] == stream {
                    if let Value::Object(map) = &mut db {
                        map.remove(&key);
                        let _ = save(&path, &db);
                    }
                }
            }
            app.streams.evict(&key, &stream);
            app.message(app.tr(
                "Retrying with mpv’s YouTube support…",
                "Nouvel essai avec mpv…",
                "Tentando novamente com o suporte do mpv ao YouTube…",
            ));
            play(&mut remote_cmd(app, &url, audio, title, None), false)
        }
    }
}

pub fn remote(app: &App, video: &Value, audio: bool, next: Option<&Value>) -> io::Result<()> {
    remote_track(app, video, audio, next, None).map(|_| ())
}

pub fn remote_playlist(app: &App, items: &[Value], start: usize) -> io::Result<usize> {
    if items.len() <= 1 {
        if let Some(item) = items.get(start) {
            remote_track(app, item, true, None, None)?;
        }
        return Ok(start);
    }
    let mut idx = start;
    while let Some(item) = items.get(idx) {
        let end = remote_track(
            app,
            item,
            true,
            items.get(idx + 1),
            Some((idx + 1, items.len())),
        )?;
        match end {
            End::Quit => return Ok(idx),
            End::Previous => idx = (idx + items.len() - 1) % items.len(),
            End::Next | End::Done => {
                if idx + 1 < items.len() {
                    idx += 1;
                } else {
                    return Ok(idx);
                }
            }
        }
    }
    Ok(idx.min(items.len().saturating_sub(1)))
}

pub fn local(app: &App, items: &[Value], start: usize, mode: &str) -> io::Result<()> {
    let playlist = mode == "alt-p";
    if playlist
        && items
            .iter()
            .any(|item| item["media_type"].text() != "audio")
    {
        let mut cmd = Command::new("mpv");
        cmd.args(["--hwdec=vaapi,vaapi-copy", "--no-ytdl"])
            .arg(format!("--playlist-start={start}"));
        for item in items {
            cmd.arg(std::path::Path::new(item["path"].text()).canonicalize()?);
        }
        return check(&mut cmd);
    }
    let mut idx = start;
    while let Some(item) = items.get(idx) {
        let audio = mode == "alt-a" || (mode != "alt-w" && item["media_type"].text() == "audio");
        let mut cmd = Command::new("mpv");
        let path = std::path::Path::new(item["path"].text()).canonicalize()?;
        let title = clean(item["title"].text());
        cmd.arg(format!("--force-media-title={title}"))
            .arg("--no-ytdl");
        let end = if audio {
            cmd.arg("--no-video").arg(path);
            audio::play(
                app,
                &mut cmd,
                item,
                playlist.then_some((idx + 1, items.len())),
            )?
        } else {
            check(cmd.arg("--hwdec=vaapi,vaapi-copy").arg(path))?;
            End::Done
        };
        if !playlist || end == End::Quit {
            break;
        }
        idx = if end == End::Previous {
            (idx + items.len() - 1) % items.len()
        } else {
            idx + 1
        };
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preferred_languages() {
        let pt_audio = format_for("pt", AUDIO);
        assert!(pt_audio.starts_with("bestaudio[language^=pt]"));
        assert!(pt_audio.contains("[language^=pt-BR]"));
        assert!(pt_audio.contains("[language!*=desc]"));
        assert!(pt_audio.contains("[language^=por]"));
        assert!(pt_audio.ends_with("/bestaudio/best"));
        assert_eq!(format_for("en", VIDEO), VIDEO);
        assert_eq!(format_for("fr", AUDIO), AUDIO);
        assert!(format_for("pt", VIDEO).ends_with(VIDEO));
    }
    #[test]
    fn stream_expiry() {
        assert_eq!(expiry("https://example.org/file?expire=100&x=y"), Some(100));
        assert_eq!(
            expiry("https://manifest.googlevideo.com/api/manifest/hls_playlist/expire/1735170000/id/abc/index.m3u8"),
            Some(1735170000)
        );
        assert_eq!(expiry("https://example.org/"), None);
    }
    #[test]
    fn extracts_youtube_video_id_from_watch_urls() {
        assert_eq!(
            video_id_from_url("https://www.youtube.com/watch?v=0e3GPea1Tyg&t=15s"),
            Some("0e3GPea1Tyg")
        );
        assert_eq!(
            video_id_from_url("https://youtu.be/i74nh87d9TI?si=test"),
            Some("i74nh87d9TI")
        );
        assert_eq!(
            video_id_from_url("https://www.youtube.com/playlist?list=PL1234567890"),
            None
        );
        assert_eq!(
            video_id_from_url("https://example.org/watch?v=0e3GPea1Tyg"),
            None
        );
    }
}

#[cfg(test)]
mod selector {
    use super::*;
    use std::fs;

    #[test]
    fn actual_ytdlp_selects_localized_audio_or_default() {
        let file = env::temp_dir().join(format!("omayt-language-{}.json", crate::config::unique()));
        for (ui, available, expected) in [
            ("pt", "pt", "pt"),
            ("pt", "pt-BR", "pt-BR"),
            ("pt", "pt-PT", "pt-PT"),
            ("pt", "por", "por"),
            ("pt", "pt-BR-desc", "en"),
            ("pt", "fr", "en"),
            ("en", "pt-BR", "en"),
            ("fr", "pt", "en"),
        ] {
            let pref = if available.ends_with("desc") { -10 } else { -1 };
            let sample = format!(
                r#"{{"id":"12345678901","title":"Sample","webpage_url":"https://example.org/audio","extractor":"generic","extractor_key":"Generic","formats":[{{"format_id":"a","url":"https://example.org/a.m4a","vcodec":"none","acodec":"aac","abr":192,"language":"{available}","language_preference":{pref},"ext":"m4a"}},{{"format_id":"b","url":"https://example.org/b.m4a","vcodec":"none","acodec":"aac","abr":160,"language":"en","language_preference":10,"ext":"m4a"}}]}}"#
            );
            fs::write(&file, sample).unwrap();
            let result = Command::new("yt-dlp")
                .args([
                    "--ignore-config",
                    "--no-cache-dir",
                    "--simulate",
                    "--load-info-json",
                ])
                .arg(&file)
                .arg("-f")
                .arg(format_for(ui, AUDIO))
                .args(["--print", "language"])
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            assert_eq!(String::from_utf8_lossy(&result.stdout).trim(), expected);
        }
        // When both pt-PT (higher bitrate) and pt-BR exist, pt-BR wins.
        let dual = r#"{"id":"12345678901","title":"Dual","webpage_url":"https://example.org/audio","extractor":"generic","extractor_key":"Generic","formats":[{"format_id":"pt_pt","url":"https://example.org/1.m4a","vcodec":"none","acodec":"aac","abr":192,"language":"pt-PT","ext":"m4a"},{"format_id":"pt_br_drc","url":"https://example.org/2.m4a","vcodec":"none","acodec":"aac","abr":160,"language":"pt-BR","ext":"m4a"},{"format_id":"pt_br","url":"https://example.org/3.m4a","vcodec":"none","acodec":"aac","abr":128,"language":"pt-BR","ext":"m4a"}]}"#;
        fs::write(&file, dual).unwrap();
        let result = Command::new("yt-dlp")
            .args([
                "--ignore-config",
                "--no-cache-dir",
                "--simulate",
                "--load-info-json",
            ])
            .arg(&file)
            .arg("-f")
            .arg(format_for("pt", AUDIO))
            .args(["--print", "format_id"])
            .output()
            .unwrap();
        assert!(result.status.success());
        assert_eq!(String::from_utf8_lossy(&result.stdout).trim(), "pt_br");
        fs::remove_file(file).unwrap();
    }
}
