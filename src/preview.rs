use crate::config::{atomic, unique, App};
mod panes;
use crate::json::Value;
use crate::terminal::RESET;
use crate::youtube::valid_id;
pub use panes::{local_date, video, Pane};
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::thread;

fn valid_thumb_url(url: &str) -> bool {
    (url.starts_with("https://i.ytimg.com/") || url.starts_with("https://i9.ytimg.com/"))
        && !url.bytes().any(|b| b < 0x20 || b == b'"' || b == b'\\')
}

fn valid_jpeg(bytes: &[u8]) -> bool {
    bytes.len() > 1000 && bytes.starts_with(&[0xff, 0xd8])
}

fn curl_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn candidate_urls(id: &str, preferred: Option<&str>) -> Vec<String> {
    let mut urls = Vec::with_capacity(3);
    if let Some(url) = preferred.filter(|u| valid_thumb_url(u)) {
        urls.push(url.to_string());
    }
    let hq = format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg");
    if !urls.iter().any(|u| u == &hq) {
        urls.push(hq);
    }
    let mq = format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg");
    if !urls.iter().any(|u| u == &mq) {
        urls.push(mq);
    }
    urls
}

pub fn thumbnail_with_url(app: &App, id: &str, preferred: Option<&str>) -> Option<PathBuf> {
    if !valid_id(id) {
        return None;
    }
    let dest = app.cache.join("thumbs_hd").join(format!("{id}.jpg"));
    if dest.metadata().is_ok_and(|m| m.len() > 1000) {
        return Some(dest);
    }
    for url in candidate_urls(id, preferred) {
        let output = Command::new("curl")
            .args([
                "-q",
                "-fsSL",
                "-4",
                "--connect-timeout",
                "4",
                "--max-time",
                "4",
                "--max-filesize",
                "8000000",
            ])
            .arg(&url)
            .output()
            .ok()?;
        if output.status.success() && valid_jpeg(&output.stdout) {
            atomic(&dest, &output.stdout).ok()?;
            return Some(dest);
        }
    }
    None
}

pub fn thumbnail(app: &App, id: &str) -> Option<PathBuf> {
    thumbnail_with_url(app, id, None)
}

fn download_batch(dir: &Path, jobs: &[(String, String)]) -> Vec<String> {
    if jobs.is_empty() {
        return Vec::new();
    }
    let mut cfg = String::new();
    let mut staged = Vec::with_capacity(jobs.len());
    for (id, url) in jobs {
        if !valid_id(id) || !valid_thumb_url(url) {
            continue;
        }
        let tmp = dir.join(format!(".omayt-thumb-{id}-{}.jpg", unique()));
        let tmp_str = tmp.to_string_lossy();
        cfg.push_str(&format!(
            "url = \"{}\"\noutput = \"{}\"\n",
            curl_escape(url),
            curl_escape(&tmp_str)
        ));
        staged.push((id.clone(), tmp));
    }
    if staged.is_empty() {
        return Vec::new();
    }
    let spawned = Command::new("curl")
        .args([
            "-q",
            "--parallel",
            "--parallel-max",
            "6",
            "-fsS",
            "-4",
            "--connect-timeout",
            "4",
            "--max-time",
            "6",
            "--max-filesize",
            "8000000",
            "-K",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    if let Ok(mut child) = spawned {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(cfg.as_bytes());
        }
        let _ = child.wait();
    }
    let mut failed = Vec::new();
    for (id, tmp) in staged {
        let dest = dir.join(format!("{id}.jpg"));
        let ok = fs::read(&tmp).ok().is_some_and(|bytes| valid_jpeg(&bytes));
        if ok {
            let _ = fs::rename(&tmp, &dest);
        } else {
            let _ = fs::remove_file(&tmp);
            failed.push(id);
        }
    }
    failed
}

pub fn prefetch_items(app: &App, items: &[(String, String)]) {
    let dir = app.cache.join("thumbs_hd");
    let _ = fs::create_dir_all(&dir);
    let mut first = Vec::new();
    let mut first_urls = std::collections::HashMap::new();
    for (id, url) in items {
        if !valid_id(id)
            || dir
                .join(format!("{id}.jpg"))
                .metadata()
                .is_ok_and(|m| m.len() > 1000)
        {
            continue;
        }
        let chosen = if valid_thumb_url(url) {
            url.clone()
        } else {
            format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg")
        };
        if first_urls.insert(id.clone(), chosen.clone()).is_none() {
            first.push((id.clone(), chosen));
        }
    }
    let failed = download_batch(&dir, &first);
    // Retry failed items once with hqdefault.jpg if their initial URL was different.
    let retry: Vec<(String, String)> = failed
        .into_iter()
        .filter_map(|id| {
            let hq = format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg");
            (first_urls.get(&id) != Some(&hq)).then_some((id, hq))
        })
        .collect();
    if !retry.is_empty() {
        let _ = download_batch(&dir, &retry);
    }
}

pub fn prefetch(app: &App, ids: &[String]) {
    let items: Vec<(String, String)> = ids.iter().map(|id| (id.clone(), String::new())).collect();
    prefetch_items(app, &items);
}

pub fn background(app: &App, videos: &[Value]) {
    if videos.is_empty() || env::var_os("OMAYT_NO_PREFETCH").is_some() {
        return;
    }
    let items: Vec<(String, String)> = videos
        .iter()
        .take(60)
        .map(|v| {
            (
                v["id"].text().to_string(),
                v["thumb_url"].text().to_string(),
            )
        })
        .collect();
    let app = app.clone();
    thread::spawn(move || prefetch_items(&app, &items));
}

fn valid_sixel(bytes: &[u8]) -> bool {
    bytes.len() > 16 && bytes.starts_with(b"\x1bPq") && bytes.ends_with(b"\x1b\\\n")
}

fn sixel_cache_path(path: &Path, tag: &str) -> Option<PathBuf> {
    let dir_name = path.parent()?.file_name()?.to_str()?;
    if !matches!(dir_name, "thumbs_hd" | "library_covers") {
        return None;
    }
    let stem = path.file_stem()?.to_str()?;
    Some(path.with_file_name(format!("{stem}.{tag}.sixel")))
}

fn sixel_palette() -> &'static [u8] {
    static PALETTE: OnceLock<Vec<u8>> = OnceLock::new();
    PALETTE.get_or_init(|| {
        let mut p = Vec::with_capacity(4096);
        for c in 0..256 {
            let _ = write!(
                p,
                "#{c};2;{};{};{}",
                (c >> 5) * 100 / 7,
                ((c >> 2) & 7) * 100 / 7,
                (c & 3) * 100 / 3
            );
        }
        p
    })
}

// Each sixel holds a column of six bits for one palette entry.
// Use the same 3/3/2-bit RGB layout as FFmpeg's rgb8.
fn encode(width: usize, pixels: &[u8]) -> io::Result<Vec<u8>> {
    if width == 0 || width > 1600 || pixels.is_empty() || pixels.len() % width != 0 {
        return Err(io::Error::other("Sixel dimensions"));
    }
    let mut out = Vec::with_capacity(pixels.len() / 2 + 4096);
    write!(out, "\x1bPq\"1;1;{width};{}", pixels.len() / width)?;
    out.extend_from_slice(sixel_palette());
    let mut masks = vec![0u8; width * 256];
    for (band, rows) in pixels.chunks(width * 6).enumerate() {
        if band > 0 {
            out.push(b'-');
        }
        let mut ends = [0usize; 256];
        for (y, row) in rows.chunks(width).enumerate() {
            for (x, &pixel) in row.iter().enumerate() {
                let c = pixel as usize;
                masks[c * width + x] |= 1 << y;
                ends[c] = ends[c].max(x + 1);
            }
        }
        for (c, end) in ends.into_iter().enumerate() {
            if end == 0 {
                continue;
            }
            write!(out, "$#{c}")?;
            let line = &mut masks[c * width..c * width + end];
            let mut x = 0;
            while x < end {
                let start = x;
                let code = line[x] + 63;
                while x < end && line[x] == line[start] && x - start < 255 {
                    x += 1;
                }
                let count = x - start;
                if count > 3 {
                    write!(out, "!{count}")?;
                    out.push(code);
                } else {
                    out.resize(out.len() + count, code);
                }
            }
            line.fill(0);
        }
    }
    out.extend_from_slice(b"\x1b\\\n");
    Ok(out)
}

pub fn sixel(path: &Path, width: usize, max_height: usize) -> io::Result<()> {
    let width = width.clamp(8, 1280);
    let cache = sixel_cache_path(path, &format!("fit-{width}x{max_height}"));
    if let Some(ref file) = cache {
        if let Ok(bytes) = fs::read(file) {
            if valid_sixel(&bytes) {
                return io::stdout().write_all(&bytes);
            }
        }
    }
    let filter = format!("scale={width}:-1:flags=lanczos");
    let pixels = rgb8(path, &filter)?;
    let height = pixels.len() / width;
    if height > max_height && width > 8 {
        let reduced = (width * max_height / height).clamp(8, width - 1);
        let filter = format!("scale={reduced}:-1:flags=lanczos");
        let encoded = encode(reduced, &rgb8(path, &filter)?)?;
        if let Some(ref file) = cache {
            let _ = atomic(file, &encoded);
        }
        return io::stdout().write_all(&encoded);
    }
    let encoded = encode(width, &pixels)?;
    if let Some(ref file) = cache {
        let _ = atomic(file, &encoded);
    }
    io::stdout().write_all(&encoded)
}

fn rgb8(path: &Path, filter: &str) -> io::Result<Vec<u8>> {
    let path = path.canonicalize()?;
    let output = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-protocol_whitelist",
            "file,pipe",
            "-i",
        ])
        .arg(&path)
        .args(["-frames:v", "1", "-vf"])
        .arg(filter)
        .args(["-pix_fmt", "rgb8", "-f", "rawvideo", "pipe:1"])
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other("ffmpeg"));
    }
    Ok(output.stdout)
}

fn thumbnail_sixel(path: &Path, max_width: usize, max_height: usize) -> io::Result<()> {
    let width = max_width.min(max_height * 16 / 9).clamp(1, 1280);
    let width = if width >= 32 { width / 32 * 32 } else { width };
    let height = (width * 9 / 16).max(1);
    let height = if height >= 6 { height / 6 * 6 } else { height };
    let cache = sixel_cache_path(path, &format!("{width}x{height}"));
    if let Some(ref file) = cache {
        if let Ok(bytes) = fs::read(file) {
            if valid_sixel(&bytes) {
                return io::stdout().write_all(&bytes);
            }
        }
    }
    let filter = format!("crop='min(iw,ih*16/9)':'min(ih,iw*9/16)',scale={width}:{height}:flags=lanczos,unsharp=3:3:0.65:3:3:0.0");
    let encoded = encode(width, &rgb8(path, &filter)?)?;
    if let Some(ref file) = cache {
        let _ = atomic(file, &encoded);
    }
    io::stdout().write_all(&encoded)
}

fn dimension(var: &str, fallback: usize) -> usize {
    env::var(var)
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(fallback)
        .clamp(4, 500)
}

pub fn image(path: &Path, preserve_aspect: bool) {
    let cols = dimension("FZF_PREVIEW_COLUMNS", 60) - 2;
    let lines = dimension("FZF_PREVIEW_LINES", 32);
    let rows = lines.saturating_sub(12).max(lines / 2);
    if env::var_os("KITTY_WINDOW_ID").is_some() || env::var_os("GHOSTTY_RESOURCES_DIR").is_some() {
        let result = Command::new("kitten")
            .args([
                "icat",
                "--clear",
                "--transfer-mode=memory",
                "--unicode-placeholder",
                "--scale-up",
                "--stdin=no",
            ])
            .arg(format!("--place={cols}x{rows}@0x0"))
            .arg(path)
            .output();
        if let Ok(o) = result {
            if o.status.success() && !o.stdout.is_empty() {
                let _ = io::stdout().write_all(&o.stdout);
                println!("{RESET}");
                return;
            }
        }
    }
    // Python's fallback cell size for previews without pixel geometry.
    let result = if preserve_aspect {
        sixel(path, cols * 11, rows * 22)
    } else {
        thumbnail_sixel(path, cols * 11, rows * 22)
    };
    if result.is_err() {
        let _ = Command::new("chafa")
            .args(["--scale", "max", "-s"])
            .arg(format!("{cols}x{rows}"))
            .arg(path)
            .stderr(Stdio::null())
            .status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sixel_bands() {
        let data = encode(4, &[0; 28]).unwrap();
        assert!(data.starts_with(b"\x1bPq\"1;1;4;7"));
        assert!(data.ends_with(b"$#0!4~-$#0!4@\x1b\\\n"));
    }
}
