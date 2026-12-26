use crate::config::{load, now, save, timestamp, App};
use crate::innertube;
use crate::json::Value;
use crate::player::{extractor_args, js_runtimes};
use crate::terminal::clean;
use std::collections::HashSet;
use std::io;
use std::process::Command;

pub const PAGE: usize = 30;
const SEARCH_CACHE_TTL: u64 = 300;
const SEARCH_CACHE_MAX: usize = 20;
const CHANNEL_CACHE_MAX: usize = 200;
const VIDEOS_DB_MAX: usize = 2000;
pub const FILTERS: [&str; 10] = [
    "all", "today", "week", "month", "year", "views", "short", "medium", "long", "live",
];
const SP: [&str; 10] = [
    "",
    "EgIIAg%3D%3D",
    "EgIIAw%3D%3D",
    "EgIIBA%3D%3D",
    "EgIIBQ%3D%3D",
    "CAMSAhAB",
    "EgIYBA%3D%3D",
    "EgIYBQ%3D%3D",
    "EgIYAg%3D%3D",
    "EgJAAQ%3D%3D",
];

pub fn try_filter_index(s: &str) -> Option<usize> {
    FILTERS
        .iter()
        .position(|v| v.eq_ignore_ascii_case(s.trim()))
}

pub fn filter_index(s: &str) -> usize {
    try_filter_index(s).unwrap_or(0)
}

pub fn labels(app: &App) -> [&'static str; 10] {
    match app.lang {
        "pt" => [
            "Relevância (padrão)",
            "Hoje",
            "Esta semana",
            "Este mês",
            "Este ano",
            "Mais vistos",
            "Curtos (< 3 min)",
            "Médios (3–20 min)",
            "Longos (> 20 min)",
            "Ao vivo",
        ],
        "fr" => [
            "Pertinence (défaut)",
            "Aujourd’hui",
            "Cette semaine",
            "Ce mois-ci",
            "Cette année",
            "Les plus vues",
            "Courtes (< 3 min)",
            "Moyennes (3–20 min)",
            "Longues (> 20 min)",
            "En direct",
        ],
        _ => [
            "Relevance (Default)",
            "Today",
            "This week",
            "This month",
            "This year",
            "Most viewed",
            "Short (< 3 min)",
            "Medium (3–20 min)",
            "Long (> 20 min)",
            "Live",
        ],
    }
}

fn id_chars(s: &str) -> bool {
    s.bytes()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}

pub fn valid_id(s: &str) -> bool {
    s.len() == 11 && id_chars(s)
}

pub fn valid_channel_id(s: &str) -> bool {
    s.len() == 24 && s.starts_with("UC") && id_chars(s)
}

pub fn watch_url(id: &str) -> String {
    format!("https://www.youtube.com/watch?v={id}")
}

pub fn youtube_url(s: &str) -> bool {
    let Some((scheme, rest)) = s.split_once("://") else {
        return false;
    };
    let host = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(scheme, "http" | "https")
        && host
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-'))
        && (host == "youtube.com" || host.ends_with(".youtube.com") || host == "youtu.be")
}

pub fn extract_id(raw: &str) -> Option<&str> {
    let raw = raw.trim();
    if valid_id(raw) {
        return Some(raw);
    }
    let s = raw.split_once("://").map_or(raw, |(_, tail)| tail);
    let (host, path) = s.split_once('/')?;
    let id = if host == "youtu.be" {
        path.split(['?', '&', '#', '/']).next()?
    } else if host == "youtube.com" || host.ends_with(".youtube.com") {
        if let Some(query) = path.strip_prefix("watch?") {
            query.split(['&', '#']).find_map(|p| p.strip_prefix("v="))?
        } else {
            let (prefix, tail) = path.split_once('/')?;
            if !matches!(prefix, "live" | "shorts" | "embed") {
                return None;
            }
            tail.split(['?', '&', '#', '/']).next()?
        }
    } else {
        return None;
    };
    valid_id(id).then_some(id)
}

fn percent_decode(raw: &str, plus_as_space: bool) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            ) {
                out.push(((hi << 4) | lo) as u8);
                i += 3;
                continue;
            }
        } else if plus_as_space && bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_channel_tail(tail: &str) -> String {
    let tail = tail.trim().trim_matches('/');
    if matches!(
        tail,
        "" | "videos" | "streams" | "shorts" | "featured" | "playlists" | "community" | "releases"
    ) {
        return String::new();
    }
    if let Some(qs) = tail.strip_prefix("search?") {
        for pair in qs.split(['&', '#']) {
            if let Some(q) = pair
                .strip_prefix("query=")
                .or_else(|| pair.strip_prefix("q="))
            {
                return percent_decode(q.trim(), true).trim().to_string();
            }
        }
        return String::new();
    }
    let clean_tail = tail.split(['?', '#']).next().unwrap_or(tail).trim();
    percent_decode(clean_tail, false).trim().to_string()
}

fn parse_channel_url_path(path: &str) -> Option<(String, String)> {
    let path = path.trim_start_matches('/');
    if path.starts_with('@') {
        let (handle_part, rest) = path.split_once('/').unwrap_or((path, ""));
        let handle = percent_decode(
            handle_part.split(['?', '#']).next().unwrap_or(handle_part),
            false,
        );
        if handle.len() >= 2 {
            return Some((handle, parse_channel_tail(rest)));
        }
        return None;
    }
    if let Some(after) = path.strip_prefix("channel/") {
        let (cid_part, rest) = after.split_once('/').unwrap_or((after, ""));
        let cid = cid_part.split(['?', '#']).next().unwrap_or(cid_part);
        if valid_channel_id(cid) {
            return Some((cid.to_string(), parse_channel_tail(rest)));
        }
        return None;
    }
    for prefix in ["c/", "user/"] {
        if let Some(after) = path.strip_prefix(prefix) {
            let (name_part, rest) = after.split_once('/').unwrap_or((after, ""));
            let name = percent_decode(
                name_part.split(['?', '#']).next().unwrap_or(name_part),
                false,
            );
            if !name.is_empty() {
                return Some((format!("{prefix}{name}"), parse_channel_tail(rest)));
            }
        }
    }
    None
}

fn is_ordinary_slash_term(raw_left: &str, left: &str, right: &str) -> bool {
    if right.is_empty() || left.starts_with('@') || valid_channel_id(left) {
        return false;
    }
    if raw_left.ends_with(char::is_whitespace) {
        return true;
    }
    if (left.ends_with(|c: char| c.is_ascii_digit())
        && right.starts_with(|c: char| c.is_ascii_digit()))
        || right.chars().all(|c| c.is_ascii_digit())
    {
        return true;
    }
    if left.chars().count() <= 2 {
        return true;
    }
    let first_right = right.split_whitespace().next().unwrap_or(right);
    let pair = format!(
        "{}/{}",
        left.to_ascii_lowercase(),
        first_right.to_ascii_lowercase()
    );
    matches!(
        pair.as_str(),
        "tcp/ip" | "udp/ip" | "gnu/linux" | "ssl/tls" | "http/2" | "http/3" | "km/h"
    )
}

pub fn channel_query(q: &str) -> Option<(String, String)> {
    let q = q.trim();
    if q.is_empty() {
        return None;
    }
    // Support full YouTube channel URLs while rejecting video/playlist URLs.
    if let Some((scheme, rest)) = q.split_once("://") {
        if !matches!(scheme, "http" | "https") {
            return None;
        }
        let (host, path) = rest.split_once('/')?;
        let host_lower = host.to_ascii_lowercase();
        if host_lower == "youtube.com" || host_lower.ends_with(".youtube.com") {
            return parse_channel_url_path(path);
        }
        return None;
    }
    for host_prefix in ["www.youtube.com/", "youtube.com/", "m.youtube.com/"] {
        if q.len() > host_prefix.len() && q[..host_prefix.len()].eq_ignore_ascii_case(host_prefix) {
            return parse_channel_url_path(&q[host_prefix.len()..]);
        }
    }
    if let Some(after) = q.strip_prefix("channel/") {
        let (cid, rest) = after.split_once('/').unwrap_or((after, ""));
        if valid_channel_id(cid.trim()) {
            return Some((cid.trim().to_string(), rest.trim().to_string()));
        }
    }
    for prefix in ["c/", "user/"] {
        if let Some(after) = q.strip_prefix(prefix) {
            if let Some((name, term)) = after.split_once('/') {
                if !name.trim().is_empty() {
                    let spec_len = prefix.len() + name.len();
                    return Some((q[..spec_len].trim().to_string(), term.trim().to_string()));
                }
            }
        }
    }
    if let Some((raw_left, raw_right)) = q.split_once('/') {
        let channel = raw_left.trim();
        let term = raw_right.trim();
        if channel.starts_with("www.")
            || channel.ends_with("youtube.com")
            || channel == "youtu.be"
            || channel.is_empty()
            || is_ordinary_slash_term(raw_left, channel, term)
        {
            return None;
        }
        return Some((channel.to_string(), term.to_string()));
    }
    // Direct @handle or 24-char UC channel ID without trailing slash.
    if q.starts_with('@')
        && q.len() >= 2
        && !q.chars().any(char::is_whitespace)
        && !q[1..].contains('@')
    {
        return Some((q.to_string(), String::new()));
    }
    if valid_channel_id(q) {
        return Some((q.to_string(), String::new()));
    }
    None
}

fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b' ' => out.push('+'),
            b'-' | b'_' | b'.' | b'~' | b'@' => out.push(b as char),
            _ if b.is_ascii_alphanumeric() => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn duration(sec: u64) -> String {
    if sec >= 3600 {
        format!("{}:{:02}:{:02}", sec / 3600, sec / 60 % 60, sec % 60)
    } else {
        format!("{:02}:{:02}", sec / 60, sec % 60)
    }
}

fn seconds(s: &str) -> u64 {
    s.split(':')
        .try_fold(0u64, |n, part| {
            n.checked_mul(60)?.checked_add(part.parse().ok()?)
        })
        .unwrap_or(0)
}

pub fn display_duration(app: &App, v: &Value) -> String {
    let sec = v["duration_raw"].num();
    if sec > 0 {
        return duration(sec);
    }
    match v["duration"].text() {
        "" | "LIVE" | "DIRECT" | "EN DIRECT" | "AO VIVO" => {
            app.tr("LIVE", "DIRECT", "AO VIVO").into()
        }
        s => clean(s),
    }
}

pub fn views(v: &Value) -> String {
    let n = v.num();
    for (base, suffix) in [(1_000_000_000, "B"), (1_000_000, "M"), (1_000, "K")] {
        if n >= base {
            return format!("{:.1}{suffix}", n as f64 / base as f64);
        }
    }
    if v.text().is_empty() {
        "—".into()
    } else {
        clean(v.text())
    }
}

pub fn yt(app: &App) -> Command {
    let mut cmd = Command::new("yt-dlp");
    let language = app.tr(
        "en-US,en;q=0.9",
        "fr-FR,fr;q=0.9,en;q=0.4",
        "pt-BR,pt;q=0.9,en;q=0.4",
    );
    for rt in js_runtimes() {
        cmd.args(["--js-runtimes", rt]);
    }
    cmd.args(["--force-ipv4", "--no-warnings", "--extractor-args"])
        .arg(extractor_args(app.lang))
        .arg("--add-headers")
        .arg(format!("Accept-Language:{language}"));
    cmd
}

fn extract(cmd: &mut Command, target: &str) -> io::Result<Value> {
    cmd.args(["--dump-single-json", "--", target]);
    let out = cmd
        .output()
        .map_err(|e| io::Error::new(e.kind(), format!("yt-dlp · {e}")))?;
    if !out.status.success() && out.stdout.is_empty() {
        return Err(io::Error::other(format!(
            "yt-dlp · {}",
            clean(&String::from_utf8_lossy(&out.stderr))
        )));
    }
    if let Ok(v) = Value::parse(&out.stdout) {
        return Ok(v);
    }
    let entries = Value::sequence(&String::from_utf8_lossy(&out.stdout))?;
    Ok(obj!("entries" => Value::Array(entries)))
}

pub fn info(app: &App, url: &str, format: Option<&str>) -> io::Result<Value> {
    let mut cmd = yt(app);
    cmd.args(["--no-playlist", "--skip-download", "-S", "vcodec:h264"]);
    if let Some(fmt) = format {
        cmd.args(["-f", fmt]);
    }
    extract(&mut cmd, url)
}

fn flat(app: &App, target: &str, start: usize, end: usize) -> io::Result<Value> {
    let mut cmd = yt(app);
    cmd.args([
        "--flat-playlist",
        "--socket-timeout",
        "10",
        "--extractor-args",
        "youtubetab:approximate_date",
    ]);
    if start > 1 {
        cmd.args(["--playlist-items", &format!("{start}:{end}")]);
    } else {
        cmd.args(["--playlist-end", &end.to_string()]);
    }
    extract(&mut cmd, target)
}

fn region(app: &App) -> String {
    format!("hl={}&gl={}", app.lang, app.tr("US", "FR", "BR"))
}

fn results_url(app: &App, q: &str, sp: &str) -> String {
    format!(
        "https://www.youtube.com/results?search_query={}&sp={sp}&{}",
        encode(q),
        region(app)
    )
}

fn fold_char(ch: char, out: &mut String) {
    for c in ch.to_lowercase() {
        match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => out.push('a'),
            'é' | 'è' | 'ê' | 'ë' => out.push('e'),
            'í' | 'ì' | 'î' | 'ï' => out.push('i'),
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' => out.push('o'),
            'ú' | 'ù' | 'û' | 'ü' => out.push('u'),
            'ç' => out.push('c'),
            'ñ' => out.push('n'),
            'ý' | 'ÿ' => out.push('y'),
            'æ' => out.push_str("ae"),
            'œ' => out.push_str("oe"),
            '\u{300}'..='\u{36f}' => {}
            _ if c.is_alphanumeric() => out.push(c),
            _ => {}
        }
    }
}

fn fold_alnum(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        fold_char(ch, &mut out);
    }
    out
}

fn pick_channel(app: &App, entries: &[Value], needle: &str) -> io::Result<(String, String)> {
    let needle = fold_alnum(needle);
    let best = entries
        .iter()
        .enumerate()
        .filter(|(_, v)| v.first(&["channel_id", "id"]).starts_with("UC"))
        .min_by_key(|(idx, v)| {
            let name = fold_alnum(v.first(&["channel", "title", "uploader"]));
            let raw_handle = v["uploader_id"].text();
            let handle = if raw_handle.starts_with('@') || !raw_handle.contains('/') {
                fold_alnum(raw_handle.trim_start_matches('@'))
            } else {
                String::new()
            };
            let tier = if !needle.is_empty() && (name == needle || handle == needle) {
                0usize
            } else if !needle.is_empty()
                && (name.starts_with(&needle) || handle.starts_with(&needle))
            {
                1
            } else if !needle.is_empty() && (name.contains(&needle) || handle.contains(&needle)) {
                2
            } else {
                3
            };
            let unverified = usize::from(!v["verified"].yes());
            (tier, unverified, *idx)
        })
        .map(|(_, v)| v)
        .ok_or_else(|| {
            io::Error::other(app.tr(
                "Channel not found",
                "Chaîne introuvable",
                "Canal não encontrado",
            ))
        })?;
    Ok((
        best.first(&["channel_id", "id"]).into(),
        best.first(&["channel", "title", "uploader"]).into(),
    ))
}

pub fn cache_channel(app: &App, spec: &str, id: &str, title: &str) {
    if !valid_channel_id(id) || spec.trim().is_empty() {
        return;
    }
    let path = app.cache.join("channel_cache.json");
    let mut cache = load(&path);
    let key = spec.trim().to_lowercase();
    if let Value::Object(map) = &mut cache {
        while map.len() >= CHANNEL_CACHE_MAX {
            map.pop_first();
        }
    }
    cache.set(
        &key,
        obj!(
            "id" => id,
            "title" => if title.is_empty() { spec } else { title },
            "url" => format!("https://www.youtube.com/channel/{id}"),
        ),
    );
    let _ = save(&path, &cache);
}

fn channel(app: &App, spec: &str) -> io::Result<(Value, bool)> {
    let path = app.cache.join("channel_cache.json");
    let mut cache = load(&path);
    let key = spec.to_lowercase();
    let cached = &cache[key.as_str()];
    if youtube_url(cached["url"].text()) {
        return Ok((cached.clone(), true));
    }
    let mut id = String::new();
    let mut title = spec.to_string();
    let mut used_innertube = true;
    if valid_channel_id(spec) {
        id = spec.to_string();
    } else if spec.starts_with('@') || spec.starts_with("c/") || spec.starts_with("user/") {
        match innertube::resolve_handle(app, spec) {
            Ok(Some((cid, ctitle))) => {
                id = cid;
                title = ctitle;
            }
            Ok(None) => {}
            Err(innertube::Error::Network(msg)) => return Err(io::Error::other(msg)),
            Err(innertube::Error::Api) => {
                used_innertube = false;
                let encoded = spec.split('/').map(encode).collect::<Vec<_>>().join("/");
                let target = format!("https://www.youtube.com/{encoded}/videos");
                if let Ok(root) = flat(app, &target, 1, 1) {
                    id = root["channel_id"].text().into();
                    if !root["channel"].text().is_empty() {
                        title = root["channel"].text().into();
                    }
                    if id.is_empty() && !root["entries"].list().is_empty() {
                        return Ok((
                            obj!("id" => "", "title" => title, "url" => target.trim_end_matches("/videos")),
                            false,
                        ));
                    }
                }
            }
        }
    }
    if id.is_empty() {
        let term = key
            .trim_start_matches('@')
            .trim_start_matches("c/")
            .trim_start_matches("user/");
        if used_innertube {
            match innertube::search_channels(app, term) {
                Ok(entries) => {
                    if let Ok(found) = pick_channel(app, &entries, term) {
                        (id, title) = found;
                    } else if !term.contains(char::is_whitespace) {
                        if let Ok(Some((cid, ctitle))) =
                            innertube::resolve_handle(app, &format!("@{term}"))
                        {
                            id = cid;
                            title = ctitle;
                        } else {
                            return Err(io::Error::other(app.tr(
                                "Channel not found",
                                "Chaîne introuvable",
                                "Canal não encontrado",
                            )));
                        }
                    } else {
                        return Err(io::Error::other(app.tr(
                            "Channel not found",
                            "Chaîne introuvable",
                            "Canal não encontrado",
                        )));
                    }
                }
                Err(innertube::Error::Network(msg)) => return Err(io::Error::other(msg)),
                Err(innertube::Error::Api) => {
                    used_innertube = false;
                    let root = flat(app, &results_url(app, term, "EgIQAg%3D%3D"), 1, 8)?;
                    (id, title) = pick_channel(app, root["entries"].list(), term)?;
                }
            }
        } else {
            let root = flat(app, &results_url(app, term, "EgIQAg%3D%3D"), 1, 8)?;
            (id, title) = pick_channel(app, root["entries"].list(), term)?;
        }
    }
    if !id_chars(&id) {
        return Err(io::Error::other("YouTube channel ID"));
    }
    let entry = obj!("id" => id.as_str(), "title" => title, "url" => format!("https://www.youtube.com/channel/{id}"));
    if let Value::Object(map) = &mut cache {
        while map.len() >= CHANNEL_CACHE_MAX {
            map.pop_first();
        }
    }
    cache.set(&key, entry.clone());
    save(&path, &cache)?;
    Ok((entry, used_innertube))
}

pub fn approx_age_secs(published_text: &str) -> Option<u64> {
    let lower = published_text.trim().to_lowercase();
    if lower.is_empty() {
        return None;
    }
    if lower.contains("agora")
        || lower.contains("just now")
        || lower.contains("instant")
        || lower.contains("hoje")
        || lower.contains("today")
        || lower.contains("aujourd")
    {
        return Some(60);
    }
    if lower.contains("ontem") || lower.contains("yesterday") || lower.contains("hier") {
        return Some(86_400);
    }
    let mut current_num: Option<u64> = None;
    for token in lower.split(|c: char| !c.is_alphanumeric()) {
        if token.is_empty() {
            continue;
        }
        if let Ok(n) = token.parse::<u64>() {
            current_num = Some(n);
            continue;
        }
        let n = match current_num {
            Some(v) => v,
            None if matches!(token, "um" | "uma" | "un" | "une" | "a" | "an") => {
                current_num = Some(1);
                continue;
            }
            None => continue,
        };
        let unit_secs = if token.starts_with("seg") || token.starts_with("sec") {
            1
        } else if token.starts_with("min") {
            60
        } else if token.starts_with("hora")
            || token.starts_with("hour")
            || token.starts_with("heure")
        {
            3600
        } else if token.starts_with("dia") || token.starts_with("day") || token.starts_with("jour")
        {
            86_400
        } else if token.starts_with("semana")
            || token.starts_with("week")
            || token.starts_with("semaine")
        {
            7 * 86_400
        } else if matches!(token, "mês" | "mes" | "meses" | "mois") || token.starts_with("month") {
            30 * 86_400
        } else if token.starts_with("ano")
            || token.starts_with("year")
            || matches!(
                token,
                "an" | "ans" | "année" | "années" | "annee" | "annees"
            )
        {
            365 * 86_400
        } else {
            continue;
        };
        return Some(n.saturating_mul(unit_secs));
    }
    None
}

fn keep_channel_video(v: &Value, filter: &str) -> bool {
    let d = v["duration_raw"].num();
    let status = v["live_status"].text();
    match filter {
        "short" => (1..180).contains(&d),
        "medium" => (180..=1200).contains(&d),
        "long" => d > 1200,
        "live" => status == "is_live" || (d == 0 && status != "is_upcoming"),
        "today" | "week" | "month" | "year" => {
            let max_secs = match filter {
                "today" => 86_400,
                "week" => 7 * 86_400,
                "month" => 31 * 86_400,
                _ => 365 * 86_400,
            };
            let ts = v["upload_ts"].num();
            if ts > 0 {
                return now().saturating_sub(ts) <= max_secs;
            }
            if let Some(age) = approx_age_secs(v["published_text"].text()) {
                return age <= max_secs;
            }
            true
        }
        _ => true,
    }
}

fn raw_item_passes_channel_filter(item: &Value, cid: &str, filter_name: &str) -> bool {
    let item_cid = item["channel_id"].text();
    if !cid.is_empty() && !item_cid.is_empty() && item_cid != cid {
        return false;
    }
    if matches!(filter_name, "all" | "views") {
        return true;
    }
    let sec = item["duration"]
        .num()
        .max(seconds(item.first(&["duration_string", "duration"])));
    let probe = obj!(
        "duration_raw" => if sec == 0 { Value::Null } else { Value::from(sec) },
        "live_status" => item["live_status"].text(),
        "upload_ts" => item["timestamp"].clone(),
        "published_text" => item["published_text"].text(),
    );
    keep_channel_video(&probe, filter_name)
}

fn normalize(
    app: &App,
    root: &Value,
    chan: &Value,
    query: &str,
    filter_name: &str,
    previous: &[Value],
) -> Vec<Value> {
    let mut seen: HashSet<String> = previous.iter().map(|v| v["id"].text().into()).collect();
    let mut fresh = Vec::new();
    let stamp = timestamp();
    let cid = chan["id"].text();
    let entries = if root["entries"] == Value::Null && root["_type"].text() != "playlist" {
        std::slice::from_ref(root)
    } else {
        root["entries"].list()
    };
    for item in entries {
        let id = item["id"].text();
        let item_cid = item["channel_id"].text();
        if !valid_id(id)
            || item["_type"].text() == "playlist"
            || (!cid.is_empty() && !item_cid.is_empty() && item_cid != cid)
            || !seen.insert(id.to_string())
        {
            continue;
        }
        let mut name = item.first(&["channel", "uploader"]);
        if name.is_empty() || name.starts_with('@') || valid_channel_id(name) {
            let ctitle = chan["title"].text();
            if name.is_empty()
                || (!ctitle.is_empty() && !ctitle.starts_with('@') && !valid_channel_id(ctitle))
            {
                name = ctitle;
            }
        }
        if name.is_empty() {
            name = "YouTube";
        }
        let sec = item["duration"]
            .num()
            .max(seconds(item.first(&["duration_string", "duration"])));
        let dur = if sec > 0 {
            duration(sec)
        } else {
            app.tr("LIVE", "DIRECT", "AO VIVO").to_string()
        };
        let views_str =
            if item["view_count"] == Value::Null && !item["views_text"].text().is_empty() {
                clean(item["views_text"].text())
            } else {
                views(&item["view_count"])
            };
        let thumb_url = if !item["thumb_url"].text().is_empty() {
            item["thumb_url"].text().to_string()
        } else {
            format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg")
        };
        let v = obj!(
            "id" => id, "url" => watch_url(id), "title" => clean(item.first(&["title", "id"])),
            "channel" => clean(name), "channel_id" => if item_cid.is_empty() { cid } else { item_cid },
            "duration" => dur, "duration_raw" => if sec == 0 { Value::Null } else { Value::from(sec) },
            "views" => views_str, "views_raw" => item["view_count"].clone(),
            "upload_ts" => item["timestamp"].clone(), "release_ts" => item["release_timestamp"].clone(),
            "upload_date" => item["upload_date"].text(), "published_text" => clean(item["published_text"].text()),
            "live_status" => item["live_status"].text(),
            "description" => item["description"].text(), "search_lang" => app.lang,
            "thumb_url" => thumb_url,
            "query" => query, "filter" => filter_name, "timestamp" => stamp.as_str(),
        );
        if !chan["url"].text().is_empty() && !keep_channel_video(&v, filter_name) {
            continue;
        }
        fresh.push(v);
    }
    if !chan["url"].text().is_empty() && filter_name == "views" {
        fresh.sort_by_key(|v| std::cmp::Reverse(v["views_raw"].num()));
    }
    fresh
}

fn search_cache_key(app: &App, query: &str, filter_name: &str, limit: usize) -> String {
    format!(
        "{}:{filter_name}:{}:{limit}",
        app.lang,
        query.trim().to_lowercase()
    )
}

struct InnerTubeBatch {
    entries: Vec<Value>,
    continuation: Option<String>,
    visitor_data: Option<String>,
    channel_title: Option<String>,
}

fn fetch_innertube(
    app: &App,
    query: &str,
    scope: Option<(&str, &str)>,
    chan: &Value,
    filter: usize,
    needed: usize,
    resume: Option<(&str, Option<&str>)>,
) -> Result<InnerTubeBatch, innertube::Error> {
    let filter_name = FILTERS[filter];
    let cid = chan["id"].text();
    let mut entries = Vec::new();
    let mut matching = 0usize;
    let mut seen: HashSet<String> = HashSet::new();
    let mut seen_tokens: HashSet<String> = HashSet::new();
    let mut token = resume.map(|(t, _)| t.to_string());
    let mut visitor_data = resume.and_then(|(_, vd)| vd.map(str::to_string));
    let mut channel_title = None;
    let effective_query = if scope.is_none() && youtube_url(query) {
        extract_id(query).unwrap_or(query)
    } else {
        query
    };
    let max_rounds = if scope.is_some() && filter != 0 { 5 } else { 3 };
    for round in 0..max_rounds {
        if round > 0 && (matching >= needed || token.is_none()) {
            break;
        }
        if let Some(ref tok) = token {
            if !seen_tokens.insert(tok.clone()) {
                token = None;
                break;
            }
        }
        let page = if let Some((_, term)) = scope {
            innertube::channel_browse_page(
                app,
                chan,
                term,
                filter_name,
                token.as_deref(),
                visitor_data.as_deref(),
            )?
        } else {
            innertube::search_page(
                app,
                effective_query,
                SP[filter],
                token.as_deref(),
                visitor_data.as_deref(),
            )?
        };
        if channel_title.is_none() {
            channel_title = page.channel_title;
        }
        if page.visitor_data.is_some() {
            visitor_data = page.visitor_data;
        }
        let count_before = entries.len();
        for item in page.entries {
            let id = item["id"].text();
            if valid_id(id) && seen.insert(id.to_string()) {
                if scope.is_none() || raw_item_passes_channel_filter(&item, cid, filter_name) {
                    matching += 1;
                }
                entries.push(item);
            }
        }
        token = page.continuation;
        if entries.len() == count_before {
            break;
        }
    }
    Ok(InnerTubeBatch {
        entries,
        continuation: token,
        visitor_data,
        channel_title,
    })
}

fn fallback_flat(
    app: &App,
    query: &str,
    scope: Option<(&str, &str)>,
    chan: &Value,
    filter: usize,
    limit: usize,
    prev_len: usize,
) -> io::Result<Value> {
    if let Some((_, term)) = scope {
        let base = chan["url"].text().trim_end_matches('/');
        let url = if term.is_empty() {
            format!("{base}/videos?{}", region(app))
        } else {
            format!("{base}/search?query={}&{}", encode(term), region(app))
        };
        let count = if filter >= 6 { limit * 3 } else { limit + 20 };
        let start = if prev_len > 0 && filter < 6 {
            prev_len + 1
        } else {
            1
        };
        flat(app, &url, start, count)
    } else if filter == 0 {
        let start = if prev_len > 0 { prev_len + 1 } else { 1 };
        flat(app, &format!("ytsearch{limit}:{query}"), start, limit)
    } else {
        let start = if prev_len > 0 { prev_len + 1 } else { 1 };
        flat(app, &results_url(app, query, SP[filter]), start, limit + 12)
    }
}

pub fn search(
    app: &App,
    query: &str,
    filter: usize,
    limit: usize,
    previous: &[Value],
) -> io::Result<Vec<Value>> {
    let filter_name = FILTERS[filter];
    let scope_owned = channel_query(query);
    let scope = scope_owned.as_ref().map(|(c, t)| (c.as_str(), t.as_str()));
    let cache_path = app.cache.join("search_cache.json");
    let cache_key = search_cache_key(app, query, filter_name, limit);
    let now_ts = now();
    let mut cache_db = load(&cache_path);
    {
        let mut cached = cache_db.take(&cache_key);
        let cached_at = cached["cached_at"].num();
        if cached_at > 0
            && now_ts.saturating_sub(cached_at) < SEARCH_CACHE_TTL
            && !cached["list"].list().is_empty()
            && cached["list"].list().len() >= previous.len()
        {
            if previous.is_empty() {
                app.record_query(query)?;
            }
            save(&app.cache.join("last_list.json"), &cached["list"])?;
            save(&app.cache.join("state.json"), &cached["state"])?;
            return Ok(cached.take("list").into_list());
        }
    }

    let mut chan = Value::Null;
    let mut try_innertube = true;
    if let Some((spec, _)) = scope {
        let (resolved, ok_it) = channel(app, spec)?;
        chan = resolved;
        try_innertube = ok_it && !chan["id"].text().is_empty();
    }
    let prev_state = if previous.is_empty() {
        Value::Null
    } else {
        load(&app.cache.join("state.json"))
    };
    let can_continue = !previous.is_empty()
        && prev_state["engine"].text() == "innertube"
        && prev_state["query"].text() == query
        && prev_state["filter"].text() == filter_name;
    let resume = if can_continue {
        let t = prev_state["continuation"].text();
        if t.is_empty() {
            // Previous InnerTube search already reached the end.
            let mut state = prev_state;
            state.set("has_more", false);
            save(&app.cache.join("state.json"), &state)?;
            return Ok(previous.to_vec());
        }
        let vd = prev_state["visitor_data"].text();
        Some((t, (!vd.is_empty()).then_some(vd)))
    } else {
        None
    };

    let needed = limit.saturating_sub(previous.len()).max(1);
    let (root, engine, continuation, visitor_data) = if try_innertube {
        match fetch_innertube(app, query, scope, &chan, filter, needed, resume) {
            Ok(batch) => {
                if let (Some((spec, _)), Some(real_title)) = (scope, batch.channel_title) {
                    let cid = chan["id"].text().to_string();
                    if chan["title"].text() != real_title {
                        chan.set("title", real_title.as_str());
                        cache_channel(app, spec, &cid, &real_title);
                    }
                }
                (
                    obj!("entries" => Value::Array(batch.entries)),
                    "innertube",
                    batch.continuation.unwrap_or_default(),
                    batch.visitor_data.unwrap_or_default(),
                )
            }
            Err(innertube::Error::Network(msg)) => return Err(io::Error::other(msg)),
            Err(innertube::Error::Api) => {
                let root = fallback_flat(app, query, scope, &chan, filter, limit, previous.len())?;
                (root, "ytdlp", String::new(), String::new())
            }
        }
    } else {
        let root = fallback_flat(app, query, scope, &chan, filter, limit, previous.len())?;
        (root, "ytdlp", String::new(), String::new())
    };

    let cid = chan["id"].text();
    let fresh = normalize(app, &root, &chan, query, filter_name, previous);
    if !fresh.is_empty() {
        let db_path = app.cache.join("videos_db.json");
        let mut db = load(&db_path);
        let fresh_ids: HashSet<&str> = fresh.iter().map(|e| e["id"].text()).collect();
        for entry in &fresh {
            db.set(entry["id"].text(), entry.clone());
        }
        if let Value::Object(map) = &mut db {
            while map.len() > VIDEOS_DB_MAX {
                let victim = map
                    .keys()
                    .find(|k| !fresh_ids.contains(k.as_str()))
                    .cloned();
                match victim {
                    Some(k) => {
                        map.remove(&k);
                    }
                    None => {
                        map.pop_first();
                    }
                }
            }
        }
        save(&db_path, &db)?;
    }
    let mut list = previous.to_vec();
    list.extend(fresh.into_iter().take(limit.saturating_sub(previous.len())));
    if !chan["url"].text().is_empty() && filter_name == "views" {
        list.sort_by_key(|v| std::cmp::Reverse(v["views_raw"].num()));
    }
    let has_more = if engine == "innertube" {
        list.len() > previous.len() && !continuation.is_empty()
    } else {
        list.len() > previous.len()
    };
    let state = obj!(
        "mode" => if scope.is_some() { "channel" } else { "search" },
        "query" => query, "filter" => filter_name, "count" => list.len(), "limit" => limit,
        "channel_id" => cid, "channel_title" => chan["title"].text(),
        "channel_spec" => scope.map_or("", |p| p.0), "channel_subquery" => scope.map_or("", |p| p.1),
        "has_more" => has_more, "engine" => engine, "continuation" => continuation.as_str(),
        "visitor_data" => visitor_data.as_str(),
    );
    if previous.is_empty() {
        app.record_query(query)?;
    }
    let results = Value::Array(list);
    save(&app.cache.join("last_list.json"), &results)?;
    save(&app.cache.join("state.json"), &state)?;
    if !results.list().is_empty() {
        if let Value::Object(map) = &mut cache_db {
            map.retain(|_, v| now_ts.saturating_sub(v["cached_at"].num()) < SEARCH_CACHE_TTL);
            while map.len() >= SEARCH_CACHE_MAX {
                let Some(oldest) = map
                    .iter()
                    .min_by_key(|(_, v)| v["cached_at"].num())
                    .map(|(k, _)| k.clone())
                else {
                    break;
                };
                map.remove(&oldest);
            }
        }
        cache_db.set(
            &cache_key,
            obj!(
                "cached_at" => now_ts,
                "list" => results,
                "state" => state,
            ),
        );
        let _ = save(&cache_path, &cache_db);
        return Ok(cache_db.take(&cache_key).take("list").into_list());
    }
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identifiers_and_queries() {
        assert_eq!(
            extract_id("https://youtu.be/dQw4w9WgXcQ?t=5"),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            extract_id("https://m.youtube.com/watch?a=1&v=dQw4w9WgXcQ"),
            Some("dQw4w9WgXcQ")
        );
        assert_eq!(
            extract_id("https://elsewhere.com/watch?v=dQw4w9WgXcQ"),
            None
        );
        let cq = |s| channel_query(s);
        assert_eq!(cq("name/"), Some(("name".into(), "".into())));
        assert_eq!(cq(" @name/ x y "), Some(("@name".into(), "x y".into())));
        assert_eq!(
            cq("@manualdomundo"),
            Some(("@manualdomundo".into(), "".into()))
        );
        assert_eq!(
            cq("UC1234567890123456789012"),
            Some(("UC1234567890123456789012".into(), "".into()))
        );
        assert_eq!(
            cq("https://www.youtube.com/@jovemnerd/videos"),
            Some(("@jovemnerd".into(), "".into()))
        );
        assert_eq!(
            cq("https://www.youtube.com/@jovemnerd/search?query=rpg%20cyberpunk"),
            Some(("@jovemnerd".into(), "rpg cyberpunk".into()))
        );
        assert_eq!(
            cq("https://www.youtube.com/channel/UC1234567890123456789012/videos"),
            Some(("UC1234567890123456789012".into(), "".into()))
        );
        assert_eq!(
            cq("c/MeuCanal/rust"),
            Some(("c/MeuCanal".into(), "rust".into()))
        );
        assert_eq!(cq("https://youtube.com/watch?v=..."), None);
        assert_eq!(cq("https://youtu.be/dQw4w9WgXcQ"), None);
        assert_eq!(cq("AC/DC"), None);
        assert_eq!(cq("24/7 lofi"), None);
        assert_eq!(cq("CI/CD pipeline"), None);
        assert_eq!(cq("TCP/IP"), None);
        assert_eq!(cq("GNU/Linux"), None);
        assert_eq!(cq("rust / go"), None);
        assert_eq!(encode("a b+ç"), "a+b%2B%C3%A7");
        assert_eq!(seconds("1:03:45"), 3825);
        assert_eq!(duration(3825), "1:03:45");
    }
    #[test]
    fn accent_folding_and_channel_selection() {
        let mut app = App::new();
        app.lang = "pt";
        let entries = [
            obj!("channel_id" => "UC0000000000000000000001", "title" => "Outro Canal", "uploader_id" => "@outro"),
            obj!("channel_id" => "UC0000000000000000000002", "title" => "CazéTV", "uploader_id" => "@CazeTV", "verified" => true),
            obj!("channel_id" => "UC0000000000000000000003", "title" => "Ciência Todo Dia", "uploader_id" => "@CienciaTodoDia"),
        ];
        assert_eq!(
            pick_channel(&app, &entries, "caze tv").unwrap(),
            ("UC0000000000000000000002".into(), "CazéTV".into())
        );
        assert_eq!(
            pick_channel(&app, &entries, "ciencia todo dia").unwrap(),
            ("UC0000000000000000000003".into(), "Ciência Todo Dia".into())
        );
    }
    #[test]
    fn duration_and_relative_date_boundaries() {
        for (d, name) in [
            (179u64, "short"),
            (180, "medium"),
            (1200, "medium"),
            (1201, "long"),
        ] {
            let v = obj!("duration_raw" => d);
            for f in ["short", "medium", "long"] {
                assert_eq!(keep_channel_video(&v, f), f == name);
            }
        }
        assert!(keep_channel_video(
            &obj!("published_text" => "há 5 horas"),
            "today"
        ));
        assert!(!keep_channel_video(
            &obj!("published_text" => "há 3 dias"),
            "today"
        ));
        assert!(keep_channel_video(
            &obj!("published_text" => "há 3 dias"),
            "week"
        ));
        assert!(!keep_channel_video(
            &obj!("published_text" => "há 2 meses"),
            "week"
        ));
        assert!(keep_channel_video(
            &obj!("published_text" => "2 weeks ago"),
            "month"
        ));
        assert!(!keep_channel_video(
            &obj!("published_text" => "il y a 2 ans"),
            "year"
        ));
        assert!(!keep_channel_video(
            &obj!("live_status" => "is_upcoming"),
            "live"
        ));
    }
}
