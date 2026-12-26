use super::spectrum::Bar;
use super::State;
use crate::config::App;
use crate::json::Value;
use crate::menu::{centered, Card};
use crate::terminal::{clean, clip, visible_len, Theme, RESET};
use crate::youtube::{display_duration, duration};
use std::fmt::Write;

const BLOCKS: [char; 9] = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
const EOL: &str = "\x1b[K\r\n";

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Style {
    Classic,
    Stereo,
    Center,
}

impl Style {
    pub(super) fn next(self) -> Self {
        match self {
            Self::Classic => Self::Stereo,
            Self::Stereo => Self::Center,
            Self::Center => Self::Classic,
        }
    }

    fn name(self, app: &App) -> &'static str {
        match self {
            Self::Classic => app.tr(
                "Cava Classic Bars",
                "Barres classiques Cava",
                "Barras clássicas Cava",
            ),
            Self::Stereo => app.tr(
                "Stereo Mirror (Monstercat)",
                "Miroir stéréo (Monstercat)",
                "Espelho estéreo (Monstercat)",
            ),
            Self::Center => app.tr(
                "Center Symmetrical",
                "Centré symétrique",
                "Centralizado simétrico",
            ),
        }
    }
}

pub(super) struct Track {
    title: String,
    channel: String,
    duration: String,
    playlist: String,
}

impl Track {
    pub(super) fn new(app: &App, item: &Value, playlist: Option<(usize, usize)>) -> Self {
        let local = !item["path"].text().is_empty();
        let channel = if local {
            let artist = clean(item["artist"].text().trim());
            let album = clean(item["album"].text().trim());
            if artist.is_empty() {
                app.tr(
                    "Local File • ~/Videos/omayt",
                    "Fichier local • ~/Videos/omayt",
                    "Arquivo local • ~/Videos/omayt",
                )
                .into()
            } else if !album.is_empty() && album != artist {
                format!("{artist} • {album}")
            } else {
                artist
            }
        } else if item["channel"].text().is_empty() {
            app.tr(
                "YouTube • Direct Link",
                "YouTube • Lien direct",
                "YouTube • Link direto",
            )
            .into()
        } else {
            clean(item["channel"].text())
        };
        let duration = match item["duration"].text() {
            "" | "0" => "--:--".to_string(),
            _ if local => duration(item["duration"].num()),
            _ => display_duration(app, item),
        };
        let title = crate::explorer::title(app, item["title"].text());
        Self {
            title,
            channel,
            duration,
            playlist: playlist
                .map(|(index, count)| format!("[{index}/{count}]"))
                .unwrap_or_default(),
        }
    }
}

fn gradient(theme: &Theme, steps: usize) -> Vec<String> {
    let stops = ["cyan", "blue", "accent", "magenta", "yellow", "red"].map(|key| theme.rgb(key));
    if steps == 1 {
        return vec![theme.bold_fg("cyan")];
    }
    (0..steps)
        .map(|row| {
            let t = row as f64 / (steps - 1) as f64;
            let position = t * (stops.len() - 1) as f64;
            let i = (position as usize).min(stops.len() - 2);
            let [r, g, b] = std::array::from_fn(|ch| {
                let start = stops[i][ch] as f64;
                (start + (stops[i + 1][ch] as f64 - start) * (position - i as f64)) as u8
            });
            let bold = if t > 0.75 { "1;" } else { "" };
            format!("\x1b[{bold}38;2;{r};{g};{b}m")
        })
        .collect()
}

pub(super) struct Layout {
    cols: usize,
    rows: usize,
    bar_width: usize,
    pub(super) count: usize,
    footer: Vec<String>,
    colors: Vec<String>,
    stereo_colors: Vec<String>,
}

impl Layout {
    pub(super) fn new(app: &App, track: &Track, (cols, rows): (usize, usize)) -> Self {
        let width = cols.saturating_sub(6);
        let bar_width = if cols < 90 { 1 } else { (width / 72).max(2) };
        let count = (width / (bar_width + 1)).clamp(1, 72);
        let footer = footer(app, !track.playlist.is_empty(), cols, rows);
        let panel = if boxed(cols, rows) { 5 } else { 3 };
        let gaps = if rows >= 16 { 3 } else { 0 };
        let height = rows.saturating_sub(panel + gaps + footer.len() + 1);
        Self {
            cols,
            rows,
            bar_width,
            count,
            footer,
            colors: gradient(&app.theme, height),
            stereo_colors: gradient(&app.theme, height / 2),
        }
    }

    fn graph(&self, out: &mut String, theme: &Theme, style: Style, bars: &[Bar]) {
        let height = self.colors.len();
        let width = self.bar_width;
        let padding = " ".repeat(self.cols.saturating_sub(self.count * (width + 1) - 1) / 2);
        let stereo = style == Style::Stereo && height >= 3;
        let half = height / 2;
        let colors = if stereo {
            &self.stereo_colors
        } else {
            &self.colors
        };
        let peak = theme.bold_fg("bright_foreground");

        for row in 0..height {
            out.push_str(&padding);
            if stereo && row == half {
                out.push_str(&theme.bold_fg("accent"));
                for col in 0..self.count {
                    if col != 0 {
                        out.push(' ');
                    }
                    for _ in 0..width {
                        out.push('━');
                    }
                }
                out.push_str(RESET);
                out.push_str(EOL);
                continue;
            }
            let lower = stereo && row > half;
            let (level, scale) = if lower {
                (row - half - 1, height - half - 1)
            } else if stereo {
                (half - row - 1, half)
            } else {
                (height - row - 1, height)
            };
            let color = &colors[level];
            let mut active = "";
            for col in 0..self.count {
                if col != 0 {
                    out.push(' ');
                }
                let src = if style == Style::Center {
                    (col.abs_diff(self.count / 2) * 2).min(self.count - 1)
                } else {
                    col
                };
                let bar = &bars[src];
                let amplitude = if stereo {
                    bar.levels[usize::from(lower)]
                } else {
                    (bar.levels[0] + bar.levels[1]) * 0.5
                };
                let remain = amplitude * scale as f64 - level as f64;
                let mut glyph = if lower && remain < 1.0 {
                    if remain > 0.35 {
                        '▀'
                    } else {
                        ' '
                    }
                } else {
                    BLOCKS[(remain * 8.0).clamp(0.0, 8.0) as usize]
                };
                if !stereo
                    && glyph == ' '
                    && level > 0
                    && level == ((bar.peak * height as f64) as usize).min(height - 1)
                {
                    glyph = '▔';
                }
                let next = if glyph == '▔' { &peak } else { color };
                if glyph != ' ' && active != next {
                    out.push_str(next);
                    active = next;
                }
                for _ in 0..width {
                    out.push(glyph);
                }
            }
            out.push_str(RESET);
            out.push_str(EOL);
        }
    }

    pub(super) fn render(
        &self,
        app: &App,
        track: &Track,
        state: &State,
        style: Style,
        bars: &[Bar],
    ) -> String {
        let (cols, rows) = (self.cols, self.rows);
        let theme = &app.theme;
        let fg = theme.bold_fg("foreground");
        let yellow = theme.bold_fg("yellow");
        let mut out = String::with_capacity(cols * rows * 2 + 1024);
        out.push_str("\x1b[?2026h\x1b[H");
        if cols < 12 || rows < 5 {
            let line = clip(&format!("[q] {}", track.title), cols.saturating_sub(1));
            return format!("{out}{fg}{line}{RESET}\x1b[J\x1b[?2026l");
        }
        let spacious = rows >= 16;
        if spacious {
            out.push_str(EOL);
        }
        if boxed(cols, rows) {
            let mut card = Card::new(theme, cols, 0, cols, "accent");
            let music = app.tr("Music mode", "Mode musique", "Modo música");
            let mut heading = format!("{} omayt", theme.icons.music);
            if visible_len(&heading) + visible_len(music) + 3 + visible_len(&track.playlist) + 6
                <= card.inner
            {
                write!(heading, " • {music}").unwrap();
            }
            card.title(&heading, &track.playlist);
            card.line(&format!("{fg}{}{RESET}", clip(&track.title, card.inner)));
            card.line(&info(app, track, state, style, card.inner));
            card.line(&progress(theme, track, state, card.inner));
            for line in card.finish() {
                out.push_str(&line);
                out.push_str(EOL);
            }
        } else {
            let inner = cols - 2;
            let tag = if track.playlist.is_empty() || track.playlist.len() + 5 > inner {
                String::new()
            } else {
                format!("{} ", track.playlist)
            };
            let title = clip(&track.title, inner - tag.len());
            write!(
                out,
                " {yellow}{tag}{fg}{title}{RESET}{EOL} {}{EOL} {}{EOL}",
                info(app, track, state, style, inner),
                progress(theme, track, state, inner)
            )
            .unwrap();
        }
        if spacious {
            out.push_str(EOL);
        }
        self.graph(&mut out, theme, style, bars);
        if spacious {
            out.push_str(EOL);
        }
        for line in &self.footer {
            out.push_str(line);
            out.push_str(EOL);
        }
        out.push_str("\x1b[J\x1b[?2026l");
        out
    }
}

fn boxed(cols: usize, rows: usize) -> bool {
    cols >= 34 && rows >= 10
}

fn info(app: &App, track: &Track, state: &State, style: Style, width: usize) -> String {
    let theme = &app.theme;
    let (color, icon, status) = if state.disconnected {
        (
            "red",
            "!",
            app.tr(
                "mpv controls unavailable",
                "Commandes mpv indisponibles",
                "Controles do mpv indisponíveis",
            ),
        )
    } else if state.paused {
        ("yellow", "Ⅱ", app.tr("Paused", "En pause", "Em pausa"))
    } else if state.time <= 0.0 {
        (
            "yellow",
            "…",
            app.tr("Connecting", "Connexion", "Conectando"),
        )
    } else {
        (
            "green",
            "▶",
            app.tr("Playing", "En lecture", "Reproduzindo"),
        )
    };
    let volume = if state.muted {
        format!(
            "{}{}{RESET}",
            theme.bold_fg("red"),
            app.tr("Mute", "Muet", "Mudo")
        )
    } else {
        format!(
            "{}{} {}%{RESET}",
            theme.bold_fg("cyan"),
            theme.icons.volume,
            state.volume
        )
    };
    let sep = format!(" {}•{RESET} ", theme.fg("muted"));
    let color = theme.bold_fg(color);
    let mut badges = format!("{color}{icon} {status}{RESET}{sep}{volume}");
    if visible_len(&badges) > width {
        badges = format!("{color}{icon}{RESET} {volume}");
    }
    if visible_len(&badges) > width {
        return format!("{color}{icon}{RESET}");
    }
    let style = style.name(app);
    // Reserve room for the artist before adding the optional visualizer name.
    if visible_len(&badges) + visible_len(style) + 6 + visible_len(&track.channel).min(12) <= width
    {
        write!(badges, "{sep}{}{style}{RESET}", theme.bold_fg("magenta")).unwrap();
    }
    let remaining = width.saturating_sub(visible_len(&badges) + 3);
    if remaining >= 4 && !track.channel.is_empty() {
        let channel = clip(&track.channel, remaining);
        format!(
            "{}{channel}{RESET}{sep}{badges}",
            theme.fg("light_foreground")
        )
    } else {
        badges
    }
}

fn progress(theme: &Theme, track: &Track, state: &State, width: usize) -> String {
    let pos = duration(state.time as u64);
    let (end, ratio) = if state.duration > 0.0 {
        (
            duration(state.duration as u64),
            (state.time / state.duration).clamp(0.0, 1.0),
        )
    } else {
        (track.duration.clone(), 0.0)
    };
    let times = visible_len(&pos) + visible_len(&end);
    if times + 6 > width {
        return if times < width {
            format!("{pos}/{end}")
        } else {
            clip(&pos, width)
        };
    }
    let track_width = width - times - 2;
    let filled = ((track_width - 1) as f64 * ratio) as usize;
    format!(
        "{pos} {}{}{}●{}{}{RESET} {end}",
        theme.bold_fg("accent"),
        "━".repeat(filled),
        theme.bold_fg("yellow"),
        theme.fg("muted"),
        "─".repeat(track_width - filled - 1)
    )
}

fn footer(app: &App, playlist: bool, cols: usize, rows: usize) -> Vec<String> {
    let width = cols.saturating_sub(2);
    let space = app.tr("[Space]", "[Espace]", "[Espaço]");
    let mut controls = vec![
        (
            "yellow",
            space,
            app.tr("Play/Pause", "Lecture/Pause", "Reproduzir/Pausar"),
        ),
        ("yellow", "[←/→]", "±5s"),
        ("yellow", "[↑/↓]", "Volume"),
        ("yellow", "[m]", app.tr("Mute", "Muet", "Mudo")),
        ("magenta", "[v]", app.tr("Style", "Style", "Estilo")),
    ];
    if playlist {
        controls.push((
            "cyan",
            "[n/b]",
            app.tr("Next/Prev", "Suiv./Préc.", "Próx./Ant."),
        ));
    }
    controls.push(("red", "[q]", app.tr("Back", "Retour", "Voltar")));
    // Try full captions first, then keys alone. Split only between commands.
    for captions in [true, false] {
        let items: Vec<_> = controls
            .iter()
            .map(|&(color, key, label)| {
                let color = app.theme.bold_fg(color);
                if captions {
                    format!("{color}{key}{RESET} {label}")
                } else {
                    format!("{color}{key}{RESET}")
                }
            })
            .collect();
        let sep = if captions { "  " } else { " " };
        let line = items.join(sep);
        if visible_len(&line) <= width {
            return vec![centered(&line, cols)];
        }
        if rows >= 8 {
            // Pick the most balanced pair that fits the window.
            let (left, right) = (1..items.len())
                .map(|i| (items[..i].join(sep), items[i..].join(sep)))
                .min_by_key(|(a, b)| visible_len(a).max(visible_len(b)))
                .unwrap();
            if visible_len(&left).max(visible_len(&right)) <= width {
                return vec![centered(&left, cols), centered(&right, cols)];
            }
        }
    }
    vec![centered("[p] [q]", cols)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_track_has_artist_album_duration_and_queue_position() {
        let mut app = App::new();
        app.lang = "pt";
        let item = obj!("path" => "local.flac", "title" => "\x1b[31mTeste", "artist" => "A",
                        "album" => "B", "duration" => 165u64);
        let track = Track::new(&app, &item, Some((2, 3)));
        assert_eq!(track.title, "Teste");
        assert_eq!(track.channel, "A • B");
        assert_eq!(track.duration, "02:45");
        assert_eq!(track.playlist, "[2/3]");
    }

    #[test]
    fn styles_place_the_same_bass_bar_in_different_positions() {
        let mut app = App::new();
        app.lang = "pt";
        let track = Track::new(&app, &Value::Null, None);
        let layout = Layout::new(&app, &track, (90, 18));
        assert_eq!(layout.count, 28);
        let mut bars = vec![Bar::default(); layout.count];
        bars[0].levels = [1.0, 0.25];
        bars[0].peak = 1.0;
        let rows = |style| {
            let mut output = String::new();
            layout.graph(&mut output, &app.theme, style, &bars);
            output.lines().map(clean).collect::<Vec<_>>()
        };
        let classic = rows(Style::Classic);
        assert!(classic[0].starts_with("   ▔▔"));
        assert!(classic[7].starts_with("   ██"));
        let stereo = rows(Style::Stereo);
        assert!(stereo[0].starts_with("   ██"));
        assert_eq!(stereo[4].matches("━━").count(), 28);
        assert!(stereo[5].starts_with("   ▀▀"));
        let center = rows(Style::Center);
        assert_eq!(center[7].find('█'), Some(3 + 14 * 3));
    }

    #[test]
    fn resizing_never_scrolls_the_frame() {
        let mut app = App::new();
        let item = obj!("title" => "日本🎬".repeat(80), "channel" => "a".repeat(120));
        let state = State {
            time: 3600.0,
            duration: 3600.0,
            volume: 100,
            ..State::default()
        };
        for lang in ["pt", "en", "fr"] {
            app.lang = lang;
            let track = Track::new(&app, &item, Some((1, 20)));
            for (cols, rows) in [
                (8, 4),
                (12, 5),
                (18, 7),
                (24, 8),
                (33, 9),
                (34, 10),
                (42, 15),
                (50, 16),
                (64, 18),
                (80, 24),
                (89, 27),
                (90, 28),
                (98, 27),
                (160, 32),
                (300, 50),
                (500, 200),
            ] {
                let layout = Layout::new(&app, &track, (cols, rows));
                let bars = vec![Bar::default(); layout.count];
                for style in [Style::Classic, Style::Stereo, Style::Center] {
                    let frame = layout.render(&app, &track, &state, style, &bars);
                    assert!(frame.ends_with("\x1b[?2026l"));
                    assert!(frame.lines().count() <= rows);
                    assert!(frame.contains("[q]"));
                    for line in frame.lines() {
                        assert!(visible_len(line) < cols, "{cols}x{rows} {}", clean(line));
                    }
                    if boxed(cols, rows) {
                        let panel: Vec<_> = frame
                            .lines()
                            .filter(|s| s.contains(['╭', '│', '╰']))
                            .map(clean)
                            .collect();
                        assert_eq!(panel.len(), 5);
                        for (line, end) in panel.iter().zip(['╮', '│', '│', '│', '╯']) {
                            assert_eq!(visible_len(line), cols - 2);
                            assert!(line.ends_with(end));
                        }
                        assert!(panel[0].contains("[1/20]"));
                        assert!(panel[3].ends_with("● 1:00:00 │"));
                        assert!(frame.contains("[n/b]") && frame.contains("[v]"));
                    }
                }
            }
        }
    }
}
