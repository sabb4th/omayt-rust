use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

const BIN: &str = env!("CARGO_BIN_EXE_omayt");
struct Home(PathBuf);

impl Home {
    fn new() -> Self {
        static ID: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "omayt test {}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        let home = Self(path);
        home.stub("fzf", "cat >/dev/null\nexit 2");
        home.stub("curl", "exit 1");
        home.stub("omarchy-theme-set-icons", "exit 0");
        home
    }
    fn write(&self, path: &str, body: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    }
    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.0.join(path)).unwrap()
    }
    fn stub(&self, name: &str, body: &str) {
        let path = format!("bin/{name}");
        self.write(&path, &format!("#!/bin/sh\nset -eu\n{body}\n"));
        fs::set_permissions(self.0.join(path), fs::Permissions::from_mode(0o755)).unwrap();
    }
    fn cmd(&self, tool: &str) -> Command {
        let mut cmd = Command::new(tool);
        cmd.env_clear()
            .env("HOME", &self.0)
            .env("LANG", "C.UTF-8")
            .env("XDG_CONFIG_HOME", self.0.join(".config"))
            .env("XDG_CACHE_HOME", self.0.join(".cache"))
            .env("XDG_DATA_HOME", self.0.join("desktop data"))
            .env("OMAYT_NO_PREFETCH", "1")
            .env(
                "PATH",
                format!("{}/bin:/usr/local/bin:/usr/bin:/bin", self.0.display()),
            );
        cmd
    }
    fn run(&self, args: &[&str], input: &str) -> String {
        let mut proc = self
            .cmd(BIN)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        proc.stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let output = proc.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "{args:?} {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }
    fn select(&self, key: &str, id: &str) {
        self.stub(
            "fzf",
            &format!(
                r#"cat > "$HOME/rows"
if [ -f "$HOME/done" ]; then exit 130; fi
touch "$HOME/done"
printf '\n{key}\n{id}\tTitle\n'"#
            ),
        );
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn normal_start_leaves_global_config_alone() {
    let home = Home::new();
    for args in [&[][..], &["-H"], &["-b"], &["--help"], &["--version"]] {
        home.run(args, "");
        assert!(!home.0.join(".config/yt-dlp").exists());
        assert!(!home.0.join(".config/mpv").exists());
    }
    home.write(".config/mpv/mpv.conf", "profile=gpu-hq");
    home.write(".config/yt-dlp/config", "--no-mtime");
    home.run(&[], "");
    home.run(&["--history"], "");
    assert_eq!(home.read(".config/mpv/mpv.conf"), "profile=gpu-hq");
    assert_eq!(home.read(".config/yt-dlp/config"), "--no-mtime");
    for _ in 0..2 {
        home.run(&["--fix-ytdlp"], "");
    }
    let mpv = home.read(".config/mpv/mpv.conf");
    let yt = home.read(".config/yt-dlp/config");
    assert!(mpv.starts_with("profile=gpu-hq\n"));
    assert!(yt.starts_with("--no-mtime\n"));
    assert_eq!(mpv.matches("hwdec=").count(), 1);
    assert_eq!(yt.matches("-tv_samsung").count(), 1);
}

#[test]
fn language_priority_and_cli() {
    let h = Home::new();
    h.write(".config/omarchy/language", "fr_FR.UTF-8\n");
    assert!(h.run(&["--help"], "").contains("UTILISATION"));
    h.write(".config/omayt/settings.json", r#"{"lang":"pt"}"#);
    assert!(h.run(&["--help"], "").contains("USO"));
    assert!(h.run(&["-L", "en", "-h"], "").contains("USAGE"));
    assert!(h.run(&["--lang=pt-BR", "-h"], "").contains("USO"));
    assert!(h.run(&["--version"], "").starts_with("omayt "));
}

#[test]
fn accepts_legacy_history_and_strips_remote_escapes() {
    let h = Home::new();
    h.write(
        ".cache/ytfzf/watch_hist",
        r#"[{"ID":"dQw4w9WgXcQ","title":"first"}]
[{"ID":"12345678901","title":"second"}]"#,
    );
    let rows = h.run(&["--internal-history"], "");
    assert!(rows.find("second").unwrap() < rows.find("first").unwrap());
    h.write(".cache/omayt/last_list.json", r#"[{"id":"dQw4w9WgXcQ","title":"safe \u001b]52;c;AAAA\u0007\u001b[31mred\u001b[0m","channel":"\u001b[35mchan","duration":"03:32"}]"#);
    for args in [
        &["--internal-search"][..],
        &["--internal-preview", "dQw4w9WgXcQ"],
    ] {
        let out = h.run(args, "");
        assert!(out.contains("safe red"));
        for escape in ["]52", "\x07", "\x1b[31m", "\x1b[35m"] {
            assert!(!out.contains(escape));
        }
    }
}

#[test]
fn channel_filter_preserves_scope_and_deduplicates() {
    let h = Home::new();
    h.stub("yt-dlp", r#"echo "$@" >> "$HOME/calls"
case "$*" in
    *EgIQAg*) echo '{"entries":[{"channel_id":"UCother","title":"Other"},{"channel_id":"UCtest","title":"Test"}]}' ;;
    *) echo '{"entries":[{"id":"12345678901","title":"Yes","channel_id":"UCtest","duration":80},{"id":"12345678901","title":"Duplicate","duration":50},{"id":"22222222222","title":"Outside","channel_id":"UCother","duration":45},{"id":"33333333333","title":"Long","duration":1400}]}' ;;
esac"#);
    let out = h.run(
        &[
            "--lang",
            "pt",
            "--internal-search",
            "--filter",
            "short",
            "test/a & b",
        ],
        "",
    );
    assert!(out.contains("Yes"));
    for skip in ["Outside", "Duplicate", "Long"] {
        assert!(!out.contains(skip));
    }
    assert!(h
        .read("calls")
        .contains("/channel/UCtest/search?query=a+%26+b&hl=pt&gl=BR"));
    assert!(h
        .read(".cache/omayt/state.json")
        .contains("\"channel_id\":\"UCtest\""));
}

#[test]
fn direct_stream_then_mpv_retry_and_watch_history() {
    let h = Home::new();
    h.select("enter", "dQw4w9WgXcQ");
    h.stub("yt-dlp", r#"echo "$@" >> "$HOME/calls"
case "$*" in
    *--flat-playlist*) echo '{"entries":[{"id":"dQw4w9WgXcQ","title":"A title"}]}' ;;
    *) echo '{"requested_formats":[{"url":"https://example.org/video","vcodec":"h264"},{"url":"https://example.org/audio","vcodec":"none","acodec":"aac"}]}' ;;
esac"#);
    h.stub(
        "mpv",
        r#"echo "$@" >> "$HOME/mpv.log"
case "$*" in *--no-ytdl*) exit 2 ;; esac"#,
    );
    h.run(&["--lang=pt", "-F", "views", "busca"], "");
    let calls = h.read("calls");
    assert!(calls.contains("sp=CAMSAhAB"));
    assert!(calls.contains("bestaudio[language^=pt]"));
    let mpv = h.read("mpv.log");
    assert!(mpv.contains("--audio-file=https://example.org/audio"));
    assert!(mpv.contains("--ytdl=yes https://www.youtube.com/watch?v=dQw4w9WgXcQ"));
    assert!(h
        .read(".config/omayt/watch_history.json")
        .contains("A title"));
}

#[test]
fn installer_is_idempotent_and_preserves_existing_configuration() {
    let h = Home::new();
    h.write(".config/yt-dlp/config", "--no-mtime\n");
    h.write(".config/ytfzf/conf.sh", "# original\n");
    for _ in 0..2 {
        let out = h
            .cmd("bash")
            .arg("install.sh")
            .env("OMAYT_BIN", BIN)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    assert_eq!(h.read(".config/ytfzf/conf.sh"), "# original\n");
    assert_eq!(
        h.read(".config/yt-dlp/config")
            .matches("-tv_samsung")
            .count(),
        1
    );
    let backups: Vec<_> = fs::read_dir(h.0.join(".config/yt-dlp"))
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("config.bak."))
        .collect();
    assert_eq!(backups.len(), 1);
    assert_eq!(
        fs::read_to_string(backups[0].path()).unwrap(),
        "--no-mtime\n"
    );
    let desktop = h.read("desktop data/applications/omayt.desktop");
    assert!(desktop.contains(&format!("Exec=\"{}/.local/bin/omayt\"", h.0.display())));
    assert!(h
        .0
        .join("desktop data/icons/hicolor/256x256/apps/omayt.png")
        .is_file());
    assert_eq!(
        fs::read(h.0.join(".local/bin/omayt")).unwrap(),
        fs::read(BIN).unwrap()
    );
}

#[test]
fn real_ffmpeg_edits_audio_and_keeps_the_cover() {
    let h = Home::new();
    let dir = h.0.join("Videos/omayt");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Sample [dQw4w9WgXcQ].mp3");
    let status = h
        .cmd("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=0.5",
            "-i",
            "omayt.png",
            "-map",
            "0:a",
            "-map",
            "1:v",
            "-c:v",
            "mjpeg",
            "-disposition:v:0",
            "attached_pic",
            "-metadata",
            "artist=ABC",
        ])
        .arg(&file)
        .status()
        .unwrap();
    assert!(status.success());
    h.select("alt-e", "L0001");
    h.run(&["--library"], "Novo título\n\nDisco\n2024\n");
    let out = h
        .cmd("ffprobe")
        .args(["-v", "error", "-show_format", "-show_streams"])
        .arg(file)
        .output()
        .unwrap();
    let data = String::from_utf8(out.stdout).unwrap();
    assert!(
        data.contains("title=Novo título")
            && data.contains("artist=ABC")
            && data.contains("album=Disco")
    );
    assert!(data.contains("attached_pic=1"));
    assert!(h
        .run(&["--internal-library-preview", "L0001"], "")
        .contains("Novo título"));
}

#[test]
fn sixel_encodes_a_real_image() {
    let h = Home::new();
    let out = h.run(&["--sixel", "omayt.png", "320"], "");
    assert!(out.starts_with("\x1bPq\"1;1;320;320"));
    assert!(out.ends_with("\x1b\\\n"));
}

#[test]
fn audio_download_squares_art_and_preserves_tags() {
    let h = Home::new();
    let file = h.0.join("Videos/omayt/Test [dQw4w9WgXcQ].mp3");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let status = h
        .cmd("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=0.3",
            "-i",
            "omayt.png",
            "-vf",
            "scale=320:180",
            "-map",
            "0:a",
            "-map",
            "1:v",
            "-c:v",
            "mjpeg",
            "-disposition:v:0",
            "attached_pic",
            "-metadata",
            "artist=ABC",
        ])
        .arg(&file)
        .status()
        .unwrap();
    assert!(status.success());
    h.select("alt-d", "dQw4w9WgXcQ");
    h.write(
        ".cache/omayt/last_list.json",
        r#"[{"id":"dQw4w9WgXcQ","title":"Test"}]"#,
    );
    h.stub(
        "yt-dlp",
        r#"echo "$@" > "$HOME/args"
while [ "$#" -gt 0 ]; do
    if [ "$1" = "after_move:filepath" ]; then
        printf '%s\n' "$HOME/Videos/omayt/Test [dQw4w9WgXcQ].mp3" > "$2"
        exit 0
    fi
    shift
done
exit 2"#,
    );
    h.run(&["-L", "pt", "-t"], "2\n");
    assert!(h.read("args").contains("--audio-format mp3"));
    assert!(h.read("args").contains("bestaudio[language^=pt]"));
    let out = h
        .cmd("ffprobe")
        .args(["-v", "error", "-show_streams", "-show_format"])
        .arg(file)
        .output()
        .unwrap();
    let data = String::from_utf8(out.stdout).unwrap();
    assert!(
        data.contains("width=180\n")
            && data.contains("height=180\n")
            && data.contains("artist=ABC")
    );
}

#[test]
fn pagination_adds_new_results_only() {
    let h = Home::new();
    h.select("alt-m", "12345678901");
    h.stub("yt-dlp", r#"case "$*" in
    *ytsearch30:*) echo '{"entries":[{"id":"12345678901","title":"Page1"}]}' ;;
    *ytsearch60:*) echo '{"entries":[{"id":"12345678901","title":"Page1"},{"id":"22222222222","title":"Page2"}]}' ;;
    *) exit 2 ;;
esac"#);
    h.run(&["test"], "");
    let list = h.read(".cache/omayt/last_list.json");
    assert_eq!(list.matches("Page1").count(), 1);
    assert_eq!(list.matches("Page2").count(), 1);
    assert_eq!(
        h.read(".config/omayt/search_history.json").trim(),
        r#"["test"]"#
    );
}

#[test]
fn readonly_xdg_directories_use_private_temporary_storage() {
    let h = Home::new();
    h.write("readonly", "occupied");
    let out = h
        .cmd(BIN)
        .env("XDG_CONFIG_HOME", h.0.join("readonly"))
        .env("XDG_CACHE_HOME", h.0.join("readonly"))
        .env("TMPDIR", &h.0)
        .arg("--internal-history")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let storage = fs::read_dir(&h.0)
        .unwrap()
        .flatten()
        .find(|e| e.file_name().to_string_lossy().starts_with("omayt-rust-"))
        .unwrap();
    assert!(storage.path().join("cache/thumbs_hd").is_dir());
    assert!(!storage.path().join("cache/last_list.json").exists());
    assert_eq!(
        storage.metadata().unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(h.read("readonly"), "occupied");
}

#[test]
fn replays_reuse_cached_urls_except_for_live_streams() {
    for live in [false, true] {
        let h = Home::new();
        h.write(
            ".cache/omayt/last_list.json",
            r#"[{"id":"12345678901","title":"Track"}]"#,
        );
        h.stub(
            "fzf",
            r#"cat >/dev/null
if [ -e "$HOME/second" ]; then exit 130; fi
if [ -e "$HOME/first" ]; then touch "$HOME/second"; else touch "$HOME/first"; fi
printf '\nenter\n12345678901\tTrack\n'"#,
        );
        h.stub(
            "yt-dlp",
            &format!(
                r#"echo "$@" >> "$HOME/calls"
echo '{{"url":"https://example.org/signed","is_live":{live}}}'"#
            ),
        );
        h.stub("mpv", r#"echo "$@" >> "$HOME/mpv.log""#);
        h.run(&["-t"], "");
        assert_eq!(h.read("calls").lines().count(), if live { 2 } else { 1 });
        assert_eq!(
            h.read("mpv.log")
                .matches("https://example.org/signed")
                .count(),
            2
        );
        assert_eq!(
            h.0.join(".cache/omayt/stream_url_cache.json").exists(),
            !live
        );
    }
}

#[test]
fn stale_audio_url_retries_once_in_audio_mode_and_removes_it_from_cache() {
    let h = Home::new();
    h.select("alt-a", "12345678901");
    h.write(
        ".cache/omayt/last_list.json",
        r#"[{"id":"12345678901","title":"Music"}]"#,
    );
    h.stub("yt-dlp", r#"echo '{"url":"https://example.org/stale"}'"#);
    h.stub(
        "mpv",
        r#"echo "$@" >> "$HOME/mpv.log"
case "$*" in *--no-ytdl*) exit 2 ;; esac"#,
    );
    h.run(&["--lang=pt", "-t"], "");
    let log = h.read("mpv.log");
    assert_eq!(log.lines().count(), 2);
    assert_eq!(log.matches("--no-video").count(), 2);
    assert!(log.contains("--ytdl-format=bestaudio[language^=pt]"));
    assert!(log.contains("--ytdl=yes https://www.youtube.com/watch?v=12345678901"));
    assert!(!h
        .read(".cache/omayt/stream_url_cache.json")
        .contains("stale"));
}

#[test]
fn unknown_options_never_become_searches() {
    let h = Home::new();
    h.stub("yt-dlp", r#"touch "$HOME/called""#);
    let result = h.cmd(BIN).arg("--unknown-option=private").output().unwrap();
    assert!(!result.status.success());
    assert!(!h.0.join("called").exists());
    assert!(!String::from_utf8_lossy(&result.stderr).contains("private"));
}

#[test]
fn innertube_search_cache_and_continuation_without_ytdlp() {
    let h = Home::new();
    h.stub("yt-dlp", r#"touch "$HOME/ytdlp_called"; exit 9"#);
    let page1_items: String = (0..30)
        .map(|i| {
            format!(
                r#"{{"videoRenderer":{{"videoId":"{i:011}","title":{{"simpleText":"First {i}"}},"ownerText":{{"runs":[{{"text":"Canal A"}}]}},"lengthText":{{"simpleText":"01:23"}},"viewCountText":{{"simpleText":"1.234 views"}},"publishedTimeText":{{"simpleText":"2 days ago"}},"thumbnail":{{"thumbnails":[{{"url":"https://i.ytimg.com/vi/{i:011}/hq720.jpg","width":1280}}]}}}}}}"#
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let stub = format!(
        r#"body="$(cat)"
printf '%s\n' "$body" >> "$HOME/curl_bodies"
case "$body" in
    *TOK_NEXT*)
        echo '{{"contents":[{{"videoRenderer":{{"videoId":"22222222222","title":{{"simpleText":"Second Page"}},"ownerText":{{"runs":[{{"text":"Canal B"}}]}},"lengthText":{{"simpleText":"04:10"}},"viewCountText":{{"simpleText":"42 views"}},"thumbnail":{{"thumbnails":[{{"url":"https://i.ytimg.com/vi/22222222222/hq720.jpg","width":1280}}]}}}}}}]}}'
        ;;
    *)
        echo '{{"contents":[{page1_items},{{"continuationItemRenderer":{{"continuationEndpoint":{{"continuationCommand":{{"token":"TOK_NEXT"}}}}}}}}]}}'
        ;;
esac"#
    );
    h.stub("curl", &stub);
    // First search uses InnerTube directly and never touches yt-dlp.
    let first = h.run(&["--internal-search", "rust lang"], "");
    assert!(first.contains("First 0"));
    assert!(first.contains("First 29"));
    assert!(!first.contains("Second Page"));
    assert!(!h.0.join("ytdlp_called").exists());
    let state = h.read(".cache/omayt/state.json");
    assert!(state.contains("\"engine\":\"innertube\""));
    assert!(state.contains("\"continuation\":\"TOK_NEXT\""));
    assert_eq!(h.read("curl_bodies").lines().count(), 1);

    // Repeating the same search hits search_cache.json with zero network calls.
    let cached = h.run(&["--internal-search", "rust lang"], "");
    assert!(cached.contains("First 0"));
    assert_eq!(h.read("curl_bodies").lines().count(), 1);

    // Alt+M pagination sends the saved continuation token and appends only the new video.
    h.select("alt-m", "00000000000");
    h.run(&["-t"], "");
    let list = h.read(".cache/omayt/last_list.json");
    assert_eq!(list.matches("First 0").count(), 1);
    assert_eq!(list.matches("Second Page").count(), 1);
    assert!(!h.0.join("ytdlp_called").exists());
    assert_eq!(h.read("curl_bodies").lines().count(), 2);
    assert!(h.read("curl_bodies").contains("TOK_NEXT"));
}

#[test]
fn innertube_channel_resolve_and_browse_without_ytdlp() {
    let h = Home::new();
    h.stub("yt-dlp", r#"touch "$HOME/ytdlp_called"; exit 9"#);
    h.stub(
        "curl",
        r#"url=""
for arg in "$@"; do url="$arg"; done
body="$(cat)"
case "$url" in
    *navigation/resolve_url*)
        echo '{"endpoint":{"browseEndpoint":{"browseId":"UC1234567890123456789012"}}}'
        ;;
    *youtubei/v1/browse*)
        printf '%s\n' "$body" >> "$HOME/browse_body"
        echo '{"contents":[{"videoRenderer":{"videoId":"33333333333","title":{"simpleText":"Channel Vid"},"ownerText":{"runs":[{"text":"My Chan","navigationEndpoint":{"browseEndpoint":{"browseId":"UC1234567890123456789012"}}}]},"lengthText":{"simpleText":"02:00"}}}]}'
        ;;
    *) exit 1 ;;
esac"#,
    );
    let out = h.run(&["--internal-search", "@mychan/rust"], "");
    assert!(out.contains("Channel Vid"));
    assert!(!h.0.join("ytdlp_called").exists());
    let body = h.read("browse_body");
    assert!(body.contains("\"browseId\":\"UC1234567890123456789012\""));
    assert!(body.contains("\"query\":\"rust\""));
}

#[test]
fn history_preserves_search_results_and_pagination() {
    let h = Home::new();
    let state = r#"{"mode":"search","query":"jazz","filter":"views","continuation":"next","has_more":true}"#;
    let list = r#"[{"id":"12345678901","title":"Search item"}]"#;
    h.write(".cache/omayt/state.json", state);
    h.write(".cache/omayt/last_list.json", list);
    h.write(
        ".config/omayt/watch_history.json",
        r#"[{"id":"12345678901","title":"Watched item"},{"id":"bad","title":"Invalid"}]"#,
    );
    h.select("ctrl-h", "12345678901");
    h.run(&["-t"], "");
    assert!(h.read("rows").contains("Watched item"));
    h.run(&["-H"], "");
    let history = h.run(&["--internal-history"], "");
    assert!(history.contains("Watched item") && !history.contains("Invalid"));
    assert_eq!(h.read(".cache/omayt/state.json"), state);
    assert_eq!(h.read(".cache/omayt/last_list.json"), list);
    let preview = h.run(
        &[
            "--internal-preview",
            "--history",
            "--filter",
            "all",
            "12345678901",
        ],
        "",
    );
    assert!(preview.contains("Watched item"));
    h.run(&["-t"], "");
    assert!(h.read("rows").contains("Search item") && h.read("rows").contains("__MORE__"));
    h.write(".cache/omayt/state.json", r#"{"mode":"history"}"#);
    h.run(&["-t"], "");
    assert!(!h.read("rows").contains("12345678901"));
    assert!(h.run(&["--internal-history"], "").contains("Watched item"));
}

#[test]
fn innertube_accent_channel_views_date_filter_and_topic_fallback() {
    let h = Home::new();
    h.stub("yt-dlp", r#"touch "$HOME/ytdlp_called"; exit 9"#);
    h.stub(
        "curl",
        r#"url=""
for arg in "$@"; do url="$arg"; done
body="$(cat)"
case "$url" in
    *youtubei/v1/search*)
        echo '{"contents":[{"channelRenderer":{"channelId":"UC9999999999999999999999","title":{"simpleText":"CazéTV"},"subscriberCountText":{"simpleText":"@CazeTV"},"navigationEndpoint":{"browseEndpoint":{"canonicalBaseUrl":"/channel/UC9999999999999999999999"}},"ownerBadges":[{"metadataBadgeRenderer":{"style":"BADGE_STYLE_TYPE_VERIFIED"}}]}}]}'
        ;;
    *youtubei/v1/browse*)
        case "$body" in
            *VLUU1111111111111111111111*)
                echo '{"metadata":{"playlistMetadataRenderer":{"title":"Uploads"}},"contents":[{"playlistVideoRenderer":{"videoId":"77777777777","title":{"simpleText":"Faixa Topic"},"lengthSeconds":"210","videoInfo":{"simpleText":"85 mil visualizações • há 4 dias"}}}]}'
                ;;
            *UC1111111111111111111111*)
                echo '{"metadata":{"channelMetadataRenderer":{"title":"Artista - Topic"}},"contents":{}}'
                ;;
            *)
                echo '{"metadata":{"channelMetadataRenderer":{"title":"CazéTV Oficial"}},"contents":[{"videoRenderer":{"videoId":"11111111111","title":{"simpleText":"Poucas Views"},"lengthText":{"simpleText":"05:00"},"viewCountText":{"simpleText":"450 mil visualizações"},"publishedTimeText":{"simpleText":"há 2 dias"}}},{"videoRenderer":{"videoId":"22222222222","title":{"simpleText":"Muitas Views"},"lengthText":{"simpleText":"08:00"},"viewCountText":{"simpleText":"1,2 mi de visualizações"},"publishedTimeText":{"simpleText":"há 3 horas"}}},{"videoRenderer":{"videoId":"33333333333","title":{"simpleText":"Antigo"},"lengthText":{"simpleText":"04:00"},"viewCountText":{"simpleText":"5 mi de visualizações"},"publishedTimeText":{"simpleText":"há 2 anos"}}}]}'
                ;;
        esac
        ;;
    *) exit 1 ;;
esac"#,
    );
    // Accent-insensitive channel search + abbreviated Portuguese view sorting.
    let by_views = h.run(
        &[
            "--lang=pt",
            "--internal-search",
            "--filter",
            "views",
            "caze tv/",
        ],
        "",
    );
    assert!(by_views.find("Muitas Views").unwrap() < by_views.find("Poucas Views").unwrap());
    assert!(h
        .read(".cache/omayt/state.json")
        .contains("\"channel_title\":\"CazéTV Oficial\""));

    // Relative date filter ("week") excludes the 2-year-old video on InnerTube channels.
    let by_week = h.run(
        &[
            "--lang=pt",
            "--internal-search",
            "--filter",
            "week",
            "caze tv/",
        ],
        "",
    );
    assert!(by_week.contains("Muitas Views") && by_week.contains("Poucas Views"));
    assert!(!by_week.contains("Antigo"));

    // Topic channel without /videos tab automatically falls back to VLUU... uploads playlist.
    let topic = h.run(
        &["--lang=pt", "--internal-search", "UC1111111111111111111111"],
        "",
    );
    assert!(topic.contains("Faixa Topic"));
    assert!(!h.0.join("ytdlp_called").exists());
}

#[test]
fn alt_c_opens_selected_video_channel_and_mpv_receives_pt_alang() {
    let h = Home::new();
    h.write(
        ".cache/omayt/last_list.json",
        r#"[{"id":"12345678901","title":"Vídeo Inicial","channel":"Manual do Mundo","channel_id":"UC4444444444444444444444"}]"#,
    );
    h.select("alt-c", "12345678901");
    h.stub(
        "curl",
        r#"body="$(cat)"
printf '%s\n' "$body" >> "$HOME/browse_calls"
echo '{"metadata":{"channelMetadataRenderer":{"title":"Manual do Mundo"}},"contents":[{"videoRenderer":{"videoId":"99999999999","title":{"simpleText":"Do Canal"},"lengthText":{"simpleText":"10:00"}}}]}'"#,
    );
    h.run(&["--lang=pt", "-t"], "");
    let calls = h.read("browse_calls");
    assert_eq!(calls.lines().count(), 1);
    assert!(calls.contains("UC4444444444444444444444"));
    assert!(h.read(".cache/omayt/last_list.json").contains("Do Canal"));

    // Verify Portuguese audio playback passes --alang and tv_downgraded client.
    h.select("enter", "99999999999");
    h.stub(
        "yt-dlp",
        r#"echo "$@" > "$HOME/yt_args"
echo '{"url":"https://example.org/pt_stream.m3u8"}'"#,
    );
    h.stub("mpv", r#"echo "$@" > "$HOME/mpv_args""#);
    let _ = fs::remove_file(h.0.join("done"));
    h.run(&["--lang=pt", "-t"], "");
    let yt_args = h.read("yt_args");
    assert!(yt_args.contains("tv_downgraded,default,-tv_samsung;lang=pt"));
    let mpv_args = h.read("mpv_args");
    assert!(mpv_args.contains("--alang=pt-BR,pt-br,pt,por,pt-PT,pt-pt"));
}

#[test]
fn sixel_preview_caches_encoded_thumbnail_on_disk() {
    let h = Home::new();
    let thumb = h.0.join(".cache/omayt/thumbs_hd/dQw4w9WgXcQ.jpg");
    fs::create_dir_all(thumb.parent().unwrap()).unwrap();
    let status = h
        .cmd("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=640x360",
            "-frames:v",
            "1",
        ])
        .arg(&thumb)
        .status()
        .unwrap();
    assert!(status.success());
    h.write(
        ".cache/omayt/last_list.json",
        r#"[{"id":"dQw4w9WgXcQ","title":"Cached Thumb","duration":"01:00"}]"#,
    );
    let first = h.run(&["--internal-preview", "dQw4w9WgXcQ"], "");
    assert!(first.contains("\x1bPq"));
    let sixels: Vec<_> = fs::read_dir(thumb.parent().unwrap())
        .unwrap()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "sixel"))
        .collect();
    assert_eq!(sixels.len(), 1);
    // Stub ffmpeg to fail; second preview must hit the cached .sixel without spawning ffmpeg.
    h.stub("ffmpeg", "exit 99");
    let second = h.run(&["--internal-preview", "dQw4w9WgXcQ"], "");
    assert_eq!(first, second);
}

#[test]
fn cli_combined_flags_validation_and_slash_queries() {
    let h = Home::new();
    h.stub(
        "curl",
        r#"body="$(cat)"
printf '%s\n' "$body" >> "$HOME/search_bodies"
echo '{"contents":[{"videoRenderer":{"videoId":"12345678901","title":{"simpleText":"AC/DC Track"},"lengthText":{"simpleText":"03:50"}}}]}'"#,
    );
    // "AC/DC" and "24/7 lofi" must go directly to video search, never channel browse.
    let out = h.run(&["-t", "--filter=views", "AC/DC"], "");
    let _ = out;
    let bodies = h.read("search_bodies");
    assert!(bodies.contains("\"query\":\"AC/DC\""));
    assert!(bodies.contains("CAMSAhAB"));

    // Invalid short flag and invalid filter name must fail cleanly without querying YouTube.
    for bad in [&["-x"][..], &["-F", "notafilter", "rust"][..]] {
        let res = h.cmd(BIN).args(bad).output().unwrap();
        assert!(!res.status.success(), "{bad:?}");
    }
    assert_eq!(h.read("search_bodies").lines().count(), 1);
}

#[test]
fn external_audio_failure_retries_with_mpv_ytdl_and_empty_download_cancels() {
    let h = Home::new();
    h.write(
        ".cache/omayt/last_list.json",
        r#"[{"id":"dQw4w9WgXcQ","title":"Dubbed Video"}]"#,
    );
    // 1. Empty Enter on Alt+D must cancel without invoking yt-dlp.
    h.select("alt-d", "dQw4w9WgXcQ");
    h.stub("yt-dlp", r#"touch "$HOME/yt_called"; exit 1"#);
    h.run(&["-t"], "\n");
    assert!(!h.0.join("yt_called").exists());

    // 2. When mpv fails to open external --audio-file (even exiting 0), omayt evicts cache and retries with --ytdl=yes.
    let _ = fs::remove_file(h.0.join("done"));
    h.select("enter", "dQw4w9WgXcQ");
    h.stub(
        "yt-dlp",
        r#"echo '{"requested_formats":[{"url":"https://example.org/vid.mp4","vcodec":"avc1"},{"url":"https://example.org/aud_403.m4a","vcodec":"none","acodec":"aac"}]}'"#,
    );
    h.stub(
        "mpv",
        r#"echo "$@" >> "$HOME/mpv.log"
case "$*" in
    *--no-ytdl*)
        echo "Can not open external file https://example.org/aud_403.m4a." >&2
        exit 0
        ;;
esac"#,
    );
    h.run(&["--lang=pt", "-t"], "");
    let log = h.read("mpv.log");
    assert_eq!(log.lines().count(), 2);
    assert!(log.contains("--ytdl=yes https://www.youtube.com/watch?v=dQw4w9WgXcQ"));
    assert!(!h
        .read(".cache/omayt/stream_url_cache.json")
        .contains("aud_403"));
}

#[test]
fn library_symlinks_locked_subdirs_and_legacy_ytdlp_upgrade() {
    let h = Home::new();
    h.write(
        ".config/yt-dlp/config",
        "--extractor-args \"youtube:player_client=default,-tv_samsung\"\n",
    );
    h.run(&["--fix-ytdlp"], "");
    let upgraded = h.read(".config/yt-dlp/config");
    assert!(upgraded.contains("player_client=tv_downgraded,default,-tv_samsung"));
    assert_eq!(upgraded.matches("-tv_samsung").count(), 1);

    let real_mp3 = h.0.join("external.mp3");
    let status = h
        .cmd("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=0.2",
        ])
        .arg(&real_mp3)
        .status()
        .unwrap();
    assert!(status.success());
    let vids = h.0.join("Videos/omayt");
    fs::create_dir_all(&vids).unwrap();
    std::os::unix::fs::symlink(&real_mp3, vids.join("Linked [dQw4w9WgXcQ].mp3")).unwrap();
    let locked = vids.join("unreadable_sub");
    fs::create_dir(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    h.select("alt-l", "L0001");
    h.stub("wl-copy", "cat > \"$HOME/copied\"");
    let res = std::panic::catch_unwind(|| h.run(&["-b"], ""));
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    res.unwrap();
    assert!(h.read("copied").contains("dQw4w9WgXcQ"));
}

#[test]
fn version_2_0_0_and_direct_innertube_player_fast_path_with_pt_dub_live_and_prefetch() {
    let h = Home::new();
    assert_eq!(h.run(&["--version"], ""), "omayt 2.0.0\n");
    assert!(h.run(&["--lang=pt", "--help"], "").contains("omayt v2.0.0"));

    // Stub yt-dlp to fail on direct fast-path cases so we verify yt-dlp is never spawned.
    h.stub(
        "yt-dlp",
        r#"if grep -q "AgeGate1234" <<EOF
$*
EOF
then
    echo '{"url":"https://example.org/fallback_agegate.mp4"}'
    exit 0
fi
touch "$HOME/ytdlp_unexpected"
exit 99"#,
    );
    h.stub("mpv", r#"printf '%s\n' "$*" >> "$HOME/mpv_calls""#);
    h.stub(
        "curl",
        r#"url=""
for arg in "$@"; do url="$arg"; done
case "$url" in
    *youtubei/v1/player*)
        body="$(cat)"
        printf '%s\n' "$body" >> "$HOME/player_bodies"
        case "$body" in
            *VISIONOS*)
                printf '%s\n' "$*" >> "$HOME/visionos_args"
                echo '{"playabilityStatus":{"status":"OK"},"streamingData":{"hlsManifestUrl":"https://manifest.example/master_dub.m3u8"}}'
                ;;
            *NativePt123*)
                echo '{"playabilityStatus":{"status":"OK"},"streamingData":{"adaptiveFormats":[{"url":"https://video.example/native1080.mp4?expire=1999999999","mimeType":"video/mp4; codecs=\"avc1.640028\"","height":1080,"bitrate":4000000},{"url":"https://audio.example/native_pt.m4a?expire=1999999999","mimeType":"audio/mp4; codecs=\"mp4a.40.2\"","bitrate":130000,"audioTrack":{"id":"pt-BR.4","displayName":"Português (BR)","audioIsDefault":true}}]}}'
                ;;
            *DubbedEn123*)
                echo '{"responseContext":{"visitorData":"VD_SESSION_77"},"playabilityStatus":{"status":"OK"},"streamingData":{"adaptiveFormats":[{"url":"https://video.example/dub1080.mp4?expire=1999999999","mimeType":"video/mp4; codecs=\"avc1.640028\"","height":1080,"bitrate":4200000},{"url":"https://audio.example/orig_en.m4a?expire=1999999999","mimeType":"audio/mp4; codecs=\"mp4a.40.2\"","bitrate":130000,"audioTrack":{"id":"en-US.4","displayName":"English original","audioIsDefault":true}}]}}'
                ;;
            *LiveNow1234*)
                echo '{"playabilityStatus":{"status":"OK"},"videoDetails":{"isLive":true},"streamingData":{"hlsManifestUrl":"https://manifest.example/live_master.m3u8"}}'
                ;;
            *AgeGate1234*)
                echo '{"playabilityStatus":{"status":"LOGIN_REQUIRED","reason":"Sign in to confirm your age"}}'
                ;;
            *) exit 1 ;;
        esac
        ;;
    *master_dub.m3u8*)
        cat <<'M3U8'
#EXTM3U
#EXT-X-MEDIA:URI="https://manifest.example/en_234.m3u8",TYPE=AUDIO,GROUP-ID="234",LANGUAGE="en",NAME="English",DEFAULT=YES
#EXT-X-MEDIA:URI="https://manifest.example/pt_234/expire/1999999999/index.m3u8",TYPE=AUDIO,GROUP-ID="234",LANGUAGE="pt",NAME="Português - dubbed",DEFAULT=NO
M3U8
        ;;
    *live_master.m3u8*)
        cat <<'M3U8'
#EXTM3U
#EXT-X-STREAM-INF:BANDWIDTH=4500000,CODECS="avc1.640028,mp4a.40.2",RESOLUTION=1920x1080
https://manifest.example/live_1080.m3u8
M3U8
        ;;
    *) exit 1 ;;
esac"#,
    );

    h.write(
        ".cache/omayt/last_list.json",
        r#"[
            {"id":"NativePt123","title":"Vídeo PT"},
            {"id":"DubbedEn123","title":"Vídeo Dublado"},
            {"id":"LiveNow1234","title":"Ao Vivo"},
            {"id":"AgeGate1234","title":"Restrito"}
        ]"#,
    );

    // 1. Native PT direct MP4 resolution via IOS_PRODUCER (no VISIONOS, no yt-dlp).
    h.select("enter", "NativePt123");
    h.run(&["--lang=pt", "-t"], "");
    assert!(!h.0.join("ytdlp_unexpected").exists());
    assert!(!h.0.join("visionos_args").exists());
    let mpv1 = h.read("mpv_calls");
    assert!(mpv1.contains("--no-ytdl"));
    assert!(mpv1.contains("--hls-bitrate=max"));
    assert!(mpv1.contains("--demuxer-lavf-o=http_persistent=1"));
    assert!(mpv1.contains("--audio-file=https://audio.example/native_pt.m4a?expire=1999999999"));
    assert!(mpv1.contains("https://video.example/native1080.mp4?expire=1999999999"));

    // 2. Foreign multi-audio video in PT UI chains IOS_PRODUCER -> VISIONOS with visitorData and picks PT 234 HLS audio + 1080p MP4 video.
    let _ = fs::remove_file(h.0.join("done"));
    h.select("enter", "DubbedEn123");
    h.run(&["--lang=pt", "-t"], "");
    assert!(!h.0.join("ytdlp_unexpected").exists());
    assert!(h.read("visionos_args").contains("VD_SESSION_77"));
    let mpv2 = h.read("mpv_calls");
    assert!(
        mpv2.contains("--audio-file=https://manifest.example/pt_234/expire/1999999999/index.m3u8")
    );
    assert!(mpv2.contains("https://video.example/dub1080.mp4?expire=1999999999"));

    // 3. Live stream uses parsed 1080p HLS sub-playlist and is NOT persisted to stream_url_cache.json.
    let _ = fs::remove_file(h.0.join("done"));
    h.select("enter", "LiveNow1234");
    h.run(&["--lang=pt", "-t"], "");
    assert!(!h.0.join("ytdlp_unexpected").exists());
    assert!(h
        .read("mpv_calls")
        .contains("https://manifest.example/live_1080.m3u8"));
    assert!(!h
        .read(".cache/omayt/stream_url_cache.json")
        .contains("LiveNow1234"));

    // 4. Age-gated video on IOS_PRODUCER falls back cleanly to yt-dlp.
    let _ = fs::remove_file(h.0.join("done"));
    h.select("enter", "AgeGate1234");
    h.run(&["--lang=pt", "-t"], "");
    assert!(h
        .read("mpv_calls")
        .contains("https://example.org/fallback_agegate.mp4"));

    // 5. Debounced hover prefetch populates stream_url_cache.json when OMAYT_NO_PREFETCH is unset.
    let _ = fs::remove_file(h.0.join(".cache/omayt/stream_url_cache.json"));
    let mut cmd = h.cmd(BIN);
    cmd.env_remove("OMAYT_NO_PREFETCH").args([
        "--lang=pt",
        "--internal-preview",
        "--prefetch-video",
        "--filter",
        "all",
        "NativePt123",
    ]);
    assert!(cmd.output().unwrap().status.success());
    std::thread::sleep(std::time::Duration::from_millis(320));
    assert!(h
        .read(".cache/omayt/stream_url_cache.json")
        .contains("native1080.mp4"));
}
