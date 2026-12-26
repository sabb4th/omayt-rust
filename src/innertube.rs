//! Direct YouTube InnerTube JSON client (no Python, no yt-dlp for search/channels).
use crate::config::App;
use crate::json::Value;
use crate::terminal::clean;
use crate::youtube::valid_id;
use std::io::{Read, Write};
use std::process::{Command, Stdio};

const CLIENT_VERSION: &str = "2.20260708.00.00";
const USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const IOS_PRODUCER_VERSION: &str = "0.147.945";
const IOS_PRODUCER_UA: &str =
    "com.google.ios.youtubeproducer/0.147.945 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)";
const VISIONOS_VERSION: &str = "1.02";
const VISIONOS_UA: &str =
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
const SEARCH_VIDEO_PARAMS: &str = "EgIQAfABAQ==";
const VIDEOS_TAB_PARAMS: &str = "EgZ2aWRlb3PyBgQKAjoA";
const SHORTS_TAB_PARAMS: &str = "EgZzaG9ydHPyBgUKA5oBAA==";
const STREAMS_TAB_PARAMS: &str = "EgdzdHJlYW1z8gYECgJ6AA==";
const CHANNEL_SEARCH_PARAMS: &str = "EgZzZWFyY2jyBgQKAloA";
const CHANNEL_FILTER_PARAMS: &str = "EgIQAg==";

pub enum Error {
    Network(String),
    Api,
}

pub struct Page {
    pub entries: Vec<Value>,
    pub continuation: Option<String>,
    pub visitor_data: Option<String>,
    pub channel_title: Option<String>,
}

fn client_context(app: &App, visitor_data: Option<&str>) -> Value {
    let mut client = obj!(
        "clientName" => "WEB",
        "clientVersion" => CLIENT_VERSION,
        "hl" => app.lang,
        "gl" => app.tr("US", "FR", "BR"),
    );
    if let Some(vd) = visitor_data.filter(|s| !s.is_empty()) {
        client.set("visitorData", vd);
    }
    obj!("client" => client)
}

fn accept_language(app: &App) -> &'static str {
    app.tr(
        "en-US,en;q=0.9",
        "fr-FR,fr;q=0.9,en;q=0.4",
        "pt-BR,pt;q=0.9,en;q=0.4",
    )
}

fn post(
    app: &App,
    endpoint: &str,
    body: &Value,
    visitor_data: Option<&str>,
) -> Result<Value, Error> {
    let url = format!("https://www.youtube.com/youtubei/v1/{endpoint}?prettyPrint=false");
    let payload = format!("{body}");
    let mut cmd = Command::new("curl");
    cmd.args([
        "-q",
        "-fsSL",
        "--compressed",
        "--max-time",
        "10",
        "--connect-timeout",
        "5",
        "-4",
        "-H",
        "Content-Type: application/json",
        "-H",
        "Origin: https://www.youtube.com",
        "-H",
        &format!("User-Agent: {USER_AGENT}"),
        "-H",
        &format!("Accept-Language: {}", accept_language(app)),
        "-H",
        "X-YouTube-Client-Name: 1",
        "-H",
        &format!("X-YouTube-Client-Version: {CLIENT_VERSION}"),
    ]);
    if let Some(vd) = visitor_data.filter(|s| !s.is_empty()) {
        cmd.args(["-H", &format!("X-Goog-Visitor-Id: {}", clean(vd))]);
    }
    let mut child = cmd
        .args(["-X", "POST", "--data-binary", "@-", &url])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| Error::Api)?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(payload.as_bytes());
    }
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    if let Some(mut out) = child.stdout.take() {
        let _ = out.by_ref().take(32 * 1024 * 1024).read_to_end(&mut stdout);
    }
    if let Some(mut err) = child.stderr.take() {
        let _ = err.by_ref().take(64 * 1024).read_to_end(&mut stderr);
    }
    let status = child.wait().map_err(|_| Error::Api)?;
    if !status.success() {
        let code = status.code().unwrap_or(1);
        let msg = clean(String::from_utf8_lossy(&stderr).trim());
        return if matches!(code, 6 | 7 | 28 | 35 | 52 | 56) {
            let label = if msg.is_empty() {
                format!("YouTube HTTP ({code})")
            } else {
                format!("YouTube · {msg}")
            };
            Err(Error::Network(label))
        } else {
            Err(Error::Api)
        };
    }
    Value::parse(&stdout).map_err(|_| Error::Api)
}

fn text_of(v: &Value) -> String {
    let simple = v["simpleText"].text();
    if !simple.is_empty() {
        return simple.to_string();
    }
    let content = v["content"].text();
    if !content.is_empty() {
        return content.to_string();
    }
    let runs = v["runs"].list();
    if runs.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    for run in runs {
        out.push_str(run["text"].text());
    }
    out
}

fn best_thumb_from_list(items: &[Value]) -> String {
    let mut best_url = "";
    let mut best_width = 0u64;
    for t in items {
        let url = t["url"].text();
        if !url.starts_with("https://") {
            continue;
        }
        let width = t["width"].num();
        if width >= best_width {
            best_width = width;
            best_url = url;
        }
    }
    best_url.to_string()
}

fn best_thumb(v: &Value) -> String {
    best_thumb_from_list(v["thumbnail"]["thumbnails"].list())
}

fn is_live(v: &Value) -> bool {
    for badge in v["badges"].list() {
        if badge["metadataBadgeRenderer"]["style"].text() == "BADGE_STYLE_TYPE_LIVE_NOW" {
            return true;
        }
    }
    for overlay in v["thumbnailOverlays"].list() {
        if overlay["thumbnailOverlayTimeStatusRenderer"]["style"].text() == "LIVE" {
            return true;
        }
    }
    false
}

fn is_upcoming_text(raw: &str) -> bool {
    let lower = raw.trim().to_lowercase();
    matches!(
        lower.as_str(),
        "upcoming" | "premiere" | "em breve" | "estreia" | "à venir" | "bientôt" | "bientot"
    ) || lower.starts_with("programado para")
        || lower.starts_with("agendado para")
        || lower.starts_with("scheduled for")
        || lower.starts_with("premieres")
        || lower.starts_with("planifié pour")
        || lower.starts_with("prévu pour")
        || lower.starts_with("estreia em")
}

fn is_upcoming(v: &Value) -> bool {
    if v["upcomingEventData"] != Value::Null {
        return true;
    }
    for badge in v["badges"].list() {
        let b = &badge["metadataBadgeRenderer"];
        if is_upcoming_text(b["label"].text()) {
            return true;
        }
    }
    for overlay in v["thumbnailOverlays"].list() {
        let r = &overlay["thumbnailOverlayTimeStatusRenderer"];
        if r["style"].text() == "UPCOMING" || is_upcoming_text(&text_of(&r["text"])) {
            return true;
        }
    }
    is_upcoming_text(&text_of(&v["publishedTimeText"]))
}

fn length_text(v: &Value) -> String {
    let direct = text_of(&v["lengthText"]);
    if !direct.is_empty() {
        return direct;
    }
    let secs = v["lengthSeconds"].num();
    if secs > 0 {
        return crate::youtube::duration(secs);
    }
    for overlay in v["thumbnailOverlays"].list() {
        let r = &overlay["thumbnailOverlayTimeStatusRenderer"];
        if matches!(r["style"].text(), "DEFAULT" | "") {
            let txt = text_of(&r["text"]);
            if !txt.is_empty() {
                return txt;
            }
        }
    }
    String::new()
}

fn snippet_text(v: &Value) -> String {
    let desc = text_of(&v["descriptionSnippet"]);
    if !desc.is_empty() {
        return desc;
    }
    let mut out = String::new();
    for snip in v["detailedMetadataSnippets"].list() {
        let part = text_of(&snip["snippetText"]);
        if !part.is_empty() {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(&part);
        }
    }
    out
}

fn multiplier(unit: &str) -> Option<f64> {
    let lower = unit.to_ascii_lowercase();
    match lower.trim_end_matches('.') {
        "k" | "mil" => Some(1_000.0),
        "m" | "mi" => Some(1_000_000.0),
        "b" | "bi" | "md" => Some(1_000_000_000.0),
        _ => None,
    }
}

pub fn parse_count_str(raw: &str) -> Option<u64> {
    let normalized = raw.replace(['\u{a0}', '\u{202f}'], " ");
    let s = normalized.trim();
    if s.is_empty() {
        return None;
    }
    let lower = s.to_lowercase();
    if lower.contains("no view") || lower.contains("aucune vue") || lower.contains("sem visualiza")
    {
        return Some(0);
    }
    let bytes = s.as_bytes();
    let start = bytes.iter().position(u8::is_ascii_digit)?;
    let rest = &s[start..];
    // Scan leading numeric characters (digits + decimal/thousand separators).
    let mut num_end = 0;
    for (i, ch) in rest.char_indices() {
        if ch.is_ascii_digit() || matches!(ch, '.' | ',') {
            num_end = i + ch.len_utf8();
        } else {
            break;
        }
    }
    let num_token = rest[..num_end].trim_end_matches(['.', ',']);
    let after = rest[num_end..].trim_start();
    let unit_word: String = after.chars().take_while(|c| c.is_alphabetic()).collect();
    if let Some(mult) = multiplier(&unit_word) {
        let float_str = num_token.replace(',', ".");
        if let Ok(val) = float_str.parse::<f64>() {
            return Some((val * mult).round() as u64);
        }
    }
    // Exact integer count with thousand separators ('.', ',', or spaces in FR).
    let mut digits = String::new();
    for ch in rest.chars() {
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else if matches!(ch, '.' | ',' | ' ' | '\'') {
            continue;
        } else {
            break;
        }
    }
    (!digits.is_empty())
        .then(|| digits.parse::<u64>().ok())
        .flatten()
}

fn parse_views(v: &Value) -> (Value, String) {
    let raw = text_of(&v["viewCountText"]);
    let short = text_of(&v["shortViewCountText"]);
    let info = text_of(&v["videoInfo"]);
    let candidate = if !raw.is_empty() {
        &raw
    } else if !short.is_empty() {
        &short
    } else {
        info.split('•').next().unwrap_or("").trim()
    };
    if candidate.is_empty() {
        return (Value::Null, String::new());
    }
    if let Some(n) = parse_count_str(candidate) {
        if n == 0 {
            return (Value::from(0u64), "0".into());
        }
        return (Value::from(n), String::new());
    }
    (Value::Null, if short.is_empty() { raw } else { short })
}

fn video_from_renderer(v: &Value, default_channel: &str, default_cid: &str) -> Option<Value> {
    let id = v["videoId"].text();
    if !valid_id(id) {
        return None;
    }
    let mut title = text_of(&v["title"]);
    if title.is_empty() {
        title = text_of(&v["headline"]);
    }
    if title.is_empty() {
        return None;
    }
    let owner = if v["ownerText"] != Value::Null {
        &v["ownerText"]
    } else if v["longBylineText"] != Value::Null {
        &v["longBylineText"]
    } else {
        &v["shortBylineText"]
    };
    let mut channel = text_of(owner);
    if channel.is_empty() {
        channel = default_channel.to_string();
    }
    let mut cid = owner["runs"]
        .list()
        .iter()
        .map(|r| r["navigationEndpoint"]["browseEndpoint"]["browseId"].text())
        .find(|s| s.starts_with("UC"))
        .unwrap_or("")
        .to_string();
    if cid.is_empty() {
        cid = default_cid.to_string();
    }
    let live = is_live(v);
    let upcoming = !live && is_upcoming(v);
    let dur_str = if live || upcoming {
        String::new()
    } else {
        length_text(v)
    };
    let (view_count, views_text) = parse_views(v);
    let mut published_text = text_of(&v["publishedTimeText"]);
    if published_text.is_empty() {
        if let Some((_, rel)) = text_of(&v["videoInfo"]).split_once('•') {
            published_text = rel.trim().to_string();
        }
    }
    let thumb_url = best_thumb(v);
    let description = snippet_text(v);
    let live_status = if live {
        "is_live"
    } else if upcoming {
        "is_upcoming"
    } else {
        ""
    };
    Some(obj!(
        "id" => id,
        "title" => title,
        "channel" => channel,
        "channel_id" => cid,
        "duration_string" => dur_str,
        "view_count" => view_count,
        "views_text" => views_text,
        "published_text" => published_text,
        "live_status" => live_status,
        "description" => description,
        "thumb_url" => thumb_url,
    ))
}

fn video_from_lockup(vm: &Value, default_channel: &str, default_cid: &str) -> Option<Value> {
    let kind = vm["contentType"].text();
    if !kind.is_empty() && kind != "LOCKUP_CONTENT_TYPE_VIDEO" {
        return None;
    }
    let id = vm["contentId"].text();
    if !valid_id(id) {
        return None;
    }
    let mdvm = &vm["metadata"]["lockupMetadataViewModel"];
    let title = text_of(&mdvm["title"]);
    if title.is_empty() {
        return None;
    }
    let tvm = &vm["contentImage"]["thumbnailViewModel"];
    let thumb_url = best_thumb_from_list(tvm["image"]["sources"].list());
    let mut live = false;
    let mut upcoming = false;
    let mut dur_str = String::new();
    for ov in tvm["overlays"].list() {
        let badges = if ov["thumbnailBottomOverlayViewModel"]["badges"] != Value::Null {
            ov["thumbnailBottomOverlayViewModel"]["badges"].list()
        } else {
            ov["thumbnailOverlayBadgeViewModel"]["thumbnailBadges"].list()
        };
        for b in badges {
            let bvm = &b["thumbnailBadgeViewModel"];
            let style = bvm["badgeStyle"].text();
            let txt = bvm["text"].text().trim();
            if style == "THUMBNAIL_OVERLAY_BADGE_STYLE_LIVE" {
                live = true;
            } else if is_upcoming_text(txt) {
                upcoming = true;
            } else if dur_str.is_empty() && txt.contains(':') {
                dur_str = txt.to_string();
            }
        }
    }
    let mut channel = String::new();
    let mut cid = String::new();
    let mut view_count = Value::Null;
    let mut views_text = String::new();
    let mut published_text = String::new();
    for row in mdvm["metadata"]["contentMetadataViewModel"]["metadataRows"].list() {
        let parts = row["metadataParts"].list();
        for part in parts {
            let txt_node = &part["text"];
            let content = txt_node["content"].text().trim();
            if content.is_empty() {
                continue;
            }
            let browse_id = txt_node["commandRuns"]
                .list()
                .first()
                .map(|r| r["onTap"]["innertubeCommand"]["browseEndpoint"]["browseId"].text())
                .unwrap_or("");
            if browse_id.starts_with("UC") {
                if channel.is_empty() {
                    channel = content.to_string();
                    cid = browse_id.to_string();
                }
                continue;
            }
            let lower = content.to_lowercase();
            if is_upcoming_text(content) {
                upcoming = true;
                if published_text.is_empty() {
                    published_text = content.to_string();
                }
            } else if view_count == Value::Null
                && (lower.contains("view")
                    || lower.contains("visualiza")
                    || lower.contains("vue")
                    || lower.contains("watching")
                    || lower.contains("assistindo")
                    || lower.contains("spectateur"))
            {
                if let Some(n) = parse_count_str(content) {
                    view_count = Value::from(n);
                    if n == 0 {
                        views_text = "0".into();
                    }
                } else {
                    views_text = content.to_string();
                }
            } else if published_text.is_empty()
                && (lower.contains("ago")
                    || lower.contains("há ")
                    || lower.starts_with("há")
                    || lower.contains("il y a")
                    || lower.contains("ontem")
                    || lower.contains("yesterday")
                    || lower.contains("hier"))
            {
                published_text = content.to_string();
            } else if channel.is_empty() && default_channel.is_empty() && parts.len() == 1 {
                channel = content.to_string();
            }
        }
    }
    if channel.is_empty() {
        channel = default_channel.to_string();
    }
    if cid.is_empty() {
        cid = default_cid.to_string();
    }
    let live_status = if live {
        "is_live"
    } else if upcoming {
        "is_upcoming"
    } else {
        ""
    };
    Some(obj!(
        "id" => id,
        "title" => title,
        "channel" => channel,
        "channel_id" => cid,
        "duration_string" => if live || upcoming { String::new() } else { dur_str },
        "view_count" => view_count,
        "views_text" => views_text,
        "published_text" => published_text,
        "live_status" => live_status,
        "description" => "",
        "thumb_url" => thumb_url,
    ))
}

fn video_from_shorts_lockup(vm: &Value, default_channel: &str, default_cid: &str) -> Option<Value> {
    let mut id = vm["onTap"]["innertubeCommand"]["reelWatchEndpoint"]["videoId"].text();
    if !valid_id(id) {
        id = vm["entityId"]
            .text()
            .strip_prefix("shorts-shelf-item-")
            .unwrap_or("");
    }
    if !valid_id(id) {
        return None;
    }
    let mut title = vm["overlayMetadata"]["primaryText"]["content"]
        .text()
        .trim()
        .to_string();
    if title.is_empty() {
        let a11y = vm["accessibilityText"].text();
        title = a11y.split(',').next().unwrap_or("").trim().to_string();
    }
    if title.is_empty() {
        return None;
    }
    let mut views_raw_txt = text_of(&vm["overlayMetadata"]["secondaryText"]);
    if views_raw_txt.trim().is_empty() {
        views_raw_txt = vm["overlayMetadata"]["secondRow"]["metadataParts"]
            .list()
            .first()
            .map(|p| p["text"]["content"].text().trim())
            .unwrap_or("")
            .to_string();
    }
    let views_raw_txt = views_raw_txt.trim();
    let (view_count, views_text) = if let Some(n) = parse_count_str(views_raw_txt) {
        (
            Value::from(n),
            if n == 0 { "0".into() } else { String::new() },
        )
    } else {
        (Value::Null, views_raw_txt.to_string())
    };
    let mut thumb_url = best_thumb_from_list(
        vm["thumbnailViewModel"]["thumbnailViewModel"]["image"]["sources"].list(),
    );
    if thumb_url.is_empty() {
        thumb_url = best_thumb_from_list(vm["thumbnail"]["sources"].list());
    }
    if thumb_url.is_empty() {
        thumb_url = best_thumb_from_list(
            vm["onTap"]["innertubeCommand"]["reelWatchEndpoint"]["thumbnail"]["thumbnails"].list(),
        );
    }
    Some(obj!(
        "id" => id,
        "title" => title,
        "channel" => default_channel,
        "channel_id" => default_cid,
        "duration_string" => "00:59",
        "view_count" => view_count,
        "views_text" => views_text,
        "published_text" => "",
        "live_status" => "",
        "description" => "",
        "thumb_url" => thumb_url,
    ))
}

fn token_from_endpoint(ep: &Value) -> &str {
    let direct = ep["continuationCommand"]["token"].text();
    if !direct.is_empty() {
        return direct;
    }
    for cmd in ep["commandExecutorCommand"]["commands"].list() {
        let tok = cmd["continuationCommand"]["token"].text();
        if !tok.is_empty() {
            return tok;
        }
    }
    ""
}

fn extract_continuation_token(map: &std::collections::BTreeMap<String, Value>) -> Option<String> {
    if let Some(cir) = map.get("continuationItemRenderer") {
        let mut tok = token_from_endpoint(&cir["continuationEndpoint"]);
        if tok.is_empty() {
            tok = token_from_endpoint(&cir["button"]["buttonRenderer"]["command"]);
        }
        if !tok.is_empty() {
            return Some(tok.to_string());
        }
    }
    if let Some(civm) = map.get("continuationItemViewModel") {
        let tok = token_from_endpoint(&civm["continuationCommand"]["innertubeCommand"]);
        if !tok.is_empty() {
            return Some(tok.to_string());
        }
    }
    if let Some(ncd) = map.get("nextContinuationData") {
        let tok = ncd["continuation"].text();
        if !tok.is_empty() {
            return Some(tok.to_string());
        }
    }
    None
}

fn collect_videos(
    node: &Value,
    default_channel: &str,
    default_cid: &str,
    skip_shelves: bool,
    out: &mut Vec<Value>,
    continuation: &mut Option<String>,
) {
    match node {
        Value::Object(map) => {
            for key in [
                "videoRenderer",
                "gridVideoRenderer",
                "playlistVideoRenderer",
                "compactVideoRenderer",
            ] {
                if let Some(vr) = map.get(key) {
                    if let Some(entry) = video_from_renderer(vr, default_channel, default_cid) {
                        out.push(entry);
                    }
                    return;
                }
            }
            if let Some(vm) = map.get("lockupViewModel") {
                if let Some(entry) = video_from_lockup(vm, default_channel, default_cid) {
                    out.push(entry);
                }
                return;
            }
            if !skip_shelves {
                if let Some(svm) = map.get("shortsLockupViewModel") {
                    if let Some(entry) = video_from_shorts_lockup(svm, default_channel, default_cid)
                    {
                        out.push(entry);
                    }
                    return;
                }
                if let Some(rir) = map.get("reelItemRenderer") {
                    if let Some(mut entry) = video_from_renderer(rir, default_channel, default_cid)
                    {
                        if entry["duration_string"].text().is_empty() {
                            entry.set("duration_string", "00:59");
                        }
                        out.push(entry);
                    }
                    return;
                }
            }
            if let Some(tok) = extract_continuation_token(map) {
                if continuation.is_none() {
                    *continuation = Some(tok);
                }
                return;
            }
            for (k, val) in map {
                if matches!(
                    k.as_str(),
                    "secondaryContents"
                        | "adSlotRenderer"
                        | "horizontalCardListRenderer"
                        | "trackingParams"
                ) || (skip_shelves
                    && matches!(
                        k.as_str(),
                        "shelfRenderer" | "reelShelfRenderer" | "shortsLockupViewModel"
                    ))
                {
                    continue;
                }
                collect_videos(
                    val,
                    default_channel,
                    default_cid,
                    skip_shelves,
                    out,
                    continuation,
                );
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_videos(
                    item,
                    default_channel,
                    default_cid,
                    skip_shelves,
                    out,
                    continuation,
                );
            }
        }
        _ => {}
    }
}

fn is_verified_channel(cr: &Value) -> bool {
    cr["ownerBadges"].list().iter().any(|b| {
        matches!(
            b["metadataBadgeRenderer"]["style"].text(),
            "BADGE_STYLE_TYPE_VERIFIED" | "BADGE_STYLE_TYPE_VERIFIED_ARTIST"
        )
    })
}

fn extract_channel_handle(cr: &Value) -> String {
    let canonical = cr["navigationEndpoint"]["browseEndpoint"]["canonicalBaseUrl"]
        .text()
        .trim_start_matches('/');
    if canonical.starts_with('@') {
        return canonical.to_string();
    }
    let web_url = cr["navigationEndpoint"]["commandMetadata"]["webCommandMetadata"]["url"]
        .text()
        .trim_start_matches('/');
    if web_url.starts_with('@') {
        return web_url
            .split(['/', '?', '#'])
            .next()
            .unwrap_or(web_url)
            .to_string();
    }
    // YouTube search places the @handle in subscriberCountText.
    let sub_text = text_of(&cr["subscriberCountText"]);
    let trimmed = sub_text.trim();
    if trimmed.starts_with('@') {
        return trimmed
            .split_whitespace()
            .next()
            .unwrap_or(trimmed)
            .to_string();
    }
    canonical.to_string()
}

fn collect_channels(node: &Value, out: &mut Vec<Value>) {
    match node {
        Value::Object(map) => {
            if let Some(cr) = map.get("channelRenderer") {
                let id = cr["channelId"].text();
                if id.starts_with("UC") {
                    let title = text_of(&cr["title"]);
                    let handle = extract_channel_handle(cr);
                    let verified = is_verified_channel(cr);
                    out.push(obj!(
                        "id" => id,
                        "channel_id" => id,
                        "title" => title.as_str(),
                        "channel" => title,
                        "uploader_id" => handle,
                        "verified" => verified,
                    ));
                }
                return;
            }
            for (k, val) in map {
                if matches!(k.as_str(), "secondaryContents" | "adSlotRenderer") {
                    continue;
                }
                collect_channels(val, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_channels(item, out);
            }
        }
        _ => {}
    }
}

fn visitor_data_of(root: &Value) -> Option<String> {
    let vd = root["responseContext"]["visitorData"].text().trim();
    (!vd.is_empty()).then(|| vd.to_string())
}

fn channel_title_of(root: &Value) -> Option<String> {
    let meta = root["metadata"]["channelMetadataRenderer"]["title"]
        .text()
        .trim();
    if !meta.is_empty() {
        return Some(meta.to_string());
    }
    let page_title = root["header"]["pageHeaderRenderer"]["pageTitle"]
        .text()
        .trim();
    if !page_title.is_empty() {
        return Some(page_title.to_string());
    }
    let vm_title = root["header"]["pageHeaderRenderer"]["content"]["pageHeaderViewModel"]["title"]
        ["dynamicTextViewModel"]["text"]["content"]
        .text()
        .trim();
    if !vm_title.is_empty() {
        return Some(vm_title.to_string());
    }
    let c4 = text_of(&root["header"]["c4TabbedHeaderRenderer"]["title"]);
    let c4 = c4.trim();
    (!c4.is_empty()).then(|| c4.to_string())
}

pub fn decode_sp(sp: &str) -> String {
    sp.replace("%3D", "=").replace("%3d", "=")
}

pub fn search_page(
    app: &App,
    query: &str,
    sp_encoded: &str,
    continuation: Option<&str>,
    visitor_data: Option<&str>,
) -> Result<Page, Error> {
    let mut body = obj!("context" => client_context(app, visitor_data));
    if let Some(token) = continuation {
        body.set("continuation", token);
    } else {
        body.set("query", query);
        let params = if sp_encoded.is_empty() {
            SEARCH_VIDEO_PARAMS.to_string()
        } else {
            decode_sp(sp_encoded)
        };
        body.set("params", params);
    }
    let root = post(app, "search", &body, visitor_data)?;
    let mut entries = Vec::new();
    let mut next = None;
    collect_videos(&root, "", "", true, &mut entries, &mut next);
    Ok(Page {
        entries,
        continuation: next,
        visitor_data: visitor_data_of(&root).or_else(|| visitor_data.map(str::to_string)),
        channel_title: None,
    })
}

fn parse_browse_root(root: &Value, default_title: &str, cid: &str) -> Page {
    let resolved_title = channel_title_of(root);
    let effective_title = resolved_title.as_deref().unwrap_or(default_title);
    let mut entries = Vec::new();
    let mut next = None;
    let tabs = root["contents"]["twoColumnBrowseResultsRenderer"]["tabs"].list();
    let selected: Vec<&Value> = tabs
        .iter()
        .filter_map(|t| {
            if t["tabRenderer"]["selected"].yes() {
                Some(&t["tabRenderer"]["content"])
            } else if t["expandableTabRenderer"]["selected"].yes() {
                Some(&t["expandableTabRenderer"]["content"])
            } else {
                None
            }
        })
        .collect();
    if !selected.is_empty() {
        for tab_content in selected {
            collect_videos(
                tab_content,
                effective_title,
                cid,
                false,
                &mut entries,
                &mut next,
            );
        }
    } else {
        collect_videos(root, effective_title, cid, false, &mut entries, &mut next);
    }
    Page {
        entries,
        continuation: next,
        visitor_data: visitor_data_of(root),
        channel_title: resolved_title,
    }
}

fn is_popular_sort_label(raw: &str) -> bool {
    let lower = raw.trim().to_lowercase();
    matches!(
        lower.as_str(),
        "em alta"
            | "popular"
            | "populares"
            | "populaires"
            | "mais vistos"
            | "mais populares"
            | "most popular"
            | "les plus populaires"
    )
}

fn find_popular_chip_token(node: &Value) -> Option<String> {
    match node {
        Value::Object(map) => {
            if let Some(li) = map.get("listItemViewModel") {
                let title = text_of(&li["title"]);
                if is_popular_sort_label(&title) {
                    let tok = token_from_endpoint(
                        &li["rendererContext"]["commandContext"]["onTap"]["innertubeCommand"],
                    );
                    if !tok.is_empty() {
                        return Some(tok.to_string());
                    }
                }
            }
            if let Some(chip) = map.get("chipCloudChipRenderer") {
                let title = text_of(&chip["text"]);
                if is_popular_sort_label(&title) {
                    let tok = token_from_endpoint(&chip["navigationEndpoint"]);
                    if !tok.is_empty() {
                        return Some(tok.to_string());
                    }
                }
            }
            if let Some(cvm) = map.get("chipViewModel") {
                let title = text_of(&cvm["text"]);
                if is_popular_sort_label(&title) {
                    let tok = token_from_endpoint(&cvm["tapCommand"]["innertubeCommand"]);
                    if !tok.is_empty() {
                        return Some(tok.to_string());
                    }
                }
            }
            for (k, v) in map {
                if k == "trackingParams" {
                    continue;
                }
                if let Some(found) = find_popular_chip_token(v) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(items) => items.iter().find_map(find_popular_chip_token),
        _ => None,
    }
}

pub fn channel_browse_page(
    app: &App,
    chan: &Value,
    term: &str,
    filter_name: &str,
    continuation: Option<&str>,
    visitor_data: Option<&str>,
) -> Result<Page, Error> {
    let cid = chan["id"].text();
    let ctitle = chan["title"].text();
    let mut body = obj!("context" => client_context(app, visitor_data));
    if let Some(token) = continuation {
        body.set("continuation", token);
        let root = post(app, "browse", &body, visitor_data)?;
        let mut page = parse_browse_root(&root, ctitle, cid);
        if page.visitor_data.is_none() {
            page.visitor_data = visitor_data.map(str::to_string);
        }
        return Ok(page);
    }
    if cid.is_empty() {
        return Err(Error::Api);
    }
    let live_only = filter_name == "live";
    let shorts_only = filter_name == "short";
    let popular_sort = filter_name == "views";
    body.set("browseId", cid);
    if !term.is_empty() {
        body.set("params", CHANNEL_SEARCH_PARAMS);
        body.set("query", term);
    } else if live_only {
        body.set("params", STREAMS_TAB_PARAMS);
    } else if shorts_only {
        body.set("params", SHORTS_TAB_PARAMS);
    } else {
        body.set("params", VIDEOS_TAB_PARAMS);
    }
    let root = post(app, "browse", &body, visitor_data)?;
    let mut page = parse_browse_root(&root, ctitle, cid);

    // Server-side "Popular / Em alta" sort on the channel's Videos tab.
    if term.is_empty() && popular_sort {
        if let Some(pop_token) = find_popular_chip_token(&root) {
            let vd = page.visitor_data.as_deref().or(visitor_data);
            let pop_body = obj!(
                "context" => client_context(app, vd),
                "continuation" => pop_token,
            );
            if let Ok(pop_root) = post(app, "browse", &pop_body, vd) {
                let title_hint = page.channel_title.as_deref().unwrap_or(ctitle);
                let mut pop_page = parse_browse_root(&pop_root, title_hint, cid);
                if !pop_page.entries.is_empty() {
                    if pop_page.channel_title.is_none() {
                        pop_page.channel_title = page.channel_title;
                    }
                    if pop_page.visitor_data.is_none() {
                        pop_page.visitor_data = page.visitor_data;
                    }
                    page = pop_page;
                }
            }
        }
    }

    // Fallback 1: channel has no dedicated /streams or /shorts tab — check regular /videos tab.
    if page.entries.is_empty() && term.is_empty() && (live_only || shorts_only) {
        let vd = page.visitor_data.as_deref().or(visitor_data);
        let retry = obj!(
            "context" => client_context(app, vd),
            "browseId" => cid,
            "params" => VIDEOS_TAB_PARAMS,
        );
        if let Ok(fallback_root) = post(app, "browse", &retry, vd) {
            let title_hint = page.channel_title.as_deref().unwrap_or(ctitle);
            let mut next_page = parse_browse_root(&fallback_root, title_hint, cid);
            if next_page.channel_title.is_none() {
                next_page.channel_title = page.channel_title;
            }
            page = next_page;
        }
    }

    // Fallback 2: YouTube Music "Topic" channels have no /videos tab; browse their UU uploads playlist.
    if page.entries.is_empty()
        && term.is_empty()
        && !live_only
        && cid.starts_with("UC")
        && cid.len() == 24
    {
        let uploads_playlist = format!("VLUU{}", &cid[2..]);
        let vd = page.visitor_data.as_deref().or(visitor_data);
        let pl_body = obj!(
            "context" => client_context(app, vd),
            "browseId" => uploads_playlist,
        );
        if let Ok(pl_root) = post(app, "browse", &pl_body, vd) {
            let title_hint = page.channel_title.as_deref().unwrap_or(ctitle);
            let mut pl_page = parse_browse_root(&pl_root, title_hint, cid);
            if !pl_page.entries.is_empty() {
                if pl_page.channel_title.is_none() {
                    pl_page.channel_title = page.channel_title;
                }
                page = pl_page;
            }
        }
    }

    if page.visitor_data.is_none() {
        page.visitor_data = visitor_data.map(str::to_string);
    }
    Ok(page)
}

pub fn resolve_handle(app: &App, handle: &str) -> Result<Option<(String, String)>, Error> {
    let trimmed = handle.trim().trim_start_matches('/');
    let url = format!("https://www.youtube.com/{trimmed}");
    let body = obj!("context" => client_context(app, None), "url" => url);
    let root = post(app, "navigation/resolve_url", &body, None)?;
    let id = root["endpoint"]["browseEndpoint"]["browseId"].text();
    if id.starts_with("UC") && id.len() == 24 {
        Ok(Some((id.to_string(), trimmed.to_string())))
    } else {
        Ok(None)
    }
}

pub fn search_channels(app: &App, term: &str) -> Result<Vec<Value>, Error> {
    let body = obj!(
        "context" => client_context(app, None),
        "query" => term,
        "params" => CHANNEL_FILTER_PARAMS,
    );
    let root = post(app, "search", &body, None)?;
    let mut channels = Vec::new();
    collect_channels(&root, &mut channels);
    Ok(channels)
}

pub struct DirectStream {
    pub video_url: String,
    pub audio_url: String,
    pub user_agent: String,
    pub is_live: bool,
}

fn post_player(
    app: &App,
    client_id: &str,
    client_version: &str,
    user_agent: &str,
    body: &Value,
    visitor_data: Option<&str>,
) -> Option<Value> {
    let payload = format!("{body}");
    let mut cmd = Command::new("curl");
    cmd.args([
        "-q",
        "-fsSL",
        "--compressed",
        "--max-time",
        "6",
        "--connect-timeout",
        "4",
        "-4",
        "-H",
        "Content-Type: application/json",
        "-H",
        "Origin: https://www.youtube.com",
        "-H",
        &format!("User-Agent: {user_agent}"),
        "-H",
        &format!("Accept-Language: {}", accept_language(app)),
        "-H",
        &format!("X-YouTube-Client-Name: {client_id}"),
        "-H",
        &format!("X-YouTube-Client-Version: {client_version}"),
    ]);
    if let Some(vd) = visitor_data.filter(|s| !s.is_empty()) {
        cmd.args(["-H", &format!("X-Goog-Visitor-Id: {}", clean(vd))]);
    }
    let mut child = cmd
        .args([
            "-X",
            "POST",
            "--data-binary",
            "@-",
            "https://www.youtube.com/youtubei/v1/player?prettyPrint=false",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(payload.as_bytes());
    }
    let mut stdout = Vec::new();
    if let Some(mut out) = child.stdout.take() {
        let _ = out.by_ref().take(8 * 1024 * 1024).read_to_end(&mut stdout);
    }
    if !child.wait().ok()?.success() {
        return None;
    }
    Value::parse(&stdout).ok()
}

fn fetch_manifest(url: &str, user_agent: &str) -> Option<String> {
    if !url.starts_with("https://") {
        return None;
    }
    let mut child = Command::new("curl")
        .args([
            "-q",
            "-fsSL",
            "--compressed",
            "--max-time",
            "5",
            "--connect-timeout",
            "3",
            "-4",
            "-A",
            user_agent,
            url,
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = Vec::new();
    if let Some(mut out) = child.stdout.take() {
        let _ = out.by_ref().take(1024 * 1024).read_to_end(&mut stdout);
    }
    if !child.wait().ok()?.success() {
        return None;
    }
    String::from_utf8(stdout).ok()
}

fn pt_audio_tier(lang_id: &str, display_name: &str) -> u8 {
    let lower_id = lang_id.trim().to_ascii_lowercase();
    let lower_name = display_name.trim().to_lowercase();
    if lower_id.contains("desc") || lower_name.contains("desc") {
        return 0;
    }
    let base = lower_id.split('.').next().unwrap_or("");
    match base {
        "pt-br" => 5,
        "pt" => 4,
        s if s.starts_with("pt-") => 3,
        "por" => 2,
        _ if lower_name.contains("portugu") => 2,
        _ => 0,
    }
}

fn m3u8_attr<'a>(attrs: &'a str, target: &str) -> Option<&'a str> {
    let bytes = attrs.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && matches!(bytes[i], b',' | b' ' | b'\t') {
            i += 1;
        }
        let key_start = i;
        while i < bytes.len() && bytes[i] != b'=' && bytes[i] != b',' {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            while i < bytes.len() && bytes[i] != b',' {
                i += 1;
            }
            continue;
        }
        let key = attrs[key_start..i].trim();
        i += 1;
        let val = if i < bytes.len() && bytes[i] == b'"' {
            i += 1;
            let vstart = i;
            while i < bytes.len() && bytes[i] != b'"' {
                i += 1;
            }
            let v = &attrs[vstart..i];
            if i < bytes.len() {
                i += 1;
            }
            v
        } else {
            let vstart = i;
            while i < bytes.len() && bytes[i] != b',' {
                i += 1;
            }
            attrs[vstart..i].trim()
        };
        if key == target {
            return Some(val);
        }
    }
    None
}

fn parse_hls_pt_audio(m3u8: &str) -> Result<Option<String>, ()> {
    let mut audio_tracks = 0usize;
    let mut best: Option<((u8, u8, u8), &str)> = None;
    for raw in m3u8.lines() {
        let Some(attrs) = raw.trim().strip_prefix("#EXT-X-MEDIA:") else {
            continue;
        };
        if m3u8_attr(attrs, "TYPE") != Some("AUDIO") {
            continue;
        }
        audio_tracks += 1;
        let Some(uri) = m3u8_attr(attrs, "URI").filter(|u| u.starts_with("https://")) else {
            continue;
        };
        let lang = m3u8_attr(attrs, "LANGUAGE")
            .or_else(|| m3u8_attr(attrs, "YT-EXT-AUDIO-CONTENT-ID"))
            .unwrap_or("");
        let name = m3u8_attr(attrs, "NAME").unwrap_or("");
        let tier = pt_audio_tier(lang, name);
        if tier == 0 {
            continue;
        }
        let high_group = u8::from(m3u8_attr(attrs, "GROUP-ID") == Some("234"));
        let is_def = u8::from(m3u8_attr(attrs, "DEFAULT") == Some("YES"));
        let rank = (tier, high_group, is_def);
        if best.map_or(true, |(prev, _)| rank > prev) {
            best = Some((rank, uri));
        }
    }
    if let Some((_, uri)) = best {
        Ok(Some(uri.to_string()))
    } else if audio_tracks > 0 {
        Ok(None)
    } else {
        Err(())
    }
}

fn parse_hls_live_stream(m3u8: &str, audio_only: bool) -> Option<String> {
    if audio_only {
        let mut best_audio: Option<((u8, u8), &str)> = None;
        for raw in m3u8.lines() {
            let Some(attrs) = raw.trim().strip_prefix("#EXT-X-MEDIA:") else {
                continue;
            };
            if m3u8_attr(attrs, "TYPE") != Some("AUDIO") {
                continue;
            }
            let Some(uri) = m3u8_attr(attrs, "URI").filter(|u| u.starts_with("https://")) else {
                continue;
            };
            let rank = (
                u8::from(m3u8_attr(attrs, "DEFAULT") == Some("YES")),
                u8::from(m3u8_attr(attrs, "GROUP-ID") == Some("234")),
            );
            if best_audio.map_or(true, |(prev, _)| rank > prev) {
                best_audio = Some((rank, uri));
            }
        }
        if let Some((_, uri)) = best_audio {
            return Some(uri.to_string());
        }
    }
    let lines: Vec<&str> = m3u8.lines().map(str::trim).collect();
    let mut best_video: Option<((u64, u8, u64), &str)> = None;
    let mut lowest_bw: Option<(u64, &str)> = None;
    for (i, line) in lines.iter().enumerate() {
        let Some(attrs) = line.strip_prefix("#EXT-X-STREAM-INF:") else {
            continue;
        };
        let Some(&url) = lines.get(i + 1).filter(|u| u.starts_with("https://")) else {
            continue;
        };
        let codecs = m3u8_attr(attrs, "CODECS").unwrap_or("");
        if codecs.contains("av01") {
            continue;
        }
        let bw: u64 = m3u8_attr(attrs, "BANDWIDTH")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        if lowest_bw.map_or(true, |(prev, _)| bw < prev) {
            lowest_bw = Some((bw, url));
        }
        let height: u64 = m3u8_attr(attrs, "RESOLUTION")
            .and_then(|r| r.split_once('x'))
            .and_then(|(_, h)| h.parse().ok())
            .unwrap_or(0);
        if height <= 1080 {
            let rank = (height, u8::from(codecs.contains("avc1")), bw);
            if best_video.map_or(true, |(prev, _)| rank > prev) {
                best_video = Some((rank, url));
            }
        }
    }
    if audio_only {
        lowest_bw.map(|(_, u)| u.to_string())
    } else {
        best_video.map(|(_, u)| u.to_string())
    }
}

struct SelectedAdaptive {
    video_url: String,
    audio_url: String,
    needs_pt_dub_lookup: bool,
}

struct VideoCandidate<'a> {
    rank: (u64, u8, u64, u64),
    url: &'a str,
}

struct AudioCandidate<'a> {
    rank: (u8, u8, u8, u8, u8, u64),
    url: &'a str,
    track_id: &'a str,
    pt_tier: u8,
}

fn select_adaptive_streams(root: &Value, lang: &str, audio_only: bool) -> Option<SelectedAdaptive> {
    if root["playabilityStatus"]["status"].text() != "OK" {
        return None;
    }
    let sd = &root["streamingData"];
    let mut best_video: Option<VideoCandidate<'_>> = None;
    let mut best_audio: Option<AudioCandidate<'_>> = None;

    for f in sd["adaptiveFormats"].list() {
        let url = f["url"].text();
        if !url.starts_with("https://") {
            continue;
        }
        let mime = f["mimeType"].text();
        if mime.starts_with("video/") {
            if mime.contains("av01") {
                continue;
            }
            let height = f["height"].num();
            if height == 0 || height > 1080 {
                continue;
            }
            let is_avc = u8::from(mime.contains("avc1"));
            let fps = f["fps"].num().min(60);
            let br = f["bitrate"].num();
            let rank = (height, is_avc, fps, br);
            if best_video.as_ref().map_or(true, |prev| rank > prev.rank) {
                best_video = Some(VideoCandidate { rank, url });
            }
        } else if mime.starts_with("audio/") {
            let track = &f["audioTrack"];
            let tid = track["id"].text();
            let tname = track["displayName"].text();
            let is_desc =
                tid.to_ascii_lowercase().contains("desc") || tname.to_lowercase().contains("desc");
            let pt_tier = if lang == "pt" {
                pt_audio_tier(tid, tname)
            } else {
                0
            };
            let is_def = track["audioIsDefault"].yes();
            let not_drc = !f["isDrc"].yes();
            let rank = (
                pt_tier,
                u8::from(!is_desc),
                u8::from(pt_tier > 0 && not_drc),
                u8::from(is_def),
                u8::from(not_drc),
                f["bitrate"].num(),
            );
            if best_audio.as_ref().map_or(true, |prev| rank > prev.rank) {
                best_audio = Some(AudioCandidate {
                    rank,
                    url,
                    track_id: tid,
                    pt_tier,
                });
            }
        }
    }

    let mut muxed_fallback = "";
    for f in sd["formats"].list() {
        let url = f["url"].text();
        let mime = f["mimeType"].text();
        if url.starts_with("https://") && !mime.contains("av01") && f["height"].num() <= 1080 {
            muxed_fallback = url;
        }
    }

    let (audio_url, audio_tid, audio_pt_tier) = match best_audio {
        Some(c) => (c.url, c.track_id, c.pt_tier),
        None if !muxed_fallback.is_empty() => (muxed_fallback, "", 0),
        None => ("", "", 0),
    };
    let video_url = if audio_only {
        ""
    } else {
        match best_video {
            Some(c) => c.url,
            None if !muxed_fallback.is_empty() => muxed_fallback,
            None => return None,
        }
    };
    if audio_only && audio_url.is_empty() {
        return None;
    }
    let needs_pt_dub_lookup = lang == "pt" && !audio_tid.is_empty() && audio_pt_tier == 0;
    Some(SelectedAdaptive {
        video_url: video_url.to_string(),
        audio_url: if !audio_only && video_url == audio_url {
            String::new()
        } else {
            audio_url.to_string()
        },
        needs_pt_dub_lookup,
    })
}

pub fn resolve_stream(app: &App, video_id: &str, audio: bool) -> Option<DirectStream> {
    if !valid_id(video_id) {
        return None;
    }
    let gl = app.tr("US", "FR", "BR");
    let ios_body = obj!(
        "context" => obj!(
            "client" => obj!(
                "clientName" => "IOS_PRODUCER",
                "clientVersion" => IOS_PRODUCER_VERSION,
                "deviceMake" => "Apple",
                "deviceModel" => "iPhone16,2",
                "osName" => "iPhone",
                "osVersion" => "18.3.2.22D82",
                "hl" => app.lang,
                "gl" => gl,
            )
        ),
        "videoId" => video_id,
        "contentCheckOk" => true,
        "racyCheckOk" => true,
    );
    let root = post_player(
        app,
        "92",
        IOS_PRODUCER_VERSION,
        IOS_PRODUCER_UA,
        &ios_body,
        None,
    )?;
    if root["playabilityStatus"]["status"].text() != "OK" {
        return None;
    }
    let is_live = root["videoDetails"]["isLive"].yes();
    if is_live {
        let hls = root["streamingData"]["hlsManifestUrl"].text();
        if !hls.starts_with("https://") {
            return None;
        }
        let chosen = fetch_manifest(hls, IOS_PRODUCER_UA)
            .and_then(|m3u8| parse_hls_live_stream(&m3u8, audio))
            .unwrap_or_else(|| hls.to_string());
        return Some(DirectStream {
            video_url: if audio { String::new() } else { chosen.clone() },
            audio_url: if audio { chosen } else { String::new() },
            user_agent: IOS_PRODUCER_UA.to_string(),
            is_live: true,
        });
    }

    let selected = select_adaptive_streams(&root, app.lang, audio)?;
    if !selected.needs_pt_dub_lookup {
        return Some(DirectStream {
            video_url: selected.video_url,
            audio_url: selected.audio_url,
            user_agent: IOS_PRODUCER_UA.to_string(),
            is_live: false,
        });
    }

    // Foreign multi-audio video in Portuguese UI: query VISIONOS HLS manifest for PT dub track.
    let mut vd = root["responseContext"]["visitorData"].text().to_string();
    if vd.is_empty() {
        vd = crate::config::load(&app.cache.join("state.json"))["visitor_data"]
            .text()
            .to_string();
    }
    let mut vis_client = obj!(
        "clientName" => "VISIONOS",
        "clientVersion" => VISIONOS_VERSION,
        "deviceMake" => "Apple",
        "deviceModel" => "RealityDevice17,1",
        "osName" => "visionOS",
        "osVersion" => "26.5.23O471",
        "hl" => app.lang,
        "gl" => gl,
    );
    if !vd.is_empty() {
        vis_client.set("visitorData", vd.as_str());
    }
    let vis_body = obj!(
        "context" => obj!("client" => vis_client),
        "videoId" => video_id,
        "contentCheckOk" => true,
        "racyCheckOk" => true,
    );
    let vis_root = post_player(
        app,
        "101",
        VISIONOS_VERSION,
        VISIONOS_UA,
        &vis_body,
        (!vd.is_empty()).then_some(vd.as_str()),
    )?;
    if vis_root["playabilityStatus"]["status"].text() != "OK" {
        return None;
    }
    let vis_hls = vis_root["streamingData"]["hlsManifestUrl"].text();
    let m3u8 = fetch_manifest(vis_hls, VISIONOS_UA)?;
    match parse_hls_pt_audio(&m3u8) {
        Ok(Some(pt_audio_url)) => Some(DirectStream {
            video_url: selected.video_url,
            audio_url: pt_audio_url,
            user_agent: VISIONOS_UA.to_string(),
            is_live: false,
        }),
        Ok(None) => Some(DirectStream {
            video_url: selected.video_url,
            audio_url: selected.audio_url,
            user_agent: IOS_PRODUCER_UA.to_string(),
            is_live: false,
        }),
        Err(()) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_search_videos_live_and_continuation() {
        let sample = br#"{
          "contents": {
            "twoColumnSearchResultsRenderer": {
              "primaryContents": {
                "sectionListRenderer": {
                  "contents": [
                    {
                      "itemSectionRenderer": {
                        "contents": [
                          {
                            "videoRenderer": {
                              "videoId": "dQw4w9WgXcQ",
                              "title": {"runs": [{"text": "Hello "}, {"text": "Rust"}]},
                              "ownerText": {"runs": [{"text": "Canal A", "navigationEndpoint": {"browseEndpoint": {"browseId": "UC1234567890123456789012"}}}]},
                              "lengthText": {"simpleText": "03:32"},
                              "viewCountText": {"simpleText": "1.234.567 visualiza\u00e7\u00f5es"},
                              "publishedTimeText": {"simpleText": "h\u00e1 2 dias"},
                              "thumbnail": {"thumbnails": [
                                {"url": "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg", "width": 480},
                                {"url": "https://i.ytimg.com/vi/dQw4w9WgXcQ/hq720.jpg", "width": 1280}
                              ]}
                            }
                          },
                          {
                            "videoRenderer": {
                              "videoId": "22222222222",
                              "title": {"simpleText": "Live Stream"},
                              "badges": [{"metadataBadgeRenderer": {"style": "BADGE_STYLE_TYPE_LIVE_NOW"}}],
                              "viewCountText": {"runs": [{"text": "500"}, {"text": " watching"}]},
                              "thumbnail": {"thumbnails": [{"url": "https://i.ytimg.com/vi/22222222222/hqdefault.jpg", "width": 480}]}
                            }
                          }
                        ]
                      }
                    },
                    {
                      "continuationItemRenderer": {
                        "continuationEndpoint": {
                          "continuationCommand": {"token": "TOK_PAGE_2"}
                        }
                      }
                    }
                  ]
                }
              }
            }
          }
        }"#;
        let root = Value::parse(sample).unwrap();
        let mut entries = Vec::new();
        let mut cont = None;
        collect_videos(&root, "", "", true, &mut entries, &mut cont);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0]["id"].text(), "dQw4w9WgXcQ");
        assert_eq!(entries[0]["title"].text(), "Hello Rust");
        assert_eq!(entries[0]["channel"].text(), "Canal A");
        assert_eq!(entries[0]["channel_id"].text(), "UC1234567890123456789012");
        assert_eq!(entries[0]["duration_string"].text(), "03:32");
        assert_eq!(entries[0]["view_count"].num(), 1_234_567);
        assert_eq!(entries[0]["published_text"].text(), "há 2 dias");
        assert_eq!(
            entries[0]["thumb_url"].text(),
            "https://i.ytimg.com/vi/dQw4w9WgXcQ/hq720.jpg"
        );
        assert_eq!(entries[1]["id"].text(), "22222222222");
        assert_eq!(entries[1]["live_status"].text(), "is_live");
        assert_eq!(entries[1]["view_count"].num(), 500);
        assert_eq!(cont.as_deref(), Some("TOK_PAGE_2"));
    }

    #[test]
    fn parses_channel_renderers_and_subscriber_handles() {
        let sample = br#"{"contents":[
          {"channelRenderer":{
            "channelId":"UC1234567890123456789012",
            "title":{"simpleText":"Meu Canal"},
            "navigationEndpoint":{"browseEndpoint":{"canonicalBaseUrl":"/@meucanal"}}
          }},
          {"channelRenderer":{
            "channelId":"UC9999999999999999999999",
            "title":{"simpleText":"Caz\u00e9TV"},
            "subscriberCountText":{"simpleText":"@CazeTV"},
            "navigationEndpoint":{"browseEndpoint":{"canonicalBaseUrl":"/channel/UC9999999999999999999999"}},
            "ownerBadges":[{"metadataBadgeRenderer":{"style":"BADGE_STYLE_TYPE_VERIFIED"}}]
          }}
        ]}"#;
        let root = Value::parse(sample).unwrap();
        let mut channels = Vec::new();
        collect_channels(&root, &mut channels);
        assert_eq!(channels.len(), 2);
        assert_eq!(channels[0]["channel_id"].text(), "UC1234567890123456789012");
        assert_eq!(channels[0]["uploader_id"].text(), "@meucanal");
        assert!(!channels[0]["verified"].yes());
        assert_eq!(channels[1]["uploader_id"].text(), "@CazeTV");
        assert!(channels[1]["verified"].yes());
    }

    #[test]
    fn parses_abbreviated_views_lockup_and_executor_continuations() {
        assert_eq!(parse_count_str("450 mil visualizações"), Some(450_000));
        assert_eq!(parse_count_str("1,2 mi de visualizações"), Some(1_200_000));
        assert_eq!(parse_count_str("1.250 assistindo agora"), Some(1_250));
        assert_eq!(parse_count_str("12.3K views"), Some(12_300));
        assert_eq!(parse_count_str("1,4 k vues"), Some(1_400));
        assert_eq!(parse_count_str("sem visualizações"), Some(0));

        let lockup = r#"{
          "metadata": {"channelMetadataRenderer": {"title": "Manual do Mundo"}},
          "contents": [
            {
              "lockupViewModel": {
                "contentId": "abcdefghijk",
                "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
                "metadata": {
                  "lockupMetadataViewModel": {
                    "title": {"content": "Novo formato"},
                    "metadata": {
                      "contentMetadataViewModel": {
                        "metadataRows": [
                          {"metadataParts": [
                            {"text": {"content": "250 mil visualizações"}},
                            {"text": {"content": "há 3 horas"}}
                          ]}
                        ]
                      }
                    }
                  }
                },
                "contentImage": {
                  "thumbnailViewModel": {
                    "image": {"sources": [{"url": "https://i.ytimg.com/vi/abcdefghijk/hq720.jpg", "width": 1280}]},
                    "overlays": [{"thumbnailOverlayBadgeViewModel": {"thumbnailBadges": [{"thumbnailBadgeViewModel": {"text": "12:08"}}]}}]
                  }
                }
              }
            },
            {
              "continuationItemRenderer": {
                "continuationEndpoint": {
                  "commandExecutorCommand": {
                    "commands": [
                      {"clickTrackingParams": "abc"},
                      {"continuationCommand": {"token": "TOK_EXEC_3"}}
                    ]
                  }
                }
              }
            }
          ]
        }"#
        .as_bytes();
        let root = Value::parse(lockup).unwrap();
        let page = parse_browse_root(&root, "@manualdomundo", "UC1111111111111111111111");
        assert_eq!(page.channel_title.as_deref(), Some("Manual do Mundo"));
        assert_eq!(page.entries.len(), 1);
        assert_eq!(page.entries[0]["id"].text(), "abcdefghijk");
        assert_eq!(page.entries[0]["channel"].text(), "Manual do Mundo");
        assert_eq!(page.entries[0]["duration_string"].text(), "12:08");
        assert_eq!(page.entries[0]["view_count"].num(), 250_000);
        assert_eq!(page.entries[0]["published_text"].text(), "há 3 horas");
        assert_eq!(page.continuation.as_deref(), Some("TOK_EXEC_3"));
    }

    #[test]
    fn decodes_sp_params() {
        assert_eq!(decode_sp("EgIIAg%3D%3D"), "EgIIAg==");
        assert_eq!(decode_sp("CAMSAhAB"), "CAMSAhAB");
    }

    #[test]
    fn selects_adaptive_mp4_and_flags_foreign_dub_lookup_in_portuguese() {
        let native_pt = Value::parse(
            r#"{
              "playabilityStatus": {"status": "OK"},
              "streamingData": {
                "adaptiveFormats": [
                  {"url": "https://example.org/v_av1.mp4", "mimeType": "video/mp4; codecs=\"av01.0.08M.08\"", "height": 1080, "fps": 30, "bitrate": 3000000},
                  {"url": "https://example.org/v_4k.webm", "mimeType": "video/webm; codecs=\"vp9\"", "height": 2160, "fps": 60, "bitrate": 15000000},
                  {"url": "https://example.org/v_1080_vp9.webm", "mimeType": "video/webm; codecs=\"vp9\"", "height": 1080, "fps": 30, "bitrate": 4000000},
                  {"url": "https://example.org/v_1080_h264.mp4", "mimeType": "video/mp4; codecs=\"avc1.640028\"", "height": 1080, "fps": 30, "bitrate": 3800000},
                  {"url": "https://example.org/a_en.m4a", "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"", "bitrate": 160000, "audioTrack": {"id": "en-US.10", "displayName": "English", "audioIsDefault": false}},
                  {"url": "https://example.org/a_pt_desc.m4a", "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"", "bitrate": 192000, "audioTrack": {"id": "pt-BR-desc.5", "displayName": "Português (audiodescrição)", "audioIsDefault": false}},
                  {"url": "https://example.org/a_pt_drc.m4a", "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"", "bitrate": 140000, "isDrc": true, "audioTrack": {"id": "pt-BR.4", "displayName": "Português (BR)", "audioIsDefault": true}},
                  {"url": "https://example.org/a_pt_clean.m4a", "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"", "bitrate": 131000, "audioTrack": {"id": "pt-BR.4", "displayName": "Português (BR)", "audioIsDefault": true}}
                ]
              }
            }"#
            .as_bytes(),
        )
        .unwrap();
        let sel = select_adaptive_streams(&native_pt, "pt", false).unwrap();
        assert_eq!(sel.video_url, "https://example.org/v_1080_h264.mp4");
        assert_eq!(sel.audio_url, "https://example.org/a_pt_clean.m4a");
        assert!(!sel.needs_pt_dub_lookup);

        let foreign_multi = Value::parse(
            br#"{
              "playabilityStatus": {"status": "OK"},
              "streamingData": {
                "adaptiveFormats": [
                  {"url": "https://example.org/v1080.mp4", "mimeType": "video/mp4; codecs=\"avc1.640028\"", "height": 1080, "fps": 24, "bitrate": 4000000},
                  {"url": "https://example.org/a_en.m4a", "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"", "bitrate": 130000, "audioTrack": {"id": "en-US.4", "displayName": "English original", "audioIsDefault": true}}
                ]
              }
            }"#,
        )
        .unwrap();
        let pt_sel = select_adaptive_streams(&foreign_multi, "pt", false).unwrap();
        assert!(pt_sel.needs_pt_dub_lookup);
        let en_sel = select_adaptive_streams(&foreign_multi, "en", false).unwrap();
        assert!(!en_sel.needs_pt_dub_lookup);
        let aud_only = select_adaptive_streams(&foreign_multi, "en", true).unwrap();
        assert!(aud_only.video_url.is_empty());
        assert_eq!(aud_only.audio_url, "https://example.org/a_en.m4a");
    }

    #[test]
    fn parses_hls_portuguese_dub_and_live_manifests() {
        let m3u8 = r#"#EXTM3U
#EXT-X-MEDIA:URI="https://manifest.googlevideo.com/sub_pt.vtt",TYPE=SUBTITLES,GROUP-ID="vtt",LANGUAGE="pt",NAME="Português"
#EXT-X-MEDIA:URI="https://manifest.googlevideo.com/en_234.m3u8",TYPE=AUDIO,GROUP-ID="234",LANGUAGE="en",NAME="English",DEFAULT=YES
#EXT-X-MEDIA:URI="https://manifest.googlevideo.com/pt_desc_234.m3u8",TYPE=AUDIO,GROUP-ID="234",LANGUAGE="pt-desc",NAME="Português descriptive",DEFAULT=NO
#EXT-X-MEDIA:URI="https://manifest.googlevideo.com/pt_233.m3u8",TYPE=AUDIO,GROUP-ID="233",LANGUAGE="pt",NAME="Português - dubbed",DEFAULT=NO
#EXT-X-MEDIA:URI="https://manifest.googlevideo.com/pt_234.m3u8",TYPE=AUDIO,GROUP-ID="234",LANGUAGE="pt",NAME="Português - dubbed",DEFAULT=NO
#EXT-X-STREAM-INF:BANDWIDTH=300000,CODECS="avc1.4D4015,mp4a.40.5",RESOLUTION=426x240,AUDIO="233"
https://manifest.googlevideo.com/v240.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=4700000,CODECS="avc1.640028,mp4a.40.2",RESOLUTION=1920x1080,AUDIO="234"
https://manifest.googlevideo.com/v1080.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=9000000,CODECS="av01.0.08M.08,mp4a.40.2",RESOLUTION=1920x1080,AUDIO="234"
https://manifest.googlevideo.com/v1080_av1.m3u8
"#;
        assert_eq!(
            parse_hls_pt_audio(m3u8),
            Ok(Some("https://manifest.googlevideo.com/pt_234.m3u8".into()))
        );
        assert_eq!(
            parse_hls_live_stream(m3u8, false).as_deref(),
            Some("https://manifest.googlevideo.com/v1080.m3u8")
        );
        assert_eq!(
            parse_hls_live_stream(m3u8, true).as_deref(),
            Some("https://manifest.googlevideo.com/en_234.m3u8")
        );

        let no_pt = r#"#EXTM3U
#EXT-X-MEDIA:URI="https://manifest.googlevideo.com/en_234.m3u8",TYPE=AUDIO,GROUP-ID="234",LANGUAGE="en",NAME="English",DEFAULT=YES
"#;
        assert_eq!(parse_hls_pt_audio(no_pt), Ok(None));
        assert_eq!(parse_hls_pt_audio("#EXTM3U\n"), Err(()));
    }

    #[test]
    fn parses_shorts_lockup_upcoming_and_popular_chip() {
        assert!(is_upcoming_text("Em breve"));
        assert!(is_upcoming_text("Programado para 29/12/2026"));
        assert!(is_upcoming_text("Planifié pour demain"));
        assert!(!is_upcoming_text("há 3 horas"));

        let shorts_and_chip = r#"{
          "contents": {
            "twoColumnBrowseResultsRenderer": {
              "tabs": [{
                "tabRenderer": {
                  "selected": true,
                  "content": {
                    "richGridRenderer": {
                      "header": {
                        "feedFilterChipBarRenderer": {
                          "contents": [
                            {"chipCloudChipRenderer": {"text": {"simpleText": "Enviados recentemente"}, "navigationEndpoint": {"continuationCommand": {"token": "TOK_LATEST"}}}},
                            {"chipCloudChipRenderer": {"text": {"simpleText": "Em alta"}, "navigationEndpoint": {"continuationCommand": {"token": "TOK_POPULAR"}}}}
                          ]
                        }
                      },
                      "contents": [
                        {"richItemRenderer": {"content": {"shortsLockupViewModel": {
                          "onTap": {"innertubeCommand": {"reelWatchEndpoint": {"videoId": "Sh0rtVid123"}}},
                          "overlayMetadata": {
                            "primaryText": {"content": "Short em Rust"},
                            "secondaryText": {"content": "1,5 mi de visualizações"}
                          },
                          "thumbnail": {"sources": [{"url": "https://i.ytimg.com/vi/Sh0rtVid123/oar2.jpg", "width": 720}]}
                        }}}},
                        {"richItemRenderer": {"content": {"videoRenderer": {
                          "videoId": "Upc0ming123",
                          "title": {"simpleText": "Live Agendada"},
                          "upcomingEventData": {"startTime": "1890000000"}
                        }}}}
                      ]
                    }
                  }
                }
              }]
            }
          }
        }"#
        .as_bytes();
        let root = Value::parse(shorts_and_chip).unwrap();
        assert_eq!(
            find_popular_chip_token(&root).as_deref(),
            Some("TOK_POPULAR")
        );
        let page = parse_browse_root(&root, "Canal Teste", "UC1234567890123456789012");
        assert_eq!(page.entries.len(), 2);
        assert_eq!(page.entries[0]["id"].text(), "Sh0rtVid123");
        assert_eq!(page.entries[0]["view_count"].num(), 1_500_000);
        assert_eq!(page.entries[1]["id"].text(), "Upc0ming123");
        assert_eq!(page.entries[1]["live_status"].text(), "is_upcoming");
    }
}
