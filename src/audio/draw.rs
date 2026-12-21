use super::spectrum::Bar;
use super::State;
use crate::config::App;
use crate::json::Value;
use crate::terminal::{clean, clip, clip_ansi, visible_len, Theme, RESET};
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
    if steps <= 1 {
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
}

impl Layout {
    pub(super) fn new((cols, rows): (usize, usize)) -> Self {
        let bar_width = if cols >= 90 { 2 } else { 1 };
        let count = (cols.saturating_sub(6) / (bar_width + 1)).clamp(1, 72);
        Self {
            cols,
            rows,
            bar_width,
            count,
        }
    }

    fn graph(&self, out: &mut String, theme: &Theme, style: Style, bars: &[Bar]) {
        let height = self.rows.saturating_sub(10);
        let width = self.bar_width;
        let padding = " ".repeat(self.cols.saturating_sub(self.count * (width + 1) - 1) / 2);
        let stereo = style == Style::Stereo;
        let half = height / 2;
        let colors = gradient(theme, if stereo { half } else { height });
        let peak = theme.bold_fg("bright_foreground");

        for row in 0..if stereo { half * 2 } else { height } {
            out.push_str(&padding);
            if stereo && row == half {
                let cell = format!("{}{}{RESET} ", theme.bold_fg("accent"), "━".repeat(width));
                out.push_str(&cell.repeat(self.count));
                out.push_str(EOL);
                continue;
            }
            let lower = stereo && row > half;
            let (level, scale) = if lower {
                (row - half - 1, half - 1)
            } else if stereo {
                (half - row - 1, half)
            } else {
                (height - row - 1, height)
            };
            let color = &colors[level];
            if stereo {
                out.push_str(color);
            }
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
                if !stereo {
                    let peak_row = ((bar.peak * height as f64) as usize).min(height - 1);
                    if glyph != ' ' {
                        out.push_str(color);
                    } else if level > 0 && level == peak_row {
                        out.push_str(&peak);
                        glyph = '▔';
                    }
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
        let cols = self.cols;
        let inner = cols.saturating_sub(6);
        let theme = &app.theme;
        let accent = theme.bold_fg("accent");
        let fg = theme.bold_fg("foreground");
        let text = theme.fg("light_foreground");
        let muted = theme.fg("muted");
        let yellow = theme.bold_fg("yellow");
        let green = theme.bold_fg("green");
        let magenta = theme.bold_fg("magenta");
        let cyan = theme.bold_fg("cyan");
        let red = theme.bold_fg("red");
        let mut out = String::from("\x1b[?2026h\x1b[H");
        if cols < 12 || self.rows < 12 {
            let line = clip(&format!("[q]  󰎆  {}", track.title), cols);
            return format!("{out}{accent}{line}{RESET}\x1b[J\x1b[?2026l");
        }
        out.push_str("\r\n");
        let music = app.tr(
            "Music Mode & Cava Visualizer",
            "Mode musique & visualiseur Cava",
            "Modo música & visualizador Cava",
        );
        let theme_label = app.tr("Theme", "Thème", "Tema");
        let tag = if track.playlist.is_empty() {
            String::new()
        } else {
            format!(" {yellow}{}{RESET}", track.playlist)
        };
        let head = format!(
            "  {accent}╭─ 󰎆 omayt • {music} [{theme_label}: {}]{tag} ",
            theme.name
        );
        let dash = "─".repeat((inner + 2).saturating_sub(visible_len(&head)).max(1));
        let head = clip_ansi(&head, cols - 2);
        write!(out, "{head}{accent}{dash}╮{RESET}{EOL}").unwrap();

        let title = if visible_len(&track.title) > inner - 4 {
            let part = clip_ansi(&track.title, inner.saturating_sub(7));
            format!("{}...", part.trim_end_matches(RESET))
        } else {
            track.title.clone()
        };
        let pad = " ".repeat(inner.saturating_sub(visible_len(&title)));
        write!(
            out,
            "  {accent}│{RESET} {fg}{title}{pad}{RESET} {accent}│{RESET}{EOL}"
        )
        .unwrap();

        let status = if state.disconnected {
            format!(
                "{red}{}{RESET}",
                app.tr(
                    "mpv controls unavailable · q to quit",
                    "Commandes mpv indisponibles · q pour quitter",
                    "Controles do mpv indisponíveis · q para sair",
                )
            )
        } else if state.paused {
            format!(
                "{yellow}⏸ {}{RESET}",
                app.tr("PAUSED", "EN PAUSE", "EM PAUSA")
            )
        } else if state.time <= 0.0 {
            format!(
                "{yellow}⏳ {}{RESET}",
                app.tr(
                    "Connecting stream...",
                    "Connexion au flux...",
                    "Conectando ao stream..."
                )
            )
        } else {
            format!(
                "{green}▶ {}{RESET}",
                app.tr("PLAYING", "EN LECTURE", "REPRODUZINDO")
            )
        };
        let volume = if state.muted {
            format!("{red}󰝟 {}{RESET}", app.tr("MUTE", "MUET", "MUDO"))
        } else {
            format!("{cyan}🔊 {}%{RESET}", state.volume)
        };
        let sep = format!("  {muted}•{RESET}  ");
        let badges = format!(
            "{status}{sep}{volume}{sep}{magenta}🎨 {}{RESET}",
            style.name(app)
        );
        let available = cols.saturating_sub(11 + visible_len(&badges));
        let channel = if available >= 4 || visible_len(&track.channel) <= available {
            format!("{green}󰠃 {}{RESET}{sep}", clip(&track.channel, available))
        } else {
            String::new()
        };
        let info = format!("  {accent}│{RESET} {channel}{badges}");
        out.push_str(&clip_ansi(&info, cols));
        out.push_str(EOL);

        let pos = duration(state.time as u64);
        let (end, ratio) = if state.duration > 0.0 {
            (
                duration(state.duration as u64),
                (state.time / state.duration).clamp(0.0, 1.0),
            )
        } else {
            (track.duration.clone(), 0.0)
        };
        let progress = inner.saturating_sub(28).clamp(16, 64);
        let filled = (ratio * progress as f64) as usize;
        let pbar = format!(
            "{accent}{}{yellow}●{muted}{}{RESET}",
            "━".repeat(filled),
            "─".repeat(progress.saturating_sub(filled + 1))
        );
        let line = format!("  {accent}│{RESET} {text}{pos}{RESET}  {pbar}  {text}{end}{RESET}");
        out.push_str(&clip_ansi(&line, cols));
        write!(
            out,
            "{EOL}  {accent}╰{}╯{RESET}{EOL}{EOL}",
            "─".repeat(inner + 2)
        )
        .unwrap();
        self.graph(&mut out, theme, style, bars);
        out.push_str(EOL);

        let footer = footer(app, !track.playlist.is_empty());
        // Reserve one or two rows for the controls, without scrolling on small terminals.
        let footer = if visible_len(&footer) >= cols * 2 {
            let nav = if track.playlist.is_empty() {
                ""
            } else {
                " [n/b]"
            };
            let space = app.tr("[Space]", "[Espace]", "[Espaço]");
            let quit = app.tr("[q/Esc]", "[q/Échap]", "[q/Esc]");
            clip_ansi(&format!("  {red}{quit}{RESET}  {yellow}{space} [←/→] [↑/↓] [m]{RESET} {magenta}[v]{RESET}{cyan}{nav}{RESET}"), cols)
        } else {
            footer
        };
        out.push_str(&footer);
        out.push_str("\x1b[K");
        if visible_len(&footer) <= cols {
            out.push_str("\r\n");
        }
        out.push_str("\x1b[J\x1b[?2026l");
        out
    }
}

fn footer(app: &App, playlist: bool) -> String {
    let yellow = app.theme.bold_fg("yellow");
    let magenta = app.theme.bold_fg("magenta");
    let cyan = app.theme.bold_fg("cyan");
    let red = app.theme.bold_fg("red");
    let space = app.tr("[Space]", "[Espace]", "[Espaço]");
    let play = app.tr("Play/Pause", "Lecture/Pause", "Reproduzir/Pausar");
    let seek = app.tr("Seek ±5s", "Avancer/Reculer ±5s", "Avançar/voltar ±5s");
    let mute = app.tr("Mute", "Muet", "Mudo");
    let switch = app.tr(
        "Switch Cava Style",
        "Changer de style Cava",
        "Trocar o estilo do Cava",
    );
    let nav = if playlist {
        format!(
            "  {cyan}[n/b]{RESET} {}",
            app.tr("Next/Prev", "Suiv./Préc.", "Próx./Ant.")
        )
    } else {
        String::new()
    };
    let quit = app.tr("[q/Esc]", "[q/Échap]", "[q/Esc]");
    let back = app.tr("Back to TUI", "Retour à la TUI", "Voltar à TUI");
    format!("  {yellow}{space}{RESET} {play}  {yellow}[←/→]{RESET} {seek}  {yellow}[↑/↓]{RESET} Volume  {yellow}[m]{RESET} {mute}  {magenta}[v]{RESET} {switch}{nav}  {red}{quit}{RESET} {back}")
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
        let app = App::new();
        let layout = Layout::new((90, 18));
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
        app.lang = "pt";
        let item = obj!("title" => "日本🎬".repeat(80), "channel" => "a".repeat(120));
        let track = Track::new(&app, &item, Some((1, 20)));
        for (cols, rows) in [
            (8, 8),
            (12, 12),
            (50, 16),
            (80, 24),
            (89, 27),
            (90, 28),
            (300, 32),
        ] {
            let layout = Layout::new((cols, rows));
            let bars = vec![Bar::default(); layout.count];
            for style in [Style::Classic, Style::Stereo, Style::Center] {
                let frame = layout.render(&app, &track, &State::default(), style, &bars);
                let occupied = frame
                    .lines()
                    .map(|s| visible_len(s).max(1).div_ceil(cols))
                    .sum::<usize>();
                assert!(occupied <= rows, "{cols}x{rows} used {occupied} rows");
                assert!(frame.ends_with("\x1b[?2026l"));
            }
        }
    }
}
