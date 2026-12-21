//! Direct YouTube InnerTube JSON client (no Python, no yt-dlp for search/channels).
use crate::config::App;
use crate::json::Value;
use crate::terminal::clean;
use crate::youtube::valid_id;
use std::io::{Read, Write};
use std::process::{Command, Stdio};

const CLIENT_VERSION: &str = "2.20250101.00.00";
const USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const VIDEOS_TAB_PARAMS: &str = "EgZ2aWRlb3PyBgQKAjoA";
const CHANNEL_SEARCH_PARAMS: &str = "EgZzZWFyY2jyBgQKAloA";
const CHANNEL_FILTER_PARAMS: &str = "EgIQAg==";

pub enum Error {
    Network(String),
    Api,
}

pub struct Page {
    pub entries: Vec<Value>,
    pub continuation: Option<String>,
}

fn client_context(app: &App) -> Value {
    obj!(
        "client" => obj!(
            "clientName" => "WEB",
            "clientVersion" => CLIENT_VERSION,
            "hl" => app.lang,
            "gl" => app.tr("US", "FR", "BR"),
        )
    )
}

fn accept_language(app: &App) -> &'static str {
    app.tr(
        "en-US,en;q=0.9",
        "fr-FR,fr;q=0.9,en;q=0.4",
        "pt-BR,pt;q=0.9,en;q=0.4",
    )
}

fn post(app: &App, endpoint: &str, body: &Value) -> Result<Value, Error> {
    let url = format!("https://www.youtube.com/youtubei/v1/{endpoint}?prettyPrint=false");
    let payload = format!("{body}");
    let mut child = Command::new("curl")
        .args([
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
            "-X",
            "POST",
            "--data-binary",
            "@-",
            &url,
        ])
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

fn best_thumb(v: &Value) -> String {
    let mut best_url = "";
    let mut best_width = 0u64;
    for t in v["thumbnail"]["thumbnails"].list() {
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

fn length_text(v: &Value) -> String {
    let direct = text_of(&v["lengthText"]);
    if !direct.is_empty() {
        return direct;
    }
    for overlay in v["thumbnailOverlays"].list() {
        let r = &overlay["thumbnailOverlayTimeStatusRenderer"];
        if r["style"].text() == "DEFAULT" {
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

fn parse_views(v: &Value) -> (Value, String) {
    let raw = text_of(&v["viewCountText"]);
    let short = text_of(&v["shortViewCountText"]);
    let candidate = if raw.is_empty() { &short } else { &raw };
    let lower = candidate.to_lowercase();
    if lower.is_empty() {
        return (Value::Null, String::new());
    }
    if lower.contains("no view") || lower.contains("aucune vue") || lower.contains("sem visualiza")
    {
        return (Value::from(0u64), "0".into());
    }
    if let Some((num_part, _)) = candidate.rsplit_once(' ') {
        let digits: String = num_part.chars().filter(char::is_ascii_digit).collect();
        if !digits.is_empty()
            && num_part
                .chars()
                .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | ' ' | '\u{a0}' | '\u{202f}'))
        {
            if let Ok(n) = digits.parse::<u64>() {
                return (Value::from(n), String::new());
            }
        }
    }
    (Value::Null, if short.is_empty() { raw } else { short })
}

fn video_from_renderer(v: &Value, default_channel: &str, default_cid: &str) -> Option<Value> {
    let id = v["videoId"].text();
    if !valid_id(id) {
        return None;
    }
    let title = text_of(&v["title"]);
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
        .first()
        .map(|r| r["navigationEndpoint"]["browseEndpoint"]["browseId"].text())
        .unwrap_or("")
        .to_string();
    if cid.is_empty() {
        cid = default_cid.to_string();
    }
    let live = is_live(v);
    let dur_str = if live { String::new() } else { length_text(v) };
    let (view_count, views_text) = parse_views(v);
    let published_text = text_of(&v["publishedTimeText"]);
    let thumb_url = best_thumb(v);
    let description = snippet_text(v);
    Some(obj!(
        "id" => id,
        "title" => title,
        "channel" => channel,
        "channel_id" => cid,
        "duration_string" => dur_str,
        "view_count" => view_count,
        "views_text" => views_text,
        "published_text" => published_text,
        "live_status" => if live { "is_live" } else { "" },
        "description" => description,
        "thumb_url" => thumb_url,
    ))
}

fn collect_videos(
    node: &Value,
    default_channel: &str,
    default_cid: &str,
    out: &mut Vec<Value>,
    continuation: &mut Option<String>,
) {
    match node {
        Value::Object(map) => {
            if let Some(vr) = map.get("videoRenderer") {
                if let Some(entry) = video_from_renderer(vr, default_channel, default_cid) {
                    out.push(entry);
                }
                return;
            }
            if let Some(cir) = map.get("continuationItemRenderer") {
                if continuation.is_none() {
                    let token = cir["continuationEndpoint"]["continuationCommand"]["token"].text();
                    if !token.is_empty() {
                        *continuation = Some(token.to_string());
                    }
                }
                return;
            }
            for (k, val) in map {
                if matches!(
                    k.as_str(),
                    "secondaryContents" | "adSlotRenderer" | "reelShelfRenderer" | "trackingParams"
                ) {
                    continue;
                }
                collect_videos(val, default_channel, default_cid, out, continuation);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_videos(item, default_channel, default_cid, out, continuation);
            }
        }
        _ => {}
    }
}

fn collect_channels(node: &Value, out: &mut Vec<Value>) {
    match node {
        Value::Object(map) => {
            if let Some(cr) = map.get("channelRenderer") {
                let id = cr["channelId"].text();
                if id.starts_with("UC") {
                    let title = text_of(&cr["title"]);
                    let handle = cr["navigationEndpoint"]["browseEndpoint"]["canonicalBaseUrl"]
                        .text()
                        .trim_start_matches('/');
                    out.push(obj!(
                        "id" => id,
                        "channel_id" => id,
                        "title" => title.as_str(),
                        "channel" => title,
                        "uploader_id" => handle,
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

pub fn decode_sp(sp: &str) -> String {
    sp.replace("%3D", "=").replace("%3d", "=")
}

pub fn search_page(
    app: &App,
    query: &str,
    sp_encoded: &str,
    continuation: Option<&str>,
) -> Result<Page, Error> {
    let mut body = obj!("context" => client_context(app));
    if let Some(token) = continuation {
        body.set("continuation", token);
    } else {
        body.set("query", query);
        if !sp_encoded.is_empty() {
            body.set("params", decode_sp(sp_encoded));
        }
    }
    let root = post(app, "search", &body)?;
    let mut entries = Vec::new();
    let mut next = None;
    collect_videos(&root, "", "", &mut entries, &mut next);
    Ok(Page {
        entries,
        continuation: next,
    })
}

pub fn channel_browse_page(
    app: &App,
    chan: &Value,
    term: &str,
    continuation: Option<&str>,
) -> Result<Page, Error> {
    let cid = chan["id"].text();
    let ctitle = chan["title"].text();
    let mut body = obj!("context" => client_context(app));
    if let Some(token) = continuation {
        body.set("continuation", token);
    } else {
        if cid.is_empty() {
            return Err(Error::Api);
        }
        body.set("browseId", cid);
        if term.is_empty() {
            body.set("params", VIDEOS_TAB_PARAMS);
        } else {
            body.set("params", CHANNEL_SEARCH_PARAMS);
            body.set("query", term);
        }
    }
    let root = post(app, "browse", &body)?;
    let mut entries = Vec::new();
    let mut next = None;
    collect_videos(&root, ctitle, cid, &mut entries, &mut next);
    Ok(Page {
        entries,
        continuation: next,
    })
}

pub fn resolve_handle(app: &App, handle: &str) -> Result<Option<(String, String)>, Error> {
    let url = format!("https://www.youtube.com/{handle}");
    let body = obj!("context" => client_context(app), "url" => url);
    let root = post(app, "navigation/resolve_url", &body)?;
    let id = root["endpoint"]["browseEndpoint"]["browseId"].text();
    if id.starts_with("UC") && id.len() == 24 {
        Ok(Some((id.to_string(), handle.to_string())))
    } else {
        Ok(None)
    }
}

pub fn search_channels(app: &App, term: &str) -> Result<Vec<Value>, Error> {
    let body = obj!(
        "context" => client_context(app),
        "query" => term,
        "params" => CHANNEL_FILTER_PARAMS,
    );
    let root = post(app, "search", &body)?;
    let mut channels = Vec::new();
    collect_channels(&root, &mut channels);
    Ok(channels)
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
        collect_videos(&root, "", "", &mut entries, &mut cont);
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
        assert_eq!(cont.as_deref(), Some("TOK_PAGE_2"));
    }

    #[test]
    fn parses_channel_renderers() {
        let sample = br#"{"contents":[{"channelRenderer":{
            "channelId":"UC1234567890123456789012",
            "title":{"simpleText":"Meu Canal"},
            "navigationEndpoint":{"browseEndpoint":{"canonicalBaseUrl":"/@meucanal"}}
        }}]}"#;
        let root = Value::parse(sample).unwrap();
        let mut channels = Vec::new();
        collect_channels(&root, &mut channels);
        assert_eq!(channels.len(), 1);
        assert_eq!(channels[0]["channel_id"].text(), "UC1234567890123456789012");
        assert_eq!(channels[0]["uploader_id"].text(), "@meucanal");
    }

    #[test]
    fn decodes_sp_params() {
        assert_eq!(decode_sp("EgIIAg%3D%3D"), "EgIIAg==");
        assert_eq!(decode_sp("CAMSAhAB"), "CAMSAhAB");
    }
}
