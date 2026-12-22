//! Shared menu geometry. Widths are terminal cells, excluding ANSI styling.
use crate::terminal::{clip, clip_ansi, visible_len, Theme, RESET};
use std::io::{self, Write};

pub(crate) fn centered(text: &str, width: usize) -> String {
    let pad = " ".repeat(width.saturating_sub(visible_len(text)) / 2);
    format!("{pad}{text}")
}

pub(super) fn frame(lines: &[String], (cols, rows): (usize, usize)) -> String {
    let top = rows.saturating_sub(lines.len()) / 2;
    let mut frame = String::from("\x1b[?2026h\x1b[H");
    if top > 0 {
        frame.push_str(&"\x1b[K\r\n".repeat(top));
    }
    // Keep the highlighted choice in view, even in a very short pane.
    let focus = lines
        .iter()
        .position(|l| l.contains("┃ ❯"))
        .unwrap_or_default();
    let first = focus
        .saturating_sub(rows / 2)
        .min(lines.len().saturating_sub(rows));
    for (i, line) in lines.iter().skip(first).take(rows).enumerate() {
        if !line.is_empty() {
            frame.push_str(&clip_ansi(line, cols.saturating_sub(1)));
        }
        frame.push_str("\x1b[K");
        if i + top + 1 < rows {
            frame.push_str("\r\n");
        }
    }
    frame.push_str("\x1b[J\x1b[?2026l");
    frame
}

pub(super) fn show(lines: &[String], dims: (usize, usize)) -> io::Result<()> {
    let frame = frame(lines, dims);
    let mut out = io::stdout().lock();
    out.write_all(frame.as_bytes())?;
    out.flush()
}

pub(super) enum Badge<'a> {
    Text(&'a str),
    Filter(bool),
    None,
}

pub(crate) struct Card<'a> {
    pub inner: usize,
    pub selection: String,
    theme: &'a Theme,
    margin: String,
    border: String,
    heading: String,
    muted: String,
    lines: Vec<String>,
}

impl<'a> Card<'a> {
    pub fn new(theme: &'a Theme, cols: usize, min: usize, max: usize, color: &str) -> Self {
        let width = cols
            .saturating_sub(4)
            .clamp(min, max)
            .min(cols.saturating_sub(2));
        let (highlight, blend) = match color {
            "magenta" => ("magenta", 0.18),
            "green" | "blue" => (color, 0.16),
            _ => ("accent", 0.16),
        };
        Self {
            inner: width.saturating_sub(4),
            selection: theme.blend_bg("lighter_background", highlight, blend),
            theme,
            margin: " ".repeat(cols.saturating_sub(width) / 2),
            border: theme.fg(color),
            heading: theme.bold_fg(color),
            muted: theme.fg("muted"),
            lines: Vec::new(),
        }
    }

    pub fn title(&mut self, left: &str, right: &str) {
        let b = &self.border;
        let left = clip(left, self.inner.saturating_sub(2));
        let space = self.inner.saturating_sub(visible_len(&left));
        let mut line = format!(
            "{}{b}╭─ {RESET}{}{left}{RESET}{b} ",
            self.margin, self.heading
        );
        if !right.is_empty() && space >= visible_len(right) + 6 {
            let dashes = "─".repeat(space - visible_len(right) - 4);
            line.push_str(&format!(
                "{dashes} {RESET}{}{right}{RESET}{b} ─╮{RESET}",
                self.muted
            ));
        } else {
            let dashes = "─".repeat(space.saturating_sub(1));
            line.push_str(&format!("{dashes}╮{RESET}"));
        }
        self.lines.push(line);
    }

    pub fn divider(&mut self) {
        self.lines.push(format!(
            "{}{}├{}┤{RESET}",
            self.margin,
            self.muted,
            "─".repeat(self.inner + 2)
        ));
    }

    pub fn line(&mut self, text: &str) {
        self.row(text, "");
    }

    fn row(&mut self, text: &str, background: &str) {
        let content = clip_ansi(text, self.inner);
        let padding = " ".repeat(self.inner.saturating_sub(visible_len(&content)));
        let b = &self.border;
        self.lines.push(format!(
            "{}{b}│{RESET}{background} {content}{padding} {RESET}{b}│{RESET}",
            self.margin
        ));
    }

    pub fn selected(&mut self, text: &str) {
        self.row(text, &self.selection.clone());
    }

    pub(super) fn choice(
        &mut self,
        key: usize,
        icon: &str,
        color: &str,
        label: &str,
        badge: Badge<'_>,
        selected: bool,
    ) {
        let t = self.theme;
        let bg = &self.selection;
        let right = match badge {
            Badge::Text(s) => {
                // Keep the label readable before allocating space to optional badges.
                let room = self.inner.saturating_sub(visible_len(label) + 13);
                if room < visible_len(s) && room < 10 {
                    String::new()
                } else {
                    let s = clip(s, room);
                    if selected {
                        format!("\x1b[22m{}{s} ", t.fg(color))
                    } else {
                        format!("{}{s}{RESET} ", t.fg("dark_foreground"))
                    }
                }
            }
            Badge::Filter(checked) => {
                let mark = if checked {
                    format!(
                        "{}✓{}",
                        t.bold_fg("green"),
                        if selected { "" } else { RESET }
                    )
                } else {
                    " ".into()
                };
                format!("{}{mark} ", if selected { bg } else { "" })
            }
            Badge::None => String::new(),
        };
        let space = self.inner.saturating_sub(visible_len(&right));
        let compact = self.inner < 22;
        let prefix = if compact { 8 } else { 11 };
        let label = clip(
            label,
            space.saturating_sub(prefix + usize::from(!right.is_empty())),
        );
        let gap_after_icon = if compact {
            ""
        } else if visible_len(icon) == 2 {
            " "
        } else {
            "  "
        };
        let icon = if compact { "" } else { icon };
        let left = if selected {
            format!(
                "{}┃ ❯{bg} {}[{key}]{bg} {}{icon}{gap_after_icon}{}{label}",
                self.heading,
                t.bold_fg("yellow"),
                t.bold_fg(color),
                t.bold_fg("bright_foreground")
            )
        } else {
            let icon_color = if matches!(badge, Badge::Filter(_)) {
                t.bold_fg(color)
            } else {
                t.fg(color)
            };
            let fg = t.fg(if matches!(badge, Badge::Text(_)) {
                "foreground"
            } else {
                "light_foreground"
            });
            format!(
                "    {}[{key}]{RESET} {icon_color}{icon}{RESET}{gap_after_icon}{fg}{label}{RESET}",
                self.muted
            )
        };
        let gap = if right.is_empty() {
            0
        } else {
            space.saturating_sub(visible_len(&left)).max(1)
        };
        let row = format!("{left}{}{right}", " ".repeat(gap));
        if selected {
            self.selected(&row);
        } else {
            self.line(&row);
        }
    }

    pub fn input(&mut self, text: &str, placeholder: &str, focused: bool, link: bool) {
        let t = self.theme;
        let bg = t.bg("darker_background");
        let icon = if link {
            format!("{}{}", t.bold_fg("green"), t.icons.link)
        } else {
            format!("{}❯", t.bold_fg("cyan"))
        };
        let cursor = if focused {
            format!("{}▌{bg}", t.bold_fg("yellow"))
        } else {
            String::new()
        };
        let value = if text.is_empty() && focused {
            format!(
                "{cursor}{}{}",
                self.muted,
                clip(
                    placeholder,
                    self.inner.saturating_sub(if link { 4 } else { 8 })
                )
            )
        } else {
            let mut shown = text;
            let mut prefix = "";
            let limit = self.inner.saturating_sub(10);
            if visible_len(text) > limit {
                if link {
                    prefix = "…";
                }
                let limit = limit.saturating_sub(visible_len(prefix));
                let mut width = 0;
                for (i, c) in text.char_indices().rev() {
                    width += visible_len(c.encode_utf8(&mut [0; 4]));
                    if width > limit {
                        shown = &text[i + c.len_utf8()..];
                        break;
                    }
                }
            }
            format!("{}{prefix}{shown}{cursor}", t.bold_fg("bright_foreground"))
        };
        self.row(&format!(" {icon}{bg} {value}"), &bg);
    }

    pub fn finish(mut self) -> Vec<String> {
        self.lines.push(format!(
            "{}{}╰{}╯{RESET}",
            self.margin,
            self.border,
            "─".repeat(self.inner + 2)
        ));
        self.lines
    }
}

pub(super) fn shortcuts(theme: &Theme, actions: &[(&str, &str, &str)], sep: &str) -> String {
    let muted = theme.fg("muted");
    actions
        .iter()
        .map(|&(color, key, label)| {
            format!("{}{key}{RESET} {muted}{label}{RESET}", theme.bold_fg(color))
        })
        .collect::<Vec<_>>()
        .join(sep)
}
