use crate::config::App;
use std::collections::HashMap;
use std::env;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, IsTerminal, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

pub mod icons;
mod width;
use width::cells;

pub const RESET: &str = "\x1b[0m";

fn visible_chars(s: &str) -> impl Iterator<Item = (usize, char)> + '_ {
    let mut chars = s.char_indices().peekable();
    std::iter::from_fn(move || loop {
        let (i, c) = chars.next()?;
        if c == '\x1b' {
            match chars.peek().map(|&(_, ch)| ch) {
                Some('[') => {
                    chars.next();
                    for (_, part) in chars.by_ref() {
                        if ('@'..='~').contains(&part) {
                            break;
                        }
                    }
                }
                Some(']' | 'P' | '_' | '^' | 'X') => {
                    chars.next();
                    while let Some((_, part)) = chars.next() {
                        if part == '\x07' || part == '\u{9c}' {
                            break;
                        }
                        if part == '\x1b' && matches!(chars.peek(), Some((_, '\\'))) {
                            chars.next();
                            break;
                        }
                    }
                }
                _ => {}
            }
        } else if !c.is_control() {
            return Some((i, c));
        }
    })
}

/// Never pass control sequences from media metadata through fzf --ansi.
pub fn clean(s: &str) -> String {
    if !s.chars().any(char::is_control) {
        return s.to_owned();
    }
    visible_chars(s).map(|(_, c)| c).collect()
}

pub fn visible_len(text: &str) -> usize {
    if text.bytes().all(|b| (0x20..0x7f).contains(&b)) {
        return text.len();
    }
    visible_chars(text).map(|(_, c)| cells(c)).sum()
}

/// Clip a trusted, already styled line without cutting a control sequence.
pub fn clip_ansi(text: &str, max: usize) -> String {
    let mut used = 0;
    for (i, ch) in visible_chars(text) {
        used += cells(ch);
        if used > max {
            return format!("{}{RESET}", &text[..i]);
        }
    }
    text.to_owned()
}

pub fn clip(text: &str, max: usize) -> String {
    let s = clean(text);
    if s.chars().map(cells).sum::<usize>() <= max {
        return s;
    }
    if max <= 3 {
        return ".".repeat(max);
    }
    let mut used = 0;
    let mut out: String = s
        .chars()
        .take_while(|&ch| {
            used += cells(ch);
            used < max
        })
        .collect();
    out.push('…');
    out
}

#[derive(Clone)]
pub struct Theme {
    pub icons: &'static icons::Icons,
    pub name: String,
    colors: HashMap<String, String>,
}

impl Theme {
    pub fn load(dir: &Path) -> Self {
        let raw = fs::read_to_string(dir.join("theme.name")).unwrap_or_default();
        let mut name = String::new();
        let mut initial = true;
        for ch in clean(raw.trim()).replace('-', " ").chars() {
            if initial {
                name.extend(ch.to_uppercase());
            } else {
                name.extend(ch.to_lowercase());
            }
            initial = !ch.is_alphabetic();
        }
        if name.is_empty() {
            name = "Omarchy".into();
        }
        let mut colors = HashMap::new();
        let file = fs::read_to_string(dir.join("theme/colors.toml"))
            .or_else(|_| fs::read_to_string("/usr/share/omarchy/themes/catppuccin/colors.toml"))
            .unwrap_or_default();
        for line in file.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let v = value.trim().trim_start_matches(['"', '\'']);
            if let Some(hex) = v.get(..7) {
                if hex.starts_with('#') && hex[1..].bytes().all(|b| b.is_ascii_hexdigit()) {
                    colors.insert(key.trim().to_string(), hex.to_string());
                }
            }
        }
        Self {
            name,
            colors,
            icons: &icons::NERD,
        }
    }

    fn hex(&self, key: &str) -> &str {
        if let Some(v) = self.colors.get(key) {
            return v;
        }
        match key {
            "accent" | "blue" => "#89b4fa",
            "cyan" => "#94e2d5",
            "red" => "#f38ba8",
            "green" => "#a6e3a1",
            "yellow" => "#f9e2af",
            "magenta" => "#f5c2e7",
            "background" => "#1e1e2e",
            "selection" => "#45475a",
            "muted" => "#585b70",
            "dark_background" => "#161622",
            "darker_background" => "#101019",
            "lighter_background" => "#313244",
            "dark_foreground" => "#6c7086",
            "light_foreground" => "#bac2de",
            "orange" => "#f6b6ab",
            _ => "#cdd6f4",
        }
    }

    pub fn rgb(&self, color: &str) -> [u8; 3] {
        let n = u32::from_str_radix(&self.hex(color)[1..], 16).unwrap_or_default();
        [(n >> 16) as u8, (n >> 8) as u8, n as u8]
    }

    pub fn fg(&self, color: &str) -> String {
        let [r, g, b] = self.rgb(color);
        format!("\x1b[38;2;{r};{g};{b}m")
    }

    pub fn bold_fg(&self, color: &str) -> String {
        let [r, g, b] = self.rgb(color);
        format!("\x1b[1;38;2;{r};{g};{b}m")
    }

    pub fn bg(&self, color: &str) -> String {
        let [r, g, b] = self.rgb(color);
        format!("\x1b[48;2;{r};{g};{b}m")
    }

    pub fn blend_bg(&self, from: &str, to: &str, weight: f64) -> String {
        let (a, b) = (self.rgb(from), self.rgb(to));
        let [r, g, b] = std::array::from_fn(|i| {
            let start = f64::from(a[i]);
            (start + (f64::from(b[i]) - start) * weight.clamp(0., 1.)) as u8
        });
        format!("\x1b[48;2;{r};{g};{b}m")
    }

    fn fzf(&self) -> String {
        let fields = [
            ("bg", "background"),
            ("bg+", "lighter_background"),
            ("preview-bg", "dark_background"),
            ("fg", "foreground"),
            ("fg+", "bright_foreground"),
            ("hl", "accent"),
            ("hl+", "yellow"),
            ("info", "cyan"),
            ("prompt", "accent"),
            ("pointer", "red"),
            ("marker", "green"),
            ("spinner", "magenta"),
            ("header", "light_foreground"),
            ("border", "accent"),
            ("preview-border", "muted"),
            ("label", "accent"),
            ("preview-label", "cyan"),
            ("gutter", "background"),
        ];
        fields
            .iter()
            .map(|(name, key)| format!("{name}:{}", self.hex(key)))
            .collect::<Vec<_>>()
            .join(",")
    }
}

pub fn installed(name: &str) -> bool {
    env::split_paths(&env::var_os("PATH").unwrap_or_default()).any(|p| {
        p.join(name)
            .metadata()
            .is_ok_and(|m| m.is_file() && m.mode() & 0o111 != 0)
    })
}

pub fn input(prompt: &str) -> io::Result<String> {
    print!("{prompt} > ");
    io::stdout().flush()?;
    let mut answer = String::new();
    if io::stdin().read_line(&mut answer)? == 0 {
        return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
    }
    Ok(clean(answer.trim()))
}

pub fn pause() {
    if io::stdin().is_terminal() {
        let _ = input("↵ Enter");
    }
}

pub fn check(cmd: &mut Command) -> io::Result<()> {
    let status = cmd.status()?;
    if status.success() {
        return Ok(());
    }
    Err(io::Error::other(format!(
        "{} ({status})",
        cmd.get_program().to_string_lossy()
    )))
}

pub fn copy(app: &App, url: &str) -> io::Result<()> {
    let mut cmd = if installed("wl-copy") {
        Command::new("wl-copy")
    } else {
        let mut x = Command::new("xclip");
        x.args(["-selection", "clipboard"]);
        x
    };
    let mut child = cmd.stdin(Stdio::piped()).spawn()?;
    child.stdin.take().unwrap().write_all(url.as_bytes())?;
    if !child.wait()?.success() {
        return Err(io::Error::other("clipboard"));
    }
    let msg = app.tr("Link copied", "Lien copié", "Link copiado");
    app.message(msg);
    let _ = Command::new("notify-send")
        .args(["omayt", msg])
        .stderr(Stdio::null())
        .status();
    Ok(())
}

type Dimensions = (usize, usize);

fn parse_size(line: &str) -> Option<Dimensions> {
    let mut fields = line.split_whitespace();
    let rows = fields.next()?.parse::<usize>().ok()?;
    let cols = fields.next()?.parse::<usize>().ok()?;
    (rows > 0 && cols > 0).then_some((cols.min(500), rows.min(200)))
}

// The helper belongs to the terminal's foreground group, so it receives
// SIGWINCH without installing unsafe signal handlers in the Rust process.
// The timed read lets Bash dispatch pending traps. EOF means the parent left.
struct ResizeWatch {
    child: Child,
    updates: Receiver<Dimensions>,
}

impl ResizeWatch {
    fn start() -> io::Result<Self> {
        let mut child = Command::new("bash")
            .args([
                "--noprofile",
                "--norc",
                "-c",
                r#"
                trap 'stty -F /dev/tty size' WINCH
                stty -F /dev/tty size || exit 1
                while :; do
                    read -r -t 0.1 stop
                    (( $? > 128 )) || break
                done
            "#,
            ])
            .env_remove("BASH_ENV")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let stdout = child.stdout.take().unwrap();
        let (tx, updates) = mpsc::channel();
        let watch = Self { child, updates };
        std::thread::Builder::new().spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Some(dims) = parse_size(&line) {
                    if tx.send(dims).is_err() {
                        break;
                    }
                }
            }
        })?;
        Ok(watch)
    }
}

impl Drop for ResizeWatch {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Restore the terminal on errors, early returns and unwinding.
pub struct Screen {
    tty: File,
    saved: String,
    dims: Dimensions,
    resize: Option<ResizeWatch>,
    checked: Instant,
}

impl Screen {
    pub fn open() -> io::Result<Self> {
        let tty = File::open("/dev/tty")?;
        let output = Command::new("stty")
            .args(["-F", "/dev/tty", "-g"])
            .output()?;
        if !output.status.success() {
            return Err(io::Error::other("stty"));
        }
        let saved = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let resize = ResizeWatch::start().ok();
        let initial = resize
            .as_ref()
            .and_then(|watch| watch.updates.recv_timeout(Duration::from_millis(500)).ok());
        let screen = Self {
            tty,
            saved,
            dims: initial.unwrap_or_else(Self::query_size),
            resize: resize.filter(|_| initial.is_some()),
            checked: Instant::now(),
        };
        check(
            Command::new("stty").args(["-F", "/dev/tty", "raw", "-echo", "min", "0", "time", "0"]),
        )?;
        print!("\x1b[?1049h\x1b[?25l\x1b[2J");
        io::stdout().flush()?;
        Ok(screen)
    }

    fn query_size() -> Dimensions {
        Command::new("stty")
            .args(["-F", "/dev/tty", "size"])
            .output()
            .ok()
            .and_then(|out| parse_size(&String::from_utf8_lossy(&out.stdout)))
            .unwrap_or((80, 24))
    }

    pub fn size(&mut self) -> Dimensions {
        if let Some(watch) = &self.resize {
            loop {
                match watch.updates.try_recv() {
                    Ok(dims) => self.dims = dims,
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        self.resize = None;
                        break;
                    }
                }
            }
        }
        if self.resize.is_none() && self.checked.elapsed() >= Duration::from_secs(1) {
            self.checked = Instant::now();
            self.dims = Self::query_size();
        }
        self.dims
    }

    // VMIN=VTIME=0. Read exactly one key so a pasted search, rapid arrow
    // repeats and a following Enter remain separate events.
    fn byte(&mut self, timeout: Duration) -> io::Result<Option<u8>> {
        let started = Instant::now();
        let mut byte = [0];
        loop {
            match self.tty.read(&mut byte) {
                Ok(1) => return Ok(Some(byte[0])),
                Err(e) if e.kind() != io::ErrorKind::Interrupted => return Err(e),
                _ => {}
            }
            let left = timeout.saturating_sub(started.elapsed());
            if left.is_zero() {
                return Ok(None);
            }
            std::thread::sleep(left.min(Duration::from_millis(4)));
        }
    }

    pub fn key_timeout(&mut self, timeout: Duration) -> io::Result<String> {
        let Some(first) = self.byte(timeout)? else {
            return Ok(String::new());
        };
        let mut bytes = vec![first];
        if first == 0x1b {
            while let Some(b) = self.byte(Duration::from_millis(15))? {
                bytes.push(b);
                if !matches!(bytes[1], b'[' | b'O')
                    || (bytes.len() >= 3 && (0x40..=0x7e).contains(&b))
                    || bytes.len() >= 16
                {
                    break;
                }
            }
            match bytes.as_slice() {
                [0x1b, b'O', b'A'..=b'D' | b'H' | b'F'] => bytes[1] = b'[',
                b"\x1b[1~" => return Ok("\x1b[H".into()),
                b"\x1b[4~" => return Ok("\x1b[F".into()),
                b"\x1bF" => return Ok("\x1bf".into()),
                _ => {}
            }
        } else {
            let count = match first {
                0xc2..=0xdf => 1,
                0xe0..=0xef => 2,
                0xf0..=0xf4 => 3,
                _ => 0,
            };
            for _ in 0..count {
                let Some(b) = self.byte(Duration::from_millis(20))? else {
                    break;
                };
                bytes.push(b);
            }
        }
        Ok(String::from_utf8(bytes).unwrap_or_default())
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        let _ = Command::new("stty")
            .args(["-F", "/dev/tty", &self.saved])
            .status();
        let _ = write!(io::stdout(), "{RESET}\x1b[?25h\x1b[?1049l");
        let _ = io::stdout().flush();
    }
}

#[derive(Default)]
pub struct Picker<'a> {
    pub label: &'a str,
    pub prompt: &'a str,
    pub header: &'a str,
    pub keys: &'a str,
    pub preview: &'a str,
    pub position: usize,
    pub search: bool,
}

pub struct Selection {
    pub query: String,
    pub key: String,
    pub id: String,
}

impl Picker<'_> {
    pub fn run(&self, app: &App, rows: &str) -> io::Result<Option<Selection>> {
        let mut fzf = Command::new("fzf");
        fzf.env("SHELL", "/bin/sh")
            .env("OMAYT_LANG", app.lang)
            .env("OMAYT_EXE", env::current_exe()?)
            .args([
                "--ansi",
                "--layout=reverse",
                "--border=rounded",
                "--height=100%",
                "--delimiter=\t",
                "--with-nth=2..",
                "--header-first",
                "--print-query",
            ])
            .arg(format!("--border-label= {} ", clean(self.label)))
            .arg(format!(
                "--prompt={}  {} > ",
                app.theme.icons.search, self.prompt
            ))
            .arg(format!("--header={}", self.header))
            .arg(format!("--color={}", app.theme.fzf()))
            .arg(format!("--expect={}", self.keys))
            .arg(format!("--bind=load:pos({})", self.position.max(1)));
        if let Some(base) = app.cache.parent().filter(|_| app.cache.ends_with("omayt")) {
            fzf.env("XDG_CACHE_HOME", base);
        }
        if self.search {
            fzf.args(["--disabled", "--bind=change:first,ctrl-f:toggle-search"]);
        }
        if !self.preview.is_empty() {
            let (icon, label) = if self.preview.starts_with("--internal-preview ") {
                fzf.args(["--tabstop=1", "--freeze-right=1", "--ellipsis="]);
                (
                    app.theme.icons.image,
                    app.tr(
                        "HD Thumbnail & Details",
                        "Vignette HD & détails",
                        "Miniatura HD & detalhes",
                    ),
                )
            } else {
                (
                    app.theme.icons.cover,
                    app.tr(
                        "Cover Art & Metadata",
                        "Jaquette & métadonnées",
                        "Capa & Metadados",
                    ),
                )
            };
            fzf.args([
                "--border-label-pos=3",
                "--preview-window=right,48%,border-rounded,wrap,<54(down,48%,border-rounded,wrap)",
                "--bind=resize:refresh-preview",
            ])
            .arg(format!("--preview-label= {icon} {label} "))
            .arg(format!("--preview=\"$OMAYT_EXE\" {}", self.preview));
        }
        let mut child = fzf.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
        let mut pipe = child.stdin.take().unwrap();
        let output = std::thread::scope(|scope| {
            scope.spawn(move || pipe.write_all(rows.as_bytes()));
            child.wait_with_output()
        })?;
        if !output.status.success() || output.stdout.is_empty() {
            return Ok(None);
        }
        let result = String::from_utf8_lossy(&output.stdout);
        let mut lines = result.lines();
        let query = clean(lines.next().unwrap_or("").trim());
        let key = lines.next().unwrap_or("").to_string();
        let id = lines
            .next()
            .unwrap_or("")
            .split('\t')
            .next()
            .unwrap_or("")
            .to_string();
        Ok(Some(Selection { query, key, id }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strips_terminal_sequences() {
        assert_eq!(clean("\x1b]52;c;AAAA\x07\x1b[31mred\x1b[0m"), "red");
        assert_eq!(clean("\x1b]0;title\x1b\\done"), "done");
        assert_eq!(clean("a\tb\nc\x07d\x7fe\u{9b}f"), "abcdef");
        assert_eq!(
            clean("日本語 🎬 ünïcode \u{f0c1}"),
            "日本語 🎬 ünïcode \u{f0c1}"
        );
    }

    #[test]
    fn measures_cells_without_ansi_or_combining_marks() {
        let text = "\x1b[1;38;2;255;0;0m󰎆 e\u{301}東京🎬\x1b[0m";
        assert_eq!(visible_len(text), 9);
        assert_eq!(clip(text, 6), "󰎆 e\u{301}東…");
        assert_eq!(clip(text, 3), "...");
        assert_eq!(clip_ansi(text, 9), text);
        assert_eq!(clip_ansi(text, 4), "\x1b[1;38;2;255;0;0m󰎆 e\u{301}\x1b[0m");
    }
}
