use crate::json::Value;
use crate::terminal::{clean, icons, Theme};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Convert Unix epoch seconds to `(year, month, day, hour, minute, second)` in UTC.
fn utc_parts(ts: i64) -> (i64, u64, u64, u64, u64, u64) {
    let days = ts.div_euclid(86_400);
    let secs = ts.rem_euclid(86_400) as u64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = y + i64::from(m <= 2);
    (y, m, d, secs / 3600, (secs % 3600) / 60, secs % 60)
}

/// Convert a proleptic Gregorian calendar date at 12:00:00 UTC to Unix seconds.
pub fn utc_noon(year: i64, month: u64, day: u64) -> Option<u64> {
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400) as u64;
    let m = month;
    let doy = (153 * if m > 2 { m - 3 } else { m + 9 } + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe as i64 - 719_468;
    u64::try_from(days.checked_mul(86_400)?.checked_add(43_200)?).ok()
}

fn be_u32(bytes: &[u8], off: usize) -> Option<usize> {
    let chunk: [u8; 4] = bytes.get(off..off + 4)?.try_into().ok()?;
    Some(u32::from_be_bytes(chunk) as usize)
}

/// Parse UTC offset in seconds for `ts` from a TZif v1/v2/v3 file.
fn tzif_offset(data: &[u8], ts: i64) -> Option<i64> {
    if data.len() < 44 || &data[..4] != b"TZif" {
        return None;
    }
    let version = data[4];
    let header_len: usize = 44;
    let (hdr, time_size) = if matches!(version, b'2' | b'3') {
        let isut = be_u32(data, 20)?;
        let isstd = be_u32(data, 24)?;
        let leap = be_u32(data, 28)?;
        let timecnt = be_u32(data, 32)?;
        let typecnt = be_u32(data, 36)?;
        let charcnt = be_u32(data, 40)?;
        let v1_body = timecnt
            .checked_mul(5)?
            .checked_add(typecnt.checked_mul(6)?)?
            .checked_add(charcnt)?
            .checked_add(leap.checked_mul(8)?)?
            .checked_add(isstd)?
            .checked_add(isut)?;
        (header_len.checked_add(v1_body)?, 8usize)
    } else {
        (0usize, 4usize)
    };
    if data.get(hdr..hdr + 4)? != b"TZif" {
        return None;
    }
    let timecnt = be_u32(data, hdr + 32)?;
    let typecnt = be_u32(data, hdr + 36)?;
    if typecnt == 0 {
        return None;
    }
    let trans_off = hdr + header_len;
    let types_idx_off = trans_off.checked_add(timecnt.checked_mul(time_size)?)?;
    let ttinfo_off = types_idx_off.checked_add(timecnt)?;
    if data.len() < ttinfo_off.checked_add(typecnt.checked_mul(6)?)? {
        return None;
    }
    let mut chosen = 0usize;
    if timecnt > 0 {
        let read_time = |i: usize| -> i64 {
            let off = trans_off + i * time_size;
            if time_size == 8 {
                i64::from_be_bytes(data[off..off + 8].try_into().unwrap())
            } else {
                i32::from_be_bytes(data[off..off + 4].try_into().unwrap()) as i64
            }
        };
        let mut lo = 0usize;
        let mut hi = timecnt;
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if read_time(mid) <= ts {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        if lo > 0 {
            chosen = data[types_idx_off + lo - 1] as usize;
        }
    }
    if chosen >= typecnt {
        chosen = 0;
    }
    let off = ttinfo_off + chosen * 6;
    let utoff = i32::from_be_bytes(data[off..off + 4].try_into().ok()?);
    Some(utoff as i64)
}

fn local_offset(ts: i64) -> i64 {
    static LOCALTIME: OnceLock<Vec<u8>> = OnceLock::new();
    let tz = env::var_os("TZ");
    if let Some(tz_val) = tz {
        let s = tz_val.to_string_lossy();
        if s == "UTC" || s == "GMT" || s == "UTC0" || s == "Z" {
            return 0;
        }
        let path = s.strip_prefix(':').unwrap_or(&s);
        let p = Path::new(path);
        let candidate = if p.is_absolute() {
            p.to_path_buf()
        } else {
            Path::new("/usr/share/zoneinfo").join(path)
        };
        if let Ok(bytes) = fs::read(candidate) {
            return tzif_offset(&bytes, ts).unwrap_or(0);
        }
    }
    let bytes = LOCALTIME.get_or_init(|| fs::read("/etc/localtime").unwrap_or_default());
    tzif_offset(bytes, ts).unwrap_or(0)
}

pub fn local_parts(ts: u64) -> (i64, u64, u64, u64, u64, u64) {
    let ts_i = ts as i64;
    let offset = local_offset(ts_i);
    utc_parts(ts_i.saturating_add(offset))
}

pub fn timestamp() -> String {
    let (y, m, d, hh, mm, ss) = local_parts(now());
    format!("{d:02}/{m:02}/{y:04} {hh:02}:{mm:02}:{ss:02}")
}

pub fn load(path: &Path) -> Value {
    fs::read(path)
        .ok()
        .and_then(|bytes| Value::parse(&bytes).ok())
        .unwrap_or_default()
}

pub fn unique() -> String {
    static ID: AtomicUsize = AtomicUsize::new(0);
    format!(
        "{}-{}-{}",
        std::process::id(),
        now(),
        ID.fetch_add(1, Ordering::Relaxed)
    )
}

pub fn atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_file_name(format!(".omayt-{}", unique()));
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = file.write_all(bytes).and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

pub fn save(path: &Path, value: &Value) -> io::Result<()> {
    use std::fmt::Write as _;
    let hint = match value {
        Value::Array(items) => items.len().saturating_mul(256).max(64),
        Value::Object(fields) => fields.len().saturating_mul(256).max(64),
        _ => 64,
    };
    let mut buf = String::with_capacity(hint);
    let _ = writeln!(buf, "{value}");
    atomic(path, buf.as_bytes())
}

fn path_var(var: &str, default: PathBuf) -> PathBuf {
    env::var_os(var)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or(default)
}

// Preview subprocesses need to find the same cache even on a read-only home.
fn writable(path: &Path, section: &str) -> io::Result<PathBuf> {
    let test = path.join(format!(".write-{}", unique()));
    let can_write = fs::create_dir_all(path)
        .and_then(|_| OpenOptions::new().write(true).create_new(true).open(&test))
        .and_then(|_| fs::remove_file(&test));
    if can_write.is_ok() {
        return Ok(path.to_path_buf());
    }
    let uid = fs::metadata("/proc/self")?.uid();
    let root = env::temp_dir().join(format!("omayt-rust-{uid}"));
    for dir in [&root, &root.join(section)] {
        match fs::DirBuilder::new().mode(0o700).create(dir) {
            Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
            _ => {}
        }
        let meta = dir.symlink_metadata()?;
        if !meta.is_dir() || meta.uid() != uid || meta.mode() & 0o077 != 0 {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    Ok(root.join(section))
}

pub fn language(s: &str) -> Option<&'static str> {
    match s
        .trim()
        .split(['_', '-', '.', '@'])
        .next()?
        .to_ascii_lowercase()
        .as_str()
    {
        "en" => Some("en"),
        "fr" => Some("fr"),
        "pt" => Some("pt"),
        _ => None,
    }
}

fn lang_env(var: &str) -> Option<&'static str> {
    language(&env::var(var).ok()?)
}

fn detect_language(base: &Path, settings: &Value) -> (&'static str, &'static str) {
    if let Some(lang) = lang_env("OMAYT_LANG") {
        return (lang, "env");
    }
    if let Some(lang) = language(settings["lang"].text()) {
        return (lang, "settings");
    }
    let lang_file = path_var("OMARCHY_LANGUAGE_FILE", base.join("omarchy/language"));
    let raw = fs::read_to_string(lang_file).unwrap_or_default();
    if let Some(first) = raw.lines().next().filter(|s| !s.trim().is_empty()) {
        return (language(first).unwrap_or("en"), "omarchy");
    }
    let uwsm = fs::read_to_string(base.join("uwsm/env.d/50-omarchy-language")).unwrap_or_default();
    for line in uwsm.lines() {
        if let Some(raw) = line.trim().strip_prefix("export LANG=") {
            let lang = raw.trim().trim_matches(['"', '\'']);
            if !lang.is_empty() {
                return (language(lang).unwrap_or("en"), "omarchy");
            }
        }
    }
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(lang_env)
        .map_or(("en", "default"), |lang| (lang, "locale"))
}

#[derive(Clone)]
pub struct App {
    pub cache: PathBuf,
    pub config: PathBuf,
    pub downloads: PathBuf,
    pub lang: &'static str,
    pub lang_source: &'static str,
    pub streams: crate::player::streams::Streams,
    pub theme: Theme,
    global_config: PathBuf,
}

impl App {
    pub fn new() -> Self {
        let home = path_var("HOME", PathBuf::from("."));
        let base = path_var("XDG_CONFIG_HOME", home.join(".config"));
        let state = path_var("XDG_STATE_HOME", home.join(".local/state"));
        let settings = load(&base.join("omayt/settings.json"));
        let (lang, lang_source) = detect_language(&base, &settings);
        let mut theme = Theme::load(&state.join("omarchy/current"));
        theme.icons = icons::from_id(settings["icons"].text());
        let downloads = path_var("OMAYT_DOWNLOAD_DIR", home.join("Videos/omayt"));
        let downloads = match downloads.strip_prefix("~") {
            Ok(suffix) => home.join(suffix),
            Err(_) => downloads,
        };
        Self {
            cache: path_var("XDG_CACHE_HOME", home.join(".cache")).join("omayt"),
            config: base.join("omayt"),
            downloads,
            lang,
            lang_source,
            global_config: base,
            streams: Default::default(),
            theme,
        }
    }

    pub fn init(&mut self) -> io::Result<()> {
        self.config = writable(&self.config, "config")?;
        self.cache = writable(&self.cache, "cache")?;
        for dir in [
            &self.cache.join("thumbs_hd"),
            &self.cache.join("library_covers"),
        ] {
            fs::create_dir_all(dir)?;
        }
        if !self.config.join("watch_history.json").exists() {
            self.import_history()?;
        }
        Ok(())
    }

    pub fn tr<'a>(&self, en: &'a str, fr: &'a str, pt: &'a str) -> &'a str {
        match self.lang {
            "pt" => pt,
            "fr" => fr,
            _ => en,
        }
    }

    fn set_preference(&self, key: &str, value: &str) -> io::Result<()> {
        let path = self.config.join("settings.json");
        let mut settings = match fs::read(&path) {
            Ok(bytes) if !bytes.iter().all(u8::is_ascii_whitespace) => match Value::parse(&bytes) {
                Ok(parsed @ Value::Object(_)) => parsed,
                _ => {
                    let _ = atomic(&self.config.join("settings.json.bak"), &bytes);
                    Value::object()
                }
            },
            _ => Value::object(),
        };
        settings.set(key, value);
        save(&path, &settings)
    }

    pub fn toggle_icons(&mut self) -> io::Result<()> {
        let next = self.theme.icons.next();
        self.set_preference("icons", next.id)?;
        self.theme.icons = next;
        Ok(())
    }

    pub fn set_language(&mut self, lang: &'static str) -> io::Result<()> {
        self.set_preference("lang", lang)?;
        (self.lang, self.lang_source) =
            lang_env("OMAYT_LANG").map_or((lang, "settings"), |value| (value, "env"));
        Ok(())
    }

    fn import_history(&self) -> io::Result<()> {
        let path = self.cache.with_file_name("ytfzf").join("watch_hist");
        let Ok(text) = fs::read_to_string(path) else {
            return Ok(());
        };
        let mut videos = Vec::new();
        for group in Value::sequence(&text).unwrap_or_default() {
            for item in group.list() {
                let id = item["ID"].text();
                if !crate::youtube::valid_id(id) {
                    continue;
                }
                let mut v = item.clone();
                v.set("id", id);
                v.set("url", crate::youtube::watch_url(id));
                v.set("watched_at", item["viewed"].clone());
                videos.push(v);
            }
        }
        if videos.is_empty() {
            return Ok(());
        }
        videos.reverse();
        videos.truncate(100);
        save(
            &self.config.join("watch_history.json"),
            &Value::Array(videos),
        )
    }

    pub fn record(&self, video: &Value) -> io::Result<()> {
        let path = self.config.join("watch_history.json");
        let mut list = load(&path).into_list();
        list.retain(|v| v["id"] != video["id"]);
        let mut entry = video.clone();
        entry.set("watched_at", timestamp());
        list.insert(0, entry);
        list.truncate(100);
        save(&path, &Value::Array(list))
    }

    pub fn record_query(&self, query: &str) -> io::Result<()> {
        let path = self.config.join("search_history.json");
        let mut list = load(&path).into_list();
        let lower = query.to_lowercase();
        list.retain(|v| v.text().to_lowercase() != lower);
        list.insert(0, query.into());
        list.truncate(50);
        save(&path, &Value::Array(list))
    }

    pub fn fix(&self) -> io::Result<()> {
        let base = &self.global_config;
        let yt = base.join("yt-dlp/config");
        upgrade_or_append(
            &yt,
            "-tv_samsung",
            "player_client=default,-tv_samsung",
            "player_client=tv_downgraded,default,-tv_samsung",
            "--extractor-args \"youtube:player_client=tv_downgraded,default,-tv_samsung\"",
        )?;
        append_missing(&yt, "vcodec:h264", "-S \"vcodec:h264\"")?;
        append_missing(
            &base.join("mpv/mpv.conf"),
            "hwdec=",
            "hwdec=vaapi,vaapi-copy",
        )
    }

    pub fn clear_cache(&mut self) -> io::Result<()> {
        self.streams = Default::default();
        for sub in ["thumbs_hd", "library_covers"] {
            let dir = self.cache.join(sub);
            if dir.is_symlink() || !dir.is_dir() {
                continue;
            }
            for entry in fs::read_dir(dir)? {
                let p = entry?.path();
                if p.extension()
                    .is_some_and(|ext| ext == "jpg" || ext == "sixel")
                {
                    fs::remove_file(p)?;
                }
            }
        }
        for file in [
            "rust_library_meta.json",
            "stream_url_cache.json",
            "search_cache.json",
            "channel_cache.json",
            "videos_db.json",
        ] {
            let path = self.cache.join(file);
            if path.is_file() {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }

    pub fn message(&self, msg: &str) {
        eprintln!("{}omayt\x1b[0m  {}", self.theme.fg("accent"), clean(msg));
    }
}

fn upgrade_or_append(
    path: &Path,
    key: &str,
    legacy: &str,
    modern: &str,
    line: &str,
) -> io::Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let original = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    if original.contains(legacy) && !original.contains(modern) {
        return atomic(path, original.replace(legacy, modern).as_bytes());
    }
    if original.contains(key) {
        return Ok(());
    }
    let mut f = OpenOptions::new().append(true).create(true).open(path)?;
    if !original.is_empty() && !original.ends_with('\n') {
        writeln!(f)?;
    }
    writeln!(f, "{line}")
}

fn append_missing(path: &Path, key: &str, line: &str) -> io::Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let original = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    if original.contains(key) {
        return Ok(());
    }
    let mut f = OpenOptions::new().append(true).create(true).open(path)?;
    if !original.is_empty() && !original.ends_with('\n') {
        writeln!(f)?;
    }
    writeln!(f, "{line}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_date_round_trip() {
        let noon = utc_noon(2024, 2, 29).unwrap();
        assert_eq!(utc_parts(noon as i64), (2024, 2, 29, 12, 0, 0));
        let epoch = utc_noon(1970, 1, 1).unwrap();
        assert_eq!(epoch, 43_200);
        assert_eq!(utc_parts(0), (1970, 1, 1, 0, 0, 0));
        assert!(utc_noon(2024, 0, 1).is_none());
        assert!(utc_noon(2024, 13, 1).is_none());
    }

    #[test]
    fn timestamp_has_expected_shape() {
        let s = timestamp();
        assert_eq!(s.len(), 19);
        assert_eq!(&s[2..3], "/");
        assert_eq!(&s[5..6], "/");
        assert_eq!(&s[10..11], " ");
        assert_eq!(&s[13..14], ":");
        assert_eq!(&s[16..17], ":");
    }
}
