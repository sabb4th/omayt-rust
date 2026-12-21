use super::centered;
use crate::terminal::{Theme, RESET};
use std::fmt::Write;

const LOGO: [&str; 6] = [
    " ██████╗ ███╗   ███╗ █████╗ ██╗   ██╗████████╗",
    "██╔═══██╗████╗ ████║██╔══██╗╚██╗ ██╔╝╚══██╔══╝",
    "██║   ██║██╔████╔██║███████║ ╚████╔╝    ██║   ",
    "██║   ██║██║╚██╔╝██║██╔══██║  ╚██╔╝     ██║   ",
    "╚██████╔╝██║ ╚═╝ ██║██║  ██║   ██║      ██║   ",
    " ╚═════╝ ╚═╝     ╚═╝╚═╝  ╚═╝   ╚═╝      ╚═╝   ",
];

const BLOCKS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];

pub(super) struct Intro {
    stops: [[u8; 3]; 7],
    subtitle: String,
    compact: String,
}

impl Intro {
    pub(super) fn new(theme: &Theme) -> Self {
        let stops = ["cyan", "blue", "accent", "magenta", "red", "yellow", "cyan"]
            .map(|key| theme.rgb(key));
        let red = theme.bold_fg("red");
        let fg = theme.bold_fg("foreground");
        let muted = theme.fg("muted");
        let cyan = theme.bold_fg("cyan");
        let accent = theme.bold_fg("accent");
        let version = env!("CARGO_PKG_VERSION");
        let subtitle = format!(
            "{red}󰗃{RESET}  {fg}OMARCHY YOUTUBE TUI{RESET} {muted}•{RESET} {cyan}v{version}{RESET}"
        );
        let compact = format!(
            "{red}󰗃{RESET}  {accent}omayt{RESET} {muted}•{RESET} {fg}Omarchy YouTube TUI{RESET} {cyan}v{version}{RESET}"
        );
        Self {
            stops,
            subtitle,
            compact,
        }
    }

    fn color(&self, position: f64) -> [u8; 3] {
        let segments = self.stops.len() - 1;
        let point = position.rem_euclid(1.0) * segments as f64;
        let i = (point as usize).min(segments - 1);
        let fraction = point - i as f64;
        std::array::from_fn(|channel| {
            let start = self.stops[i][channel] as f64;
            let end = self.stops[i + 1][channel] as f64;
            (start + (end - start) * fraction) as u8
        })
    }

    fn cell(&self, output: &mut String, position: f64, glyph: char) {
        let [r, g, b] = self.color(position);
        write!(output, "\x1b[1;38;2;{r};{g};{b}m{glyph}").unwrap();
    }

    fn equalizer(&self, seconds: f64, reverse: bool) -> String {
        let mut bars = String::with_capacity(112);
        for bar in 0..4 {
            let i = if reverse { 3 - bar } else { bar } as f64;
            let wave = ((seconds * 3.2 + i * 0.9).sin() + 1.0) * 0.5;
            let level = (wave * 7.0 + 0.35) as usize;
            self.cell(&mut bars, i / 4.0 * 0.5 + seconds * 0.08, BLOCKS[level]);
        }
        bars.push_str(RESET);
        bars
    }

    pub(super) fn render(&self, seconds: f64, cols: usize, rows: usize) -> Vec<String> {
        if rows < 27 || cols < 54 {
            return vec![centered(&self.compact, cols)];
        }
        let width = LOGO[0].chars().count();
        let pad = " ".repeat(cols.saturating_sub(width) / 2);
        let mut lines = Vec::with_capacity(LOGO.len() + 1);
        for (row, text) in LOGO.iter().enumerate() {
            let mut line = String::with_capacity(pad.len() + width * 26);
            line.push_str(&pad);
            for (col, glyph) in text.chars().enumerate() {
                if glyph == ' ' {
                    line.push(' ');
                    continue;
                }
                // Keep the gradient anchored to the logo, independent of the terminal and frame rate.
                let position = col as f64 / width as f64 * 0.65
                    + row as f64 / LOGO.len() as f64 * 0.25
                    - seconds * 0.16;
                self.cell(&mut line, position, glyph);
            }
            line.push_str(RESET);
            lines.push(line);
        }
        let left = self.equalizer(seconds, false);
        let right = self.equalizer(seconds, true);
        lines.push(centered(
            &format!("{left}  {}  {right}", self.subtitle),
            cols,
        ));
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terminal::clean;
    use std::path::Path;

    #[test]
    fn diagonal_colors_match_the_eva01_reference() {
        let mut intro = Intro::new(&Theme::load(Path::new("/dev/null")));
        intro.stops = [
            [153, 139, 236],
            [121, 121, 216],
            [121, 121, 216],
            [180, 104, 181],
            [218, 67, 60],
            [255, 106, 107],
            [153, 139, 236],
        ];
        let start = intro.render(0.0, 100, 28);
        assert!(start[0]
            .trim_start()
            .starts_with("\x1b[1;38;2;150;137;234m█\x1b[1;38;2;147;135;232m█"));
        assert!(start[1]
            .trim_start()
            .starts_with("\x1b[1;38;2;145;134;231m█"));
        let frame = intro.render(1.625, 100, 28);
        assert!(frame[0].trim_start().starts_with("\x1b[1;38;2;237;87;84m█"));
        for (row, text) in LOGO.iter().enumerate() {
            assert_eq!(clean(&frame[row]), centered(text, 100));
        }
    }

    #[test]
    fn equalizers_move_in_mirror_image() {
        let intro = Intro::new(&Theme::load(Path::new("/dev/null")));
        for (seconds, left, right) in [(0.0, "▄▇█▆", "▆█▇▄"), (0.65, "▇▅▂▁", "▁▂▅▇")]
        {
            let frame = intro.render(seconds, 100, 28);
            let title = clean(&frame[6]);
            assert!(title.trim_start().starts_with(left));
            assert!(title.contains("OMARCHY YOUTUBE TUI"));
            assert!(title.ends_with(right));
        }
    }

    #[test]
    fn small_terminals_use_a_compact_heading() {
        let intro = Intro::new(&Theme::load(Path::new("/dev/null")));
        assert_eq!(intro.render(0.0, 53, 28).len(), 1);
        assert_eq!(intro.render(0.0, 54, 26).len(), 1);
        assert_eq!(intro.render(0.0, 54, 27).len(), 7);
    }
}
