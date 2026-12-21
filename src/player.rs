use crate::audio::{self, End};
use crate::config::{load, now, save, App};
use crate::json::Value;
use crate::terminal::{check, clean, RESET};
use crate::youtube::{self, valid_id, watch_url};
use std::env;
use std::io::{self, Write};
use std::process::Command;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub(crate) mod streams;

pub const AUDIO: &str = "bestaudio/best";
pub const VIDEO: &str =
    "bestvideo[height<=?1080][vcodec!^=av01]+bestaudio/best[vcodec!^=av01]/best";
const EXTRACTOR: &str = "youtube:player_client=default,-tv_samsung";
static PREFETCH: Mutex<()> = Mutex::new(());
static CACHE_LOCK: Mutex<()> = Mutex::new(());

pub fn format_for(lang: &str, fmt: &str) -> String {
    if lang != "pt" {
        return fmt.to_string();
    }
    let mut list = Vec::new();
    for part in fmt.split('/') {
        if part.contains("bestaudio") {
            list.push(part.replace("bestaudio", "bestaudio[language^=pt]"));
        } else if part.starts_with("best[") || part == "best" {
            list.push(part.replacen("best", "best[language^=pt]", 1));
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
        if !args.iter().any(|s| s.starts_with("--extractor-args")) {
            cmd.args(["--extractor-args", EXTRACTOR]);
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
    url.split_once('?')?
        .1
        .split('&')
        .find_map(|s| s.strip_prefix("expire=")?.parse().ok())
}

fn direct_url(s: &str) -> bool {
    s.starts_with("https://") || s.starts_with("http://")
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

fn resolve_uncached(app: &App, url: &str, audio: bool, key: &str) -> Option<Value> {
    let path = app.cache.join("stream_url_cache.json");
    {
        let cached = load(&path);
        let stream = &cached[key];
        if stream["v"].num() == 2
            && stream["expires_at"].num() > now() + 120
            && direct_url(stream[if audio { "audio_url" } else { "video_url" }].text())
        {
            return Some(stream.clone());
        }
    }
    let fmt = format_for(app.lang, if audio { AUDIO } else { VIDEO });
    let info = youtube::info(app, url, Some(&fmt)).ok()?;
    let (mut video, mut sound) = ("", "");
    let mut headers = &info["http_headers"];
    for f in info["requested_formats"].list() {
        if !direct_url(f["url"].text()) {
            continue;
        }
        if !matches!(f["vcodec"].text(), "" | "none") {
            video = f["url"].text();
            headers = &f["http_headers"];
        } else {
            sound = f["url"].text();
            if video.is_empty() {
                headers = &f["http_headers"];
            }
        }
    }
    if audio {
        if sound.is_empty() {
            sound = if video.is_empty() {
                info["url"].text()
            } else {
                video
            };
        }
        if !direct_url(sound) {
            return None;
        }
        video = "";
    } else {
        if video.is_empty() {
            video = info["url"].text();
        }
        if !direct_url(video) {
            return None;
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
    let entry = obj!("v" => 2u64, "video_url" => video, "audio_url" => sound,
        "http_headers" => obj!("User-Agent" => headers["User-Agent"].text()),
        "available_at" => available(&info, false), "expires_at" => expires, "cached_at" => now());
    if expires > now() + 120 {
        let _lock = CACHE_LOCK.lock().ok()?;
        let mut db = load(&path);
        if let Value::Object(map) = &mut db {
            map.retain(|_, item| item["expires_at"].num() > now());
            if map.len() >= 100 {
                map.pop_first();
            }
        }
        db.set(key, entry.clone());
        let _ = save(&path, &db);
    }
    Some(entry)
}

fn remote_cmd(app: &App, url: &str, audio: bool, title: &str, stream: Option<&Value>) -> Command {
    let mut cmd = Command::new("mpv");
    cmd.args(["--cache=yes", "--demuxer-readahead-secs=3", "--demuxer-cache-wait=no",
        "--stream-lavf-o=reconnect=1,reconnect_streamed=1,reconnect_on_http_error=4xx,reconnect_delay_max=5"])
        .arg(format!("--force-media-title={}", clean(title)))
        .arg(if audio { "--no-video" } else { "--hwdec=vaapi,vaapi-copy" });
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
        cmd.arg(format!(
            "--ytdl-raw-options-append=extractor-args={EXTRACTOR}"
        ))
        .arg("--ytdl-raw-options-append=force-ipv4=")
        .arg(format!(
            "--ytdl-format={}",
            format_for(app.lang, if audio { AUDIO } else { VIDEO })
        ));
        cmd.args(["--ytdl=yes", url]);
    }
    cmd
}

pub fn remote(app: &App, video: &Value, audio: bool, next: Option<&Value>) -> io::Result<()> {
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
    let stream = resolve(app, &url, audio);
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
    let play = |cmd: &mut Command| {
        if audio {
            audio::play(app, cmd, video, None).map(|_| ())
        } else {
            check(cmd)
        }
    };
    if let Err(e) = play(&mut cmd) {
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
        play(&mut remote_cmd(app, &url, audio, title, None))?;
    }
    Ok(())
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
        assert_eq!(
            format_for("pt", AUDIO),
            "bestaudio[language^=pt]/best[language^=pt]/bestaudio/best"
        );
        assert_eq!(format_for("en", VIDEO), VIDEO);
        assert_eq!(format_for("fr", AUDIO), AUDIO);
        assert!(format_for("pt", VIDEO).ends_with(VIDEO));
    }
    #[test]
    fn stream_expiry() {
        assert_eq!(expiry("https://example.org/file?expire=100&x=y"), Some(100));
        assert_eq!(expiry("https://example.org/"), None);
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
            ("pt", "fr", "en"),
            ("en", "pt-BR", "en"),
            ("fr", "pt", "en"),
        ] {
            let sample = r#"{"id":"12345678901","title":"Sample","webpage_url":"https://example.org/audio","extractor":"generic","extractor_key":"Generic","formats":[{"format_id":"a","url":"https://example.org/a.m4a","vcodec":"none","acodec":"aac","abr":128,"language":"LANG","ext":"m4a"},{"format_id":"b","url":"https://example.org/b.m4a","vcodec":"none","acodec":"aac","abr":160,"language":"en","ext":"m4a"}]}"#;
            fs::write(&file, sample.replace("LANG", available)).unwrap();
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
        fs::remove_file(file).unwrap();
    }
}
