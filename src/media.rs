use crate::config::{atomic, load, save, unique, App};
use crate::json::Value;
use crate::player::{format_for, AUDIO};
use crate::preview::thumbnail;
use crate::terminal::{check, clean, input};
use crate::youtube::{self, extract_id, valid_id, watch_url};
use std::collections::HashSet;
use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

pub fn kind(path: &Path) -> Option<&'static str> {
    match extension(path).as_str() {
        "mp4" | "webm" | "mkv" | "mov" | "m4v" => Some("video"),
        "mp3" | "m4a" | "flac" | "ogg" | "opus" | "wav" => Some("audio"),
        _ => None,
    }
}

fn scan_dir(
    dir: &Path,
    recurse: bool,
    visited_dirs: &mut HashSet<(u64, u64)>,
    files: &mut Vec<PathBuf>,
) {
    if let Ok(meta) = fs::metadata(dir) {
        if !visited_dirs.insert((meta.dev(), meta.ino())) {
            return;
        }
    }
    let Ok(iter) = fs::read_dir(dir) else {
        return;
    };
    for entry in iter.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if name.starts_with('.') || name.contains(".omayt_tmp") || name.contains(".part.") {
            continue;
        }
        // Follow valid symlinks and ignore broken symlinks or permission errors on individual entries.
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if meta.is_dir() && recurse {
            scan_dir(&path, false, visited_dirs, files);
        } else if meta.is_file() && kind(&path).is_some() {
            files.push(path);
        }
    }
}

pub fn files(app: &App) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    if app.downloads.is_dir() {
        let root = app
            .downloads
            .canonicalize()
            .unwrap_or_else(|_| app.downloads.clone());
        let mut visited = HashSet::new();
        scan_dir(&root, true, &mut visited, &mut files);
    }
    Ok(files)
}

fn stem_id(stem: &str) -> (&str, &str) {
    if let Some((title, suffix)) = stem.strip_suffix(']').and_then(|s| s.rsplit_once('[')) {
        if valid_id(suffix) {
            return (title.trim_end(), suffix);
        }
    }
    (stem, extract_id(stem).unwrap_or(""))
}

fn probe(path: &Path) -> io::Result<Value> {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_format",
            "-show_streams",
            "-show_chapters",
            "-of",
            "json",
        ])
        .arg(path)
        .output()?;
    if !out.status.success() {
        return Err(io::Error::other(clean(&String::from_utf8_lossy(
            &out.stderr,
        ))));
    }
    Value::parse(&out.stdout)
}

fn cover_stream(stream: &Value) -> bool {
    stream["disposition"]["attached_pic"].num() == 1
        || (stream["codec_type"].text() == "attachment"
            && stream["tags"]["mimetype"].text().starts_with("image/"))
}

fn metadata(path: &Path, data: &Value, stat: &fs::Metadata) -> Value {
    let format = &data["format"];
    let mut tags = Value::object();
    let (mut audio, mut video, mut resolution) = ("", "", String::new());
    let mut cover = Value::Null;
    let (mut cover_w, mut cover_h) = (0, 0);
    for s in data["streams"].list() {
        if cover_stream(s) {
            cover = s["index"].clone();
            cover_w = s["width"].num();
            cover_h = s["height"].num();
        } else {
            match s["codec_type"].text() {
                "audio" => audio = s["codec_name"].text(),
                "video" => {
                    video = s["codec_name"].text();
                    resolution = format!("{}×{}", s["width"].num(), s["height"].num());
                }
                _ => continue,
            }
            if let Value::Object(fields) = &s["tags"] {
                for (k, v) in fields {
                    tags.set(&k.to_lowercase(), v.clone());
                }
            }
        }
    }
    if let Value::Object(fields) = &format["tags"] {
        for (k, v) in fields {
            tags.set(&k.to_lowercase(), v.clone());
        }
    }
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let (fallback, mut id) = stem_id(stem);
    let url = tags.first(&["purl", "url", "webpage_url", "comment"]);
    if id.is_empty() {
        id = extract_id(url).unwrap_or("");
    }
    let title = tags["title"].text();
    let artist = tags.first(&["artist", "album_artist", "uploader", "channel"]);
    let class = if !video.is_empty() {
        "video"
    } else if !audio.is_empty() {
        "audio"
    } else {
        kind(path).unwrap_or("video")
    };
    obj!(
        "path" => path.to_string_lossy().into_owned(), "media_type" => class,
        "title" => clean(if title.is_empty() { fallback } else { title }), "artist" => clean(artist),
        "album" => clean(tags["album"].text()), "date" => clean(tags.first(&["date", "year", "creation_time"])),
        "description" => tags.first(&["description", "synopsis", "comment"]),
        "url" => if valid_id(id) { watch_url(id) } else if url.starts_with("https://") { url.into() } else { String::new() },
        "video_id" => id, "duration" => format["duration"].num(), "bit_rate" => format["bit_rate"].num(),
        "has_cover" => cover != Value::Null, "cover_stream_index" => cover,
        "cover_w" => cover_w, "cover_h" => cover_h, "square" => cover_w > 0 && cover_w == cover_h,
        "has_tags" => !title.is_empty() && !artist.is_empty(), "chapters_count" => data["chapters"].list().len(),
        "audio_codec" => audio, "video_codec" => video, "resolution" => resolution,
        "size" => stat.len(), "mtime" => stat.mtime().max(0) as u64,
        "signature" => signature(stat),
    )
}

fn signature(stat: &fs::Metadata) -> String {
    format!(
        "{}-{}-{}-{}",
        stat.ino(),
        stat.mtime(),
        stat.mtime_nsec(),
        stat.len()
    )
}

pub fn entries(app: &App) -> io::Result<Vec<Value>> {
    let cache_path = app.cache.join("rust_library_meta.json");
    let cache = load(&cache_path);
    let mut updated = Value::object();
    let mut entries = Vec::new();
    let mut pending = Vec::new();
    for path in files(app)? {
        let Ok(stat) = path.metadata() else {
            continue;
        };
        let key = path.to_string_lossy();
        let cached = &cache[key.as_ref()];
        if cached["signature"].text() == signature(&stat)
            && cached["path"].text() == key
            && cached["cover_w"] != Value::Null
        {
            entries.push(cached.clone());
        } else {
            pending.push((path, stat));
        }
    }
    for batch in pending.chunks(4) {
        std::thread::scope(|scope| {
            let jobs: Vec<_> = batch
                .iter()
                .map(|(p, stat)| {
                    scope.spawn(move || metadata(p, &probe(p).unwrap_or_default(), stat))
                })
                .collect();
            for job in jobs {
                entries.push(job.join().unwrap());
            }
        });
    }
    let mut active_sigs = HashSet::with_capacity(entries.len());
    for entry in &entries {
        active_sigs.insert(entry["signature"].text().to_string());
        updated.set(entry["path"].text(), entry.clone());
    }
    if cache != updated {
        save(&cache_path, &updated)?;
        prune_library_covers(&app.cache.join("library_covers"), &active_sigs);
    }
    Ok(entries)
}

fn prune_library_covers(covers_dir: &Path, active_sigs: &HashSet<String>) {
    if covers_dir.is_symlink() || !covers_dir.is_dir() {
        return;
    }
    let Ok(iter) = fs::read_dir(covers_dir) else {
        return;
    };
    for entry in iter.flatten() {
        let p = entry.path();
        let Some(ext) = p.extension().and_then(|s| s.to_str()) else {
            continue;
        };
        if !matches!(ext, "jpg" | "sixel") {
            continue;
        }
        let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        // Sixel cache files have stem "{signature}.{tag}"; JPEG covers have stem "{signature}".
        let base_sig = stem.split('.').next().unwrap_or(stem);
        if !active_sigs.contains(base_sig) {
            let _ = fs::remove_file(p);
        }
    }
}

pub fn cover(app: &App, entry: &Value) -> Option<PathBuf> {
    let path = Path::new(entry["path"].text());
    let stat = path.metadata().ok()?;
    let dest = app
        .cache
        .join("library_covers")
        .join(format!("{}.jpg", signature(&stat)));
    if dest.is_file() {
        return Some(dest);
    }
    if !entry["has_cover"].yes() && entry["media_type"].text() == "audio" {
        return None;
    }
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-nostdin", "-v", "error", "-i"]).arg(path);
    if entry["has_cover"].yes() {
        cmd.arg("-map")
            .arg(format!("0:{}", entry["cover_stream_index"].num()));
    }
    let out = cmd
        .args([
            "-frames:v",
            "1",
            "-c:v",
            "mjpeg",
            "-f",
            "image2pipe",
            "pipe:1",
        ])
        .output()
        .ok()?;
    if !out.status.success() || out.stdout.is_empty() {
        return None;
    }
    atomic(&dest, &out.stdout).ok()?;
    Some(dest)
}

struct Temporary(PathBuf);
impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn streams(data: &Value) -> Vec<String> {
    let mut types: Vec<_> = data["streams"]
        .list()
        .iter()
        .filter(|s| !cover_stream(s))
        .filter(|s| matches!(s["codec_type"].text(), "video" | "audio" | "subtitle"))
        .map(|s| format!("{}:{}", s["codec_type"].text(), s["codec_name"].text()))
        .collect();
    types.sort();
    types
}

/// Write beside the source and verify the new streams before exchanging the files.
fn remux(
    path: &Path,
    tags: &[(&str, String)],
    image: Option<&Path>,
    square: bool,
) -> io::Result<()> {
    if path.is_symlink() {
        return Err(io::Error::other("symlink"));
    }
    let before = path.metadata()?;
    let original = probe(path)?;
    let ext = extension(path);
    let tmp = Temporary(path.with_file_name(format!(".omayt_tmp_{}.{ext}", unique())));
    let crop = Temporary(path.with_file_name(format!(".omayt_tmp_{}.jpg", unique())));
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-v", "error", "-nostdin", "-n", "-i"]).arg(path);
    let image = image.filter(|_| {
        matches!(
            ext.as_str(),
            "mp3" | "m4a" | "flac" | "mp4" | "mov" | "m4v" | "mkv"
        )
    });
    if let Some(image) = image {
        let image = if square {
            check(
                Command::new("ffmpeg")
                    .args(["-nostdin", "-n", "-v", "error", "-i"])
                    .arg(image)
                    .args([
                        "-vf",
                        "crop='min(iw,ih)':'min(iw,ih)'",
                        "-frames:v",
                        "1",
                        "-q:v",
                        "2",
                    ])
                    .arg(&crop.0),
            )?;
            &crop.0
        } else {
            image
        };
        if ext != "mkv" {
            cmd.arg("-i").arg(image);
        }
        let mut videos = 0;
        let mut attachments = 0;
        for s in original["streams"]
            .list()
            .iter()
            .filter(|s| !cover_stream(s))
        {
            if s["codec_type"].text() == "data" && ext != "mkv" {
                continue;
            }
            if s["codec_type"].text() == "video" {
                videos += 1;
            }
            if s["codec_type"].text() == "attachment" {
                attachments += 1;
            }
            cmd.arg("-map").arg(format!("0:{}", s["index"].num()));
        }
        if ext == "mkv" {
            cmd.arg("-attach")
                .arg(image)
                .arg(format!("-metadata:s:t:{attachments}"))
                .arg("mimetype=image/jpeg")
                .arg(format!("-metadata:s:t:{attachments}"))
                .arg("filename=cover.jpg");
        } else {
            cmd.args(["-map", "1:v:0"])
                .arg(format!("-disposition:v:{videos}"))
                .arg("attached_pic");
            if ext == "mp3" {
                cmd.args(["-metadata:s:v:0", "comment=Cover (front)"]);
            }
        }
    } else {
        cmd.args(["-map", "0"]);
    }
    cmd.args(["-c", "copy", "-map_metadata", "0", "-map_chapters", "0"]);
    if ext == "mp3" {
        cmd.args(["-id3v2_version", "3"]);
    }
    if matches!(ext.as_str(), "m4a" | "mp4" | "m4v" | "mov") {
        cmd.args(["-movflags", "+faststart"]);
    }
    for (key, value) in tags {
        cmd.arg("-metadata").arg(format!("{key}={}", clean(value)));
    }
    check(cmd.arg(&tmp.0))?;
    let after = probe(&tmp.0)?;
    if streams(&after).is_empty()
        || streams(&after) != streams(&original)
        || after["chapters"].list().len() < original["chapters"].list().len()
        || ((image.is_some() || original["streams"].list().iter().any(cover_stream))
            && !after["streams"].list().iter().any(cover_stream))
        || signature(&path.metadata()?) != signature(&before)
    {
        return Err(io::Error::other("ffprobe · stream verification"));
    }
    fs::set_permissions(&tmp.0, before.permissions())?;
    fs::rename(&tmp.0, path)
}

pub fn edit(app: &App, item: &Value) -> io::Result<()> {
    println!(
        "{}",
        app.tr(
            "Enter keeps a field, - clears it",
            "Entrée conserve, - efface",
            "Enter mantém o campo, - limpa"
        )
    );
    let mut tags = Vec::new();
    for (key, label) in [
        ("title", app.tr("Title", "Titre", "Título")),
        ("artist", app.tr("Artist", "Artiste", "Artista")),
        ("album", app.tr("Album", "Album", "Álbum")),
        ("date", app.tr("Date", "Date", "Data")),
    ] {
        let s = input(&format!("{label} [{}]", clean(item[key].text())))?;
        if !s.is_empty() {
            tags.push((key, if s == "-" { String::new() } else { s }));
        }
    }
    if tags.is_empty() {
        return Ok(());
    }
    remux(Path::new(item["path"].text()), &tags, None, false)
}

pub fn repair(app: &App, item: &Value) -> io::Result<()> {
    let id = item["video_id"].text();
    if !valid_id(id) {
        return Err(io::Error::other(app.tr(
            "Missing YouTube ID",
            "Identifiant YouTube absent",
            "Sem ID do YouTube",
        )));
    }
    let url = watch_url(id);
    let data = youtube::info(app, &url, None)?;
    let mut tags = vec![("purl", url)];
    for (field, value) in [
        ("title", data.first(&["track", "title"])),
        ("artist", data.first(&["artist", "channel", "uploader"])),
        ("album", data.first(&["album", "channel", "uploader"])),
        ("date", data["upload_date"].text()),
    ] {
        if !value.is_empty() {
            tags.push((field, value.to_string()));
        }
    }
    let cover = thumbnail(app, id);
    remux(
        Path::new(item["path"].text()),
        &tags,
        cover.as_deref(),
        item["media_type"].text() == "audio",
    )
}

pub fn download(app: &App, url: &str) -> io::Result<bool> {
    println!(
        "{}  ·  {}",
        app.tr("Download", "Télécharger", "Baixar"),
        clean(&app.downloads.to_string_lossy())
    );
    let choice = input("[1] MP4 · 1080p   [2] MP3 · V0   [3] M4A · AAC   [q] ↩")?;
    if !matches!(choice.as_str(), "1" | "2" | "3") {
        return Ok(false);
    }
    fs::create_dir_all(&app.downloads)?;
    let dir = app.downloads.canonicalize()?;
    let record = Temporary(app.cache.join(format!("download-{}.txt", unique())));
    let mut cmd = youtube::yt(app);
    cmd.args(["--no-playlist", "--trim-filenames", "200", "-P"])
        .arg(&dir)
        .args([
            "-o",
            "%(title)s [%(id)s].%(ext)s",
            "--embed-metadata",
            "--embed-chapters",
            "--embed-thumbnail",
            "--convert-thumbnails",
            "jpg",
            "--parse-metadata",
            "%(artist,channel,uploader)s:%(meta_artist)s",
            "--parse-metadata",
            "%(track,title)s:%(meta_title)s",
            "--parse-metadata",
            "%(webpage_url)s:%(meta_purl)s",
            "--print-to-file",
            "after_move:filepath",
        ])
        .arg(&record.0);
    let audio = choice == "2" || choice == "3";
    if audio {
        cmd.arg("-f").arg(format_for(app.lang, AUDIO)).args([
            "-x",
            "--audio-format",
            if choice == "2" { "mp3" } else { "m4a" },
            "--audio-quality",
            "0",
            "--parse-metadata",
            "%(album,channel,uploader)s:%(meta_album)s",
            "--parse-metadata",
            "%(album_artist,artist,channel,uploader)s:%(meta_album_artist)s",
        ]);
    } else {
        let fmt = "bestvideo[height<=?1080][vcodec!^=av01]+bestaudio[acodec!^=opus]/bestvideo[height<=?1080][vcodec!^=av01]+bestaudio/best[vcodec!^=av01]/best";
        cmd.args(["-S", "vcodec:h264,acodec:aac", "-f"])
            .arg(format_for(app.lang, fmt))
            .args(["--merge-output-format", "mp4", "--remux-video", "mp4"]);
    }
    check(cmd.args(["--", url]))?;
    let paths = fs::read_to_string(&record.0).unwrap_or_default();
    for line in paths.lines() {
        let path = Path::new(line);
        if !audio || path.parent() != Some(dir.as_path()) || !path.is_file() || path.is_symlink() {
            continue;
        }
        let item = metadata(path, &probe(path)?, &path.metadata()?);
        if !item["square"].yes() {
            let image = cover(app, &item).or_else(|| thumbnail(app, item["video_id"].text()));
            if let Some(p) = image {
                remux(path, &[], Some(&p), true)?;
            }
        }
    }
    app.message(app.tr(
        "Download complete",
        "Téléchargement terminé",
        "Download concluído",
    ));
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn media_names() {
        assert_eq!(stem_id("Música [dQw4w9WgXcQ]"), ("Música", "dQw4w9WgXcQ"));
        assert_eq!(stem_id("Show [live]"), ("Show [live]", ""));
        assert_eq!(kind(Path::new("file.M4A")), Some("audio"));
    }
}
