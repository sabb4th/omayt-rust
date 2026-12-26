use super::card::{shortcuts, Badge, Card};
use super::{modal, Action};
use crate::config::{load, App};
use crate::terminal::{clean, clip, installed, visible_len, Screen, RESET};
use crate::youtube::{self, labels, FILTERS};
use std::io::{self, IsTerminal};
use std::process::Command;

pub fn choose_filter(app: &App, current: usize) -> io::Result<Option<usize>> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(io::ErrorKind::NotConnected.into());
    }
    filter(app, &mut Screen::open()?, current)
}

fn filter(app: &App, screen: &mut Screen, current: usize) -> io::Result<Option<usize>> {
    let mut selected = current;
    loop {
        let key = modal(screen, |(cols, _)| {
            filter_lines(app, cols, current, selected)
        })?;
        match key.as_str() {
            "\x1b" | "\x03" | "q" | "Q" => return Ok(None),
            "\r" | "\n" => return Ok(Some(selected)),
            "\x1b[B" | "j" | "J" | "\t" | "\x1bf" => selected = (selected + 1) % FILTERS.len(),
            "\x1b[A" | "k" | "K" => selected = (selected + FILTERS.len() - 1) % FILTERS.len(),
            s if matches!(s.as_bytes(), [b'0'..=b'9']) => {
                return Ok(Some((s.as_bytes()[0] - b'0') as usize))
            }
            _ => {}
        }
    }
}

fn filter_lines(app: &App, cols: usize, current: usize, selected: usize) -> Vec<String> {
    let theme = &app.theme;
    let mut card = Card::new(theme, cols, 52, 66, "magenta");
    let title = app.tr("Search Filter", "Filtre de recherche", "Filtro de pesquisa");
    card.title(
        &format!("{} {title}", theme.icons.filter),
        app.tr("Esc: Cancel", "Échap : annuler", "Esc: cancelar"),
    );
    for (i, label) in labels(app).iter().enumerate() {
        card.choice(
            i,
            theme.icons.filters[i],
            "accent",
            label,
            Badge::Filter(i == current),
            i == selected,
        );
    }
    card.divider();
    let enter = app.tr("[Enter]", "[Entrée]", "[Enter]");
    let cancel = (
        "red",
        app.tr("[Esc]", "[Échap]", "[Esc]"),
        app.tr("Cancel", "Annuler", "Cancelar"),
    );
    let mut hint = shortcuts(
        theme,
        &[
            ("yellow", enter, app.tr("Apply", "Appliquer", "Aplicar")),
            ("yellow", "[↑/↓]", app.tr("Move", "Naviguer", "Mover")),
            (
                "yellow",
                "[0-9]",
                app.tr("Quick pick", "Choix rapide", "Atalho"),
            ),
            cancel,
        ],
        "  ",
    );
    if visible_len(&hint) + 1 > card.inner {
        hint = shortcuts(
            theme,
            &[
                ("yellow", enter, app.tr("Apply", "OK", "Aplicar")),
                ("yellow", "[0-9]", app.tr("Pick", "Choix", "Escolher")),
                cancel,
            ],
            "  ",
        );
    }
    card.line(&format!(" {hint}"));
    card.finish()
}

fn is_combining_or_modifier(ch: char) -> bool {
    matches!(
        ch as u32,
        0x0300..=0x036f
            | 0x1ab0..=0x1aff
            | 0x1dc0..=0x1dff
            | 0x200d
            | 0x20d0..=0x20ff
            | 0xfe00..=0xfe0f
            | 0xfe20..=0xfe2f
            | 0x1f3fb..=0x1f3ff
    )
}

fn is_regional_indicator(ch: char) -> bool {
    matches!(ch as u32, 0x1f1e6..=0x1f1ff)
}

fn pop_grapheme(text: &mut String) {
    loop {
        let Some(ch) = text.pop() else {
            return;
        };
        if is_combining_or_modifier(ch) {
            continue;
        }
        if is_regional_indicator(ch) && text.chars().next_back().is_some_and(is_regional_indicator)
        {
            text.pop();
        }
        if text.ends_with('\u{200d}') {
            text.pop();
            continue;
        }
        break;
    }
}

fn delete_last_word(text: &mut String) {
    while text.ends_with(char::is_whitespace) {
        text.pop();
    }
    while text.chars().next_back().is_some_and(|c| !c.is_whitespace()) {
        pop_grapheme(text);
    }
}

fn read_clipboard_text() -> Option<String> {
    let args: &[&str] = if installed("wl-paste") {
        &["0.5s", "wl-paste", "--no-newline"]
    } else if installed("xclip") {
        &["0.5s", "xclip", "-o", "-selection", "clipboard"]
    } else {
        return None;
    };
    Command::new("timeout")
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            clean(&String::from_utf8_lossy(&o.stdout).replace(['\r', '\n', '\t'], " "))
                .trim()
                .to_string()
        })
        .filter(|s| !s.is_empty())
}

pub(super) fn edit(text: &mut String, key: &str) -> bool {
    match key {
        "\x15" => text.clear(),
        "\x17" | "\x1b\x7f" | "\x1b\x08" => delete_last_word(text),
        "\x16" => {
            if let Some(pasted) = read_clipboard_text() {
                text.push_str(&pasted);
            }
        }
        "\x7f" | "\x08" | "\x1b[3~" => pop_grapheme(text),
        _ if key.chars().count() == 1 && !key.starts_with(char::is_control) => text.push_str(key),
        _ => return false,
    }
    true
}

#[derive(Default)]
struct Search {
    music: bool,
    recent: Vec<String>,
    cursor: usize, // 0 is the input field, 1..=recent.len() are history rows
    query: String,
    filter: usize,
}

impl Search {
    fn render(&self, app: &App, cols: usize) -> Vec<String> {
        let theme = &app.theme;
        let accent = theme.bold_fg("accent");
        let magenta = theme.bold_fg("magenta");
        let green = theme.bold_fg("green");
        let muted = theme.fg("muted");
        let txt = theme.fg("light_foreground");
        let (icon, title) = if self.music {
            (
                theme.icons.music,
                app.tr(
                    "Search Music (Cava Mode)",
                    "Chercher de la musique (mode Cava)",
                    "Buscar música (modo Cava)",
                ),
            )
        } else {
            (
                theme.icons.search,
                app.tr(
                    "Search YouTube",
                    "Rechercher sur YouTube",
                    "Buscar no YouTube",
                ),
            )
        };
        let mut card = Card::new(
            theme,
            cols,
            52,
            74,
            if self.music { "magenta" } else { "cyan" },
        );
        card.selection = theme.blend_bg("lighter_background", "accent", 0.16);
        card.title(
            &format!("{icon} {title}"),
            app.tr("Esc: Back", "Échap : retour", "Esc: voltar"),
        );
        card.line("");
        card.input(
            &self.query,
            app.tr(
                "Type a search or channel/ (e.g. raimundo/)...",
                "Tapez une recherche ou chaîne/ (ex. raimundo/)...",
                "Digite uma busca ou canal/ (ex.: raimundo/)...",
            ),
            self.cursor == 0,
            false,
        );
        let filter = app.tr("Filter:", "Filtre :", "Filtro:");
        let color = if self.filter == 0 { &txt } else { &magenta };
        card.line(&format!(
            " {magenta}{} {filter}{RESET} {color}{} {}{RESET}  {muted}[Tab / Alt+F]{RESET}",
            theme.icons.filter,
            theme.icons.filters[self.filter],
            labels(app)[self.filter]
        ));
        let tip = clip(
            app.tr(
                "Tip: type channel/ (e.g. raimundo/) or channel/topic for channel videos",
                "Astuce : tapez chaîne/ (ex. raimundo/) ou chaîne/sujet pour une chaîne",
                "Dica: digite canal/ (ex.: raimundo/) ou canal/termo para vídeos do canal",
            ),
            card.inner.saturating_sub(4),
        );
        card.line(&format!(
            " {green}{}{RESET} {muted}{tip}{RESET}",
            theme.icons.channel
        ));
        if !self.recent.is_empty() {
            card.divider();
            let recent = app.tr("Recent Searches", "Recherches récentes", "Buscas recentes");
            let down = app.tr(
                "(use ↓ to select)",
                "(↓ pour sélectionner)",
                "(use ↓ para selecionar)",
            );
            card.line(&format!(
                "{accent}{} {recent}{RESET} {muted}{down}{RESET}",
                theme.icons.history
            ));
            for (i, q) in self.recent.iter().enumerate() {
                let q = clip(q, card.inner.saturating_sub(8));
                if i + 1 == self.cursor {
                    card.selected(&format!(
                        "{accent}┃ ❯{} {}{q}",
                        card.selection,
                        theme.bold_fg("bright_foreground")
                    ));
                } else {
                    card.line(&format!("    {muted}•{RESET} {txt}{q}{RESET}"));
                }
            }
        }
        card.divider();
        let enter = app.tr("[Enter]", "[Entrée]", "[Enter]");
        let filter_key = ("magenta", "[Alt+F]", app.tr("Filter", "Filtre", "Filtro"));
        let back = (
            "red",
            app.tr("[Esc]", "[Échap]", "[Esc]"),
            app.tr("Back", "Retour", "Voltar"),
        );
        let mut hint = shortcuts(
            theme,
            &[
                ("yellow", enter, app.tr("Search", "Chercher", "Buscar")),
                filter_key,
                ("yellow", "[↑/↓]", app.tr("Recent", "Récents", "Recentes")),
                ("yellow", "[Ctrl+U]", app.tr("Clear", "Effacer", "Limpar")),
                back,
            ],
            "  ",
        );
        if visible_len(&hint) + 1 > card.inner {
            hint = shortcuts(
                theme,
                &[
                    ("yellow", enter, app.tr("Search", "OK", "Buscar")),
                    filter_key,
                    back,
                ],
                "  ",
            );
        }
        card.line(&format!(" {hint}"));
        card.finish()
    }

    fn action(&self) -> Option<Action> {
        let query = if self.cursor == 0 {
            self.query.trim()
        } else {
            &self.recent[self.cursor - 1]
        };
        (!query.is_empty() || self.music).then(|| Action::Search {
            query: query.to_owned(),
            filter: self.filter,
            music: self.music,
        })
    }

    fn input(&mut self, key: &str) {
        match key {
            "\t" => self.filter = (self.filter + 1) % FILTERS.len(),
            "\x1b[B" => self.cursor = (self.cursor + 1).min(self.recent.len()),
            "\x1b[A" => self.cursor = self.cursor.saturating_sub(1),
            _ if edit(&mut self.query, key) => self.cursor = 0,
            _ => {}
        }
    }
}

pub(super) fn search(app: &App, screen: &mut Screen, music: bool) -> io::Result<Option<Action>> {
    let recent = load(&app.config.join("search_history.json"))
        .list()
        .iter()
        .take(6)
        .map(|q| clean(q.text()))
        .collect();
    let mut search = Search {
        music,
        recent,
        ..Search::default()
    };
    loop {
        let key = modal(screen, |(cols, _)| search.render(app, cols))?;
        match key.as_str() {
            "\x1b" | "\x03" => return Ok(None),
            "\x1bf" | "\x06" => {
                if let Some(picked) = filter(app, screen, search.filter)? {
                    search.filter = picked;
                }
            }
            "\r" | "\n" => {
                if let Some(action) = search.action() {
                    return Ok(Some(action));
                }
            }
            key => search.input(key),
        }
    }
}

#[derive(Default)]
struct Link {
    url: String,
    clipboard: bool,
    mode: usize,
}

impl Link {
    fn render(&self, app: &App, cols: usize) -> Vec<String> {
        let theme = &app.theme;
        let mut card = Card::new(theme, cols, 54, 74, "green");
        let title = app.tr(
            "Play Link / Direct URL",
            "Lire un lien / une URL directe",
            "Reproduzir link / URL direta",
        );
        card.title(
            &format!("{} {title}", theme.icons.link),
            app.tr("Esc: Back", "Échap : retour", "Esc: voltar"),
        );
        card.line("");
        if self.clipboard {
            let detected = app.tr(
                "YouTube link detected in the clipboard!",
                "Lien YouTube détecté dans le presse-papiers !",
                "Link do YouTube detectado na área de transferência!",
            );
            card.line(&format!(
                " {}✓{RESET} {}{detected}{RESET}",
                theme.bold_fg("green"),
                theme.fg("light_foreground")
            ));
        }
        card.input(
            &self.url,
            app.tr(
                "Paste the YouTube video URL or ID...",
                "Collez l’URL ou l’ID de la vidéo YouTube...",
                "Cole a URL ou o ID do vídeo do YouTube...",
            ),
            true,
            true,
        );
        card.line("");
        card.divider();
        let mode = app.tr("Playback Mode", "Mode de lecture", "Modo de reprodução");
        let switch = app.tr(
            "(Tab or ↑/↓ to switch)",
            "(Tab ou ↑/↓ pour changer)",
            "(Tab ou ↑/↓ para trocar)",
        );
        card.line(&format!(
            "{}{mode}{RESET} {}{switch}{RESET}",
            theme.bold_fg("accent"),
            theme.fg("muted")
        ));
        let modes = [
            (
                theme.icons.video,
                "accent",
                app.tr(
                    "MPV Window (Wayland • VA-API)",
                    "Fenêtre MPV (Wayland • VA-API)",
                    "Janela MPV (Wayland • VA-API)",
                ),
            ),
            (
                theme.icons.music,
                "magenta",
                app.tr(
                    "Audio Only + Cava Visualizer",
                    "Audio seul + visualiseur Cava",
                    "Somente áudio + visualizador Cava",
                ),
            ),
            (
                theme.icons.downloads,
                "yellow",
                app.tr(
                    "Download Video (MP4) or Audio (MP3/M4A)",
                    "Télécharger vidéo (MP4) ou audio (MP3/M4A)",
                    "Baixar vídeo (MP4) ou áudio (MP3/M4A)",
                ),
            ),
        ];
        for (i, (icon, color, label)) in modes.iter().enumerate() {
            card.choice(i + 1, icon, color, label, Badge::None, self.mode == i);
        }
        card.divider();
        let open = (
            "yellow",
            app.tr("[Enter]", "[Entrée]", "[Enter]"),
            app.tr("Open", "Ouvrir", "Abrir"),
        );
        let switch = ("yellow", "[↑/↓]", app.tr("Mode", "Mode", "Modo"));
        let clear = ("yellow", "[Ctrl+U]", app.tr("Clear", "Effacer", "Limpar"));
        let back = (
            "red",
            app.tr("[Esc]", "[Échap]", "[Esc]"),
            app.tr("Back", "Retour", "Voltar"),
        );
        let mut hint = shortcuts(theme, &[open, switch, clear, back], "  ");
        if visible_len(&hint) + 1 > card.inner {
            hint = shortcuts(theme, &[open, switch, back], "  ");
        }
        card.line(&format!(" {hint}"));
        card.finish()
    }
}

fn paste_clipboard() -> Option<String> {
    read_clipboard_text().filter(|s| youtube::extract_id(s).is_some())
}

pub(super) fn link(app: &App, screen: &mut Screen) -> io::Result<Option<Action>> {
    let url = paste_clipboard().unwrap_or_default();
    let mut link = Link {
        clipboard: !url.is_empty(),
        url,
        mode: 0,
    };
    loop {
        let key = modal(screen, |(cols, _)| link.render(app, cols))?;
        match key.as_str() {
            "\x1b" | "\x03" => return Ok(None),
            "\r" | "\n" if !link.url.trim().is_empty() => {
                return Ok(Some(Action::Link(link.url.trim().to_owned(), link.mode)))
            }
            "\t" | "\x1b[B" => link.mode = (link.mode + 1) % 3,
            "\x1b[A" => link.mode = (link.mode + 2) % 3,
            key if edit(&mut link.url, key) => link.clipboard = false,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_music_search_reuses_current_list() {
        let mut state = Search::default();
        assert!(state.action().is_none());
        state.music = true;
        state.input("\t");
        assert!(
            matches!(state.action(), Some(Action::Search {query,filter:1,music:true}) if query.is_empty())
        );
        for _ in 1..FILTERS.len() {
            state.input("\t");
        }
        assert_eq!(state.filter, 0);
    }

    #[test]
    fn history_navigation_preserves_typed_unicode() {
        let mut search = Search {
            recent: vec!["jazz".into(), "日本語".into()],
            ..Search::default()
        };
        for key in ["p", "é", "🎵", "\x7f", "\x1b[B", "\x1b[B", "\x1b[B"] {
            search.input(key);
        }
        assert!(matches!(search.action(),Some(Action::Search {query,..}) if query=="日本語"));
        search.input("s");
        assert!(matches!(search.action(),Some(Action::Search {query,..}) if query=="pés"));
        search.input("\x1b[B");
        search.input("\x15");
        assert!(search.action().is_none());
        assert_eq!(search.cursor, 0);
    }

    #[test]
    fn word_deletion_and_grapheme_safe_backspace() {
        let mut s = String::from("música 🇧🇷");
        assert!(edit(&mut s, "\x7f"));
        assert_eq!(s, "música ");
        s.push_str("e\u{301} bom");
        assert!(edit(&mut s, "\x17"));
        assert_eq!(s, "música e\u{301} ");
        assert!(edit(&mut s, "\x1b\x7f"));
        assert_eq!(s, "música ");
    }

    #[test]
    fn filters_mark_current_and_highlight_cursor_separately() {
        let mut app = App::new();
        app.theme.icons = &crate::terminal::icons::NERD;
        app.lang = "pt";
        let lines = filter_lines(&app, 100, 1, 9);
        assert!(clean(&lines[2]).contains("Hoje"));
        assert!(lines[2].contains('✓'));
        assert!(clean(&lines[10]).contains("┃ ❯ [9] 󰑋  Ao vivo"));
        assert!(!lines[10].contains('✓'));
        assert!(lines[10].contains(&app.theme.blend_bg("lighter_background", "magenta", 0.18)));
    }

    #[test]
    fn dialogs_fit_terminal_cells_with_wide_text() {
        let mut app = App::new();
        let search = Search {
            music: true,
            query: "日本語".repeat(64),
            recent: vec!["👍".repeat(60)],
            cursor: 1,
            filter: 7,
        };
        let link = Link {
            url: "https://youtu.be/".repeat(10),
            clipboard: true,
            mode: 2,
        };
        for language in ["pt", "en", "fr"] {
            app.lang = language;
            for cols in [36, 54, 66, 80, 100] {
                for lines in [
                    search.render(&app, cols),
                    link.render(&app, cols),
                    filter_lines(&app, cols, 0, 3),
                ] {
                    let end = visible_len(&lines[0]);
                    assert!(end <= cols);
                    for line in &lines {
                        assert_eq!(visible_len(line), end, "{}", clean(line));
                    }
                }
            }
        }
    }
}
