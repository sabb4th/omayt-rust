use crate::config::{load, now, save, timestamp, App};
use crate::innertube;
use crate::json::Value;
use crate::terminal::clean;
use std::collections::HashSet;
use std::io;
use std::process::Command;

pub const PAGE: usize = 30;
const SEARCH_CACHE_TTL: u64 = 300;
const SEARCH_CACHE_MAX: usize = 20;
const VIDEOS_DB_MAX: usize = 2000;
pub const FILTERS: [&str; 10] = [
    "all", "today", "week", "month", "year", "views", "short", "medium", "long", "live",
];
pub const FILTER_ICONS: [&str; 10] = ["󰍉", "󰃭", "󰃮", "󰃯", "󰃰", "󰈈", "󰔟", "󰥔", "󰦖", "󰑋"];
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

pub fn filter_index(s: &str) -> usize {
    FILTERS
        .iter()
        .position(|v| v.eq_ignore_ascii_case(s.trim()))
        .unwrap_or(0)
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

pub fn channel_query(q: &str) -> Option<(&str, &str)> {
    let (channel, term) = q.trim().split_once('/')?;
    if q.contains("://")
        || channel.starts_with("www.")
        || channel.ends_with("youtube.com")
        || channel == "youtu.be"
        || channel.trim().is_empty()
    {
        return None;
    }
    Some((channel.trim(), term.trim()))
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
    cmd.args(["--force-ipv4", "--no-warnings", "--extractor-args"])
        .arg(format!(
            "youtube:player_client=default,-tv_samsung;lang={}",
            app.lang
        ))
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

fn pick_channel(app: &App, entries: &[Value], needle: &str) -> io::Result<(String, String)> {
    let norm = |s: &str| {
        s.to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
    };
    let needle = norm(needle);
    let best = entries
        .iter()
        .filter(|v| v.first(&["channel_id", "id"]).starts_with("UC"))
        .min_by_key(|v| {
            let name = norm(v.first(&["channel", "title", "uploader"]));
            let handle = norm(v["uploader_id"].text());
            if name == needle || handle == needle {
                0
            } else if name.starts_with(&needle) || handle.starts_with(&needle) {
                1
            } else {
                2
            }
        })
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
    if spec.starts_with("UC") && spec.len() == 24 && id_chars(spec) {
        id = spec.to_string();
    } else if spec.starts_with('@') {
        match innertube::resolve_handle(app, spec) {
            Ok(Some((cid, ctitle))) => {
                id = cid;
                title = ctitle;
            }
            Ok(None) => {}
            Err(innertube::Error::Network(msg)) => return Err(io::Error::other(msg)),
            Err(innertube::Error::Api) => {
                used_innertube = false;
                let target = format!("https://www.youtube.com/{}/videos", encode(spec));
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
        let term = key.trim_start_matches('@');
        if used_innertube {
            match innertube::search_channels(app, term) {
                Ok(entries) => {
                    (id, title) = pick_channel(app, &entries, term)?;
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
    cache.set(&key, entry.clone());
    save(&path, &cache)?;
    Ok((entry, used_innertube))
}

fn keep_channel_video(v: &Value, filter: &str) -> bool {
    let d = v["duration_raw"].num();
    match filter {
        "short" => (1..180).contains(&d),
        "medium" => (180..=1200).contains(&d),
        "long" => d > 1200,
        "live" => v["live_status"].text() == "is_live" || d == 0,
        "today" | "week" | "month" | "year" => {
            let days = match filter {
                "today" => 1,
                "week" => 7,
                "month" => 31,
                _ => 365,
            };
            let ts = v["upload_ts"].num();
            ts == 0 || now().saturating_sub(ts) <= days * 86400
        }
        _ => true,
    }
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
        if name.is_empty() {
            name = chan["title"].text();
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

fn fetch_innertube(
    app: &App,
    query: &str,
    scope: Option<(&str, &str)>,
    chan: &Value,
    filter: usize,
    needed: usize,
    initial_token: Option<&str>,
) -> Result<(Vec<Value>, Option<String>), innertube::Error> {
    let mut entries = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut token = initial_token.map(str::to_string);
    // InnerTube returns ~20 videos per page; follow up to 2 continuation pages to fill a request.
    for round in 0..3 {
        if round > 0 && (entries.len() >= needed || token.is_none()) {
            break;
        }
        let page = if let Some((_, term)) = scope {
            innertube::channel_browse_page(app, chan, term, token.as_deref())?
        } else {
            innertube::search_page(app, query, SP[filter], token.as_deref())?
        };
        let count_before = entries.len();
        for item in page.entries {
            let id = item["id"].text();
            if valid_id(id) && seen.insert(id.to_string()) {
                entries.push(item);
            }
        }
        token = page.continuation;
        if entries.len() == count_before {
            break;
        }
    }
    Ok((entries, token))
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
    let scope = channel_query(query);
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
    let cid = chan["id"].text();
    let prev_state = if previous.is_empty() {
        Value::Null
    } else {
        load(&app.cache.join("state.json"))
    };
    let can_continue = !previous.is_empty()
        && prev_state["engine"].text() == "innertube"
        && prev_state["query"].text() == query
        && prev_state["filter"].text() == filter_name;
    let initial_token = if can_continue {
        let t = prev_state["continuation"].text();
        if t.is_empty() {
            // Previous InnerTube search already reached the end.
            let mut state = prev_state;
            state.set("has_more", false);
            save(&app.cache.join("state.json"), &state)?;
            return Ok(previous.to_vec());
        }
        Some(t)
    } else {
        None
    };

    let needed = limit.saturating_sub(previous.len()).max(1);
    let (root, engine, continuation) = if try_innertube {
        match fetch_innertube(app, query, scope, &chan, filter, needed, initial_token) {
            Ok((entries, next)) => (
                obj!("entries" => Value::Array(entries)),
                "innertube",
                next.unwrap_or_default(),
            ),
            Err(innertube::Error::Network(msg)) => return Err(io::Error::other(msg)),
            Err(innertube::Error::Api) => {
                let root = fallback_flat(app, query, scope, &chan, filter, limit, previous.len())?;
                (root, "ytdlp", String::new())
            }
        }
    } else {
        let root = fallback_flat(app, query, scope, &chan, filter, limit, previous.len())?;
        (root, "ytdlp", String::new())
    };

    let fresh = normalize(app, &root, &chan, query, filter_name, previous);
    if !fresh.is_empty() {
        let db_path = app.cache.join("videos_db.json");
        let mut db = load(&db_path);
        for entry in &fresh {
            db.set(entry["id"].text(), entry.clone());
        }
        if let Value::Object(map) = &mut db {
            while map.len() > VIDEOS_DB_MAX {
                map.pop_first();
            }
        }
        save(&db_path, &db)?;
    }
    let mut list = previous.to_vec();
    list.extend(fresh.into_iter().take(limit.saturating_sub(previous.len())));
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
                map.pop_first();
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
        assert_eq!(channel_query("name/"), Some(("name", "")));
        assert_eq!(channel_query(" @name/ x y "), Some(("@name", "x y")));
        assert_eq!(channel_query("https://youtube.com/watch?v=..."), None);
        assert_eq!(encode("a b+ç"), "a+b%2B%C3%A7");
        assert_eq!(seconds("1:03:45"), 3825);
        assert_eq!(duration(3825), "1:03:45");
    }
    #[test]
    fn duration_boundaries() {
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
    }
}
