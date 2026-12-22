//! Monitor the system output, transform a rolling PCM window, and drive mpv over IPC.
use crate::config::{unique, App};
use crate::json::Value;
use crate::terminal::{check, Screen};
use draw::{Layout, Style, Track};
use spectrum::{Monitor, Visualizer, CHUNK_BYTES, RATE};
use std::fs::{self, DirBuilder};
use std::io::{self, IsTerminal, Read, Write};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

mod draw;
#[cfg(test)]
mod oracle;
mod spectrum;

const FRAME_PERIOD: Duration = Duration::from_nanos(1_000_000_000 / 60);

// Anchor the schedule to the previous deadline. A slow terminal may skip
// frames, but must not build a backlog of frames to draw in a burst.
fn next_deadline(deadline: Instant, now: Instant) -> Instant {
    let next = deadline + FRAME_PERIOD;
    if next <= now {
        now + FRAME_PERIOD
    } else {
        next
    }
}

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn capture(samples: Arc<Mutex<Monitor>>, pipewire: bool) -> io::Result<Process> {
    let mut cmd = Command::new(if pipewire { "pw-record" } else { "parec" });
    cmd.args(["--raw", "--channels=2"])
        .arg(format!("--rate={RATE}"));
    if pipewire {
        cmd.args([
            "--format=s16",
            "--latency=18ms",
            "-P",
            r#"{"stream.capture.sink":true}"#,
            "-",
        ]);
    } else {
        cmd.args([
            "--format=s16le",
            "--latency-msec=18",
            "-d",
            "@DEFAULT_MONITOR@",
        ]);
    }
    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .stdin(Stdio::null())
        .spawn()?;
    let mut reader = child.stdout.take().unwrap();
    thread::spawn(move || {
        let mut buf = [0u8; CHUNK_BYTES];
        while reader.read_exact(&mut buf).is_ok() {
            samples.lock().unwrap().push(&buf, Instant::now());
        }
    });
    Ok(Process(child))
}

struct SocketDir(PathBuf);
impl Drop for SocketDir {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.0.join("mpv"));
        let _ = fs::remove_dir(&self.0);
    }
}

#[derive(Default)]
struct State {
    time: f64,
    duration: f64,
    volume: u64,
    paused: bool,
    muted: bool,
    disconnected: bool,
    pending: Vec<u8>,
}

impl State {
    fn connect(&mut self, path: &Path) -> io::Result<UnixStream> {
        let mut ipc = UnixStream::connect(path)?;
        self.pending.clear();
        for (id, prop) in ["time-pos", "duration", "volume", "mute", "pause"]
            .iter()
            .enumerate()
        {
            writeln!(
                ipc,
                "{{\"command\":[\"observe_property\",{id},\"{prop}\"]}}"
            )?;
        }
        ipc.set_nonblocking(true)?;
        Ok(ipc)
    }

    fn update(&mut self, socket: &mut impl Read) -> bool {
        let mut buf = [0u8; 4096];
        loop {
            let n = match socket.read(&mut buf) {
                Ok(0) => return false,
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return e.kind() == io::ErrorKind::WouldBlock,
            };
            self.pending.extend_from_slice(&buf[..n]);
            let mut consumed = 0;
            for line in self.pending.split_inclusive(|b| *b == b'\n') {
                if !line.ends_with(b"\n") {
                    break;
                }
                consumed += line.len();
                if let Ok(v) = Value::parse(line) {
                    let data = &v["data"];
                    match (v["name"].text(), data) {
                        ("time-pos", Value::Number(t)) => self.time = t.parse().unwrap_or_default(),
                        ("duration", Value::Number(t)) => {
                            self.duration = t.parse().unwrap_or_default()
                        }
                        ("volume", Value::Number(_)) => self.volume = data.num(),
                        ("mute", Value::Bool(b)) => self.muted = *b,
                        ("pause", Value::Bool(b)) => self.paused = *b,
                        _ => {}
                    }
                }
            }
            self.pending.drain(..consumed);
        }
    }
}

#[derive(PartialEq, Debug)]
pub enum End {
    Done,
    Next,
    Previous,
    Quit,
}

fn control(key: &str) -> Option<&'static str> {
    match key {
        " " | "p" | "P" => Some(r#"["cycle","pause"]"#),
        "m" | "M" => Some(r#"["cycle","mute"]"#),
        "\x1b[C" | "l" | "L" => Some(r#"["seek",5,"relative"]"#),
        "\x1b[D" | "h" | "H" => Some(r#"["seek",-5,"relative"]"#),
        "\x1b[A" | "k" | "K" | "+" | "=" => Some(r#"["add","volume",5]"#),
        "\x1b[B" | "j" | "J" | "-" => Some(r#"["add","volume",-5]"#),
        _ => None,
    }
}

pub fn play(
    app: &App,
    cmd: &mut Command,
    item: &Value,
    playlist: Option<(usize, usize)>,
) -> io::Result<End> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        check(cmd)?;
        return Ok(End::Done);
    }
    let path = std::env::temp_dir().join(format!("omayt-{}", unique()));
    DirBuilder::new().mode(0o700).create(&path)?;
    let dir = SocketDir(path);
    let path = dir.0.join("mpv");
    let mut screen = Screen::open()?;
    let mut mpv = Process(
        cmd.arg(format!("--input-ipc-server={}", path.display()))
            .args([
                "--no-terminal",
                "--really-quiet",
                "--idle=no",
                "--keep-open=no",
            ])
            .stdin(Stdio::null())
            .spawn()?,
    );
    let samples = Arc::new(Mutex::new(Monitor::new()));
    let mut capture_process = capture(samples.clone(), false).ok();
    let mut tried_pw = false;
    let mut socket = None;
    let started = Instant::now();
    let mut state = State {
        volume: 100,
        ..State::default()
    };
    let track = Track::new(app, item, playlist);
    let mut style = Style::Classic;
    let mut dims = screen.size();
    let mut layout = Layout::new(app, &track, dims);
    let mut visualizer = Visualizer::new();
    let mut last_frame = Instant::now();
    let mut deadline = last_frame + FRAME_PERIOD;
    loop {
        if let Some(status) = mpv.0.try_wait()? {
            return if status.success() {
                Ok(End::Done)
            } else {
                Err(io::Error::other(format!("mpv {status}")))
            };
        }
        if let Some(proc) = &mut capture_process {
            if proc.0.try_wait()?.is_some() {
                capture_process = None;
            }
        }
        if capture_process.is_none() && !tried_pw {
            capture_process = capture(samples.clone(), true).ok();
            tried_pw = true;
        }

        let key = screen.key_timeout(deadline.saturating_duration_since(Instant::now()))?;
        match key.as_str() {
            "q" | "Q" | "\x1b" | "\x03" => return Ok(End::Quit),
            "n" | "N" | ">" if playlist.is_some() => return Ok(End::Next),
            "b" | "B" | "<" if playlist.is_some() => return Ok(End::Previous),
            "v" | "V" | "\t" => style = style.next(),
            _ => {}
        }
        if socket.is_none() {
            socket = state.connect(&path).ok();
        }
        if let Some(ipc) = &mut socket {
            if !state.update(ipc) {
                socket = None;
            } else if let Some(command) = control(&key) {
                if writeln!(ipc, "{{\"command\":{command}}}").is_err() {
                    socket = None;
                }
            }
        }
        let tick = Instant::now();
        if tick < deadline {
            continue;
        }
        let dt = tick.duration_since(last_frame);
        last_frame = tick;
        deadline = next_deadline(deadline, tick);
        state.disconnected = socket.is_none() && started.elapsed() >= Duration::from_secs(2);
        let current = screen.size();
        if dims != current {
            dims = current;
            layout = Layout::new(app, &track, dims);
        }
        let input = samples.lock().unwrap().latest(Instant::now());
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs_f64();
        let bars = visualizer.update(layout.count, input.as_ref(), &state, now, dt);
        let frame = layout.render(app, &track, &state, style, bars);
        let mut out = io::stdout().lock();
        out.write_all(frame.as_bytes())?;
        out.flush()?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deadlines_include_render_time_and_skip_overruns() {
        let start = Instant::now();
        let mut deadline = start;
        for _ in 0..60 {
            deadline = next_deadline(deadline, deadline + Duration::from_millis(3));
        }
        assert!((deadline - start).as_micros().abs_diff(1_000_000) <= 1);
        let stall = deadline + Duration::from_millis(150);
        assert_eq!(next_deadline(deadline, stall), stall + FRAME_PERIOD);
    }
    #[test]
    fn ipc_handles_partial_lines_and_multiple_events() {
        let mut state = State::default();
        state.update(&mut &b"{\"name\":\"time-pos\",\"data\":9."[..]);
        assert_eq!(state.time, 0.0);
        state.update(&mut &b"9}\n{\"name\":\"pause\",\"data\":true}\n{\"name\":\"volume\",\"data\":87}\n"[..]);
        assert_eq!((state.time, state.paused, state.volume), (9.9, true, 87));
        state.update(
            &mut &br#"{"name":"duration","data":154.72}
{"name":"mute","data":true}
{"name":"time-pos"}
{"name":"pause","data":null}
"#[..],
        );
        assert_eq!((state.time, state.duration), (9.9, 154.72));
        assert!(state.paused && state.muted);
    }

    #[test]
    fn audio_keys_send_the_expected_mpv_commands() {
        for (keys, command) in [
            (&[" ", "p", "P"][..], r#"["cycle","pause"]"#),
            (&["m", "M"], r#"["cycle","mute"]"#),
            (&["\x1b[C", "l", "L"], r#"["seek",5,"relative"]"#),
            (&["\x1b[D", "h", "H"], r#"["seek",-5,"relative"]"#),
            (&["\x1b[A", "k", "K", "+", "="], r#"["add","volume",5]"#),
            (&["\x1b[B", "j", "J", "-"], r#"["add","volume",-5]"#),
        ] {
            for key in keys {
                assert_eq!(control(key), Some(command));
            }
        }
        assert_eq!(control("v"), None);
    }
}
