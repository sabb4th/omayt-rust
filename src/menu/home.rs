use super::card::{centered, shortcuts, Badge, Card};
use crate::config::{load, App};
use crate::media;
use crate::terminal::{clean, clip, visible_len, RESET};

struct Item {
    icon: &'static str,
    color: &'static str,
    label: &'static str,
    short: &'static str,
    badge: String,
    description: &'static str,
}

// The logo is animated. Keep file system reads and layout of the static rows
// out of the frame loop.
pub(super) struct Home {
    items: Vec<Item>,
    recent: Vec<String>,
}

pub(super) fn count(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

impl Home {
    pub fn load(app: &App) -> Self {
        let state = load(&app.cache.join("state.json"));
        let resume = crate::explorer::last_search(app, &state).len();
        let query = clean(state["query"].text().trim());
        let watched = crate::explorer::history(app).len();
        let recent = load(&app.config.join("search_history.json"))
            .list()
            .iter()
            .take(4)
            .map(|q| clip(q.text(), 18))
            .collect();
        let files = media::files(app).unwrap_or_default();
        let songs = files
            .iter()
            .filter(|file| media::kind(file) == Some("audio"))
            .count();
        let videos = files.len() - songs;
        let downloads = if songs > 0 && videos > 0 {
            let video_word = if videos == 1 {
                app.tr("vid", "vid.", "vídeo")
            } else {
                app.tr("vids", "vid.", "vídeos")
            };
            let song_word = if songs == 1 {
                app.tr("song", "titre", "música")
            } else {
                app.tr("songs", "titres", "músicas")
            };
            format!("{videos} {video_word} • {songs} {song_word}")
        } else if files.is_empty() {
            app.tr("empty", "vide", "vazio").into()
        } else {
            count(files.len(), app.tr("file", "fichier", "arquivo"))
        };
        let icons = app.theme.icons;
        let video = app.tr("video", "vidéo", "vídeo");
        let items = vec![
            Item {
                icon: icons.search, color: "cyan",
                label: app.tr("Search YouTube", "Rechercher sur YouTube", "Buscar no YouTube"),
                short: app.tr("Search", "Chercher", "Buscar"),
                badge: app.tr("HD Search","Recherche HD","Busca HD").into(),
                description: app.tr("Search YouTube videos with HD Sixel/Kitty thumbnails",
                    "Chercher des vidéos YouTube avec vignettes HD Sixel/Kitty",
                    "Buscar vídeos do YouTube com miniaturas HD Sixel/Kitty"),
            },
            if resume > 0 {
                Item {
                    icon: icons.resume, color: "accent",
                    label: app.tr("Resume last search", "Reprendre la recherche", "Retomar última busca"),
                    short: app.tr("Resume", "Reprendre", "Retomar"),
                    badge: if query.is_empty() { count(resume,video) } else {format!("“{}” • {resume}", clip(&query,14))},
                    description: app.tr("Reopen the results and filter from your last search",
                        "Retrouver les résultats et le filtre de la dernière recherche",
                        "Reabrir os resultados e o filtro da última busca"),
                }
            } else {
                Item {
                    icon: icons.video, color: "accent",
                    label: app.tr("Open TUI Explorer", "Ouvrir l’explorateur TUI", "Abrir o explorador TUI"),
                    short: app.tr("Explore", "Explorer", "Explorar"),
                    badge: app.tr("Explorer","Explorer","Explorar").into(),
                    description: app.tr("Opens the main fzf interface directly with Sixel/Kitty thumbnail preview",
                        "Ouvre directement l’interface fzf avec l’aperçu des vignettes Sixel/Kitty",
                        "Abre direto a interface fzf com preview de miniaturas Sixel/Kitty"),
                }
            },
            Item {
                icon: icons.history, color: "yellow",
                label: app.tr("Video History","Historique des vidéos","Histórico de vídeos"),
                short: app.tr("History", "Historique", "Histórico"),
                badge: count(watched, video),
                description: app.tr("Review and rewatch the latest videos opened in omayt",
                    "Revoir et relancer les dernières vidéos ouvertes dans omayt",
                    "Rever e reassistir aos últimos vídeos abertos no omayt"),
            },
            Item {
                icon: icons.music, color: "magenta",
                label: app.tr("Music Mode (Cava Visualizer)", "Mode musique (visualiseur Cava)", "Modo música (visualizador Cava)"),
                short: app.tr("Music", "Musique", "Música"),
                badge: "FFT 60 FPS".into(),
                description: app.tr("Listen to songs in audio mode with a 60 FPS Cava spectrum",
                    "Écouter des morceaux en mode audio avec un spectre Cava à 60 FPS",
                    "Ouvir músicas no modo áudio com espectro Cava a 60 FPS"),
            },
            Item {
                icon: icons.link, color: "green",
                label: app.tr("Play Link / Direct URL", "Lire un lien / une URL directe", "Reproduzir link / URL direta"),
                short: app.tr("Play link", "Lien", "Abrir link"),
                badge: "MPV / Cava".into(),
                description: app.tr("Paste a YouTube link (auto-detects clipboard) and choose the player",
                    "Coller un lien YouTube (détection automatique du presse-papiers) et choisir le lecteur",
                    "Colar um link do YouTube (detecta a área de transferência) e escolher o player"),
            },
            Item {
                icon: icons.downloads, color: "blue",
                label: app.tr("Downloads Library", "Bibliothèque de téléchargements", "Biblioteca de downloads"),
                short: app.tr("Library", "Biblio.", "Biblioteca"),
                badge: downloads,
                description: app.tr("Browse & play local videos/music in ~/Videos/omayt with cover art and metadata",
                    "Parcourir et lire vidéos/musiques dans ~/Videos/omayt avec jaquette et tags",
                    "Explorar e reproduzir vídeos/músicas em ~/Videos/omayt com capa e metadados"),
            },
            Item {
                icon: icons.settings, color: "orange",
                label: app.tr("Settings & Diagnostics", "Paramètres & diagnostics", "Ajustes & diagnóstico"),
                short: app.tr("Settings", "Paramètres", "Ajustes"),
                badge: app.theme.name.clone(),
                description: app.tr("Icons, language, dependencies, Omarchy palette, cache and VA-API",
                    "Icônes, langue, dépendances, palette Omarchy, cache et VA-API",
                    "Ícones, idioma, dependências, paleta Omarchy, cache e VA-API"),
            },
            Item {
                icon: icons.quit, color: "red",
                label: app.tr("Quit omayt","Quitter omayt","Sair do omayt"),
                short: app.tr("Quit", "Quitter", "Sair"),
                badge: "q / Esc".into(),
                description: app.tr("Closes omayt and returns to your terminal",
                    "Ferme omayt et revient à votre terminal", "Fecha o omayt e volta ao seu terminal"),
            },
        ];
        Self { items, recent }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn render(&self, app: &App, (cols, rows): (usize, usize), selected: usize) -> Vec<String> {
        let theme = &app.theme;
        let muted = theme.fg("muted");
        let txt = theme.fg("light_foreground");
        let mut lines = Vec::new();
        if cols < 24 {
            for (i, item) in self.items.iter().enumerate() {
                let marker = if i == selected { "┃ ❯" } else { "   " };
                let key = (i + 1) % self.items.len();
                lines.push(format!(
                    "{}{marker} {key} {}{RESET}",
                    theme.bold_fg(item.color),
                    clip(item.short, cols.saturating_sub(7))
                ));
            }
            return lines;
        }
        if rows >= 17 {
            lines.push(String::new());
        }
        let mut card = Card::new(theme, cols, 52, 76, "accent");
        let title = app.tr("Main Menu", "Menu principal", "Menu principal");
        let subtitle = if card.inner >= 58 {
            app.tr("HD Sixel • Cava", "Sixel HD • Cava", "Sixel HD • Cava")
        } else {
            ""
        };
        card.title(&format!("{} {title}", theme.icons.video), subtitle);
        for (i, item) in self.items.iter().enumerate() {
            if i == 6 && rows >= 14 {
                card.divider();
            }
            card.choice(
                (i + 1) % self.items.len(),
                item.icon,
                item.color,
                if card.inner < 43 {
                    item.short
                } else {
                    item.label
                },
                if card.inner < 36 {
                    Badge::None
                } else {
                    Badge::Text(&item.badge)
                },
                i == selected,
            );
        }
        if rows >= 14 && cols >= 42 {
            card.divider();
            let info = theme.icons.info;
            let description = clip(
                self.items[selected].description,
                card.inner.saturating_sub(4 + visible_len(info)),
            );
            card.line(&format!(
                " {}{info}{RESET}  {txt}{description}{RESET}",
                theme.bold_fg("cyan")
            ));
        }
        let width = card.inner + 4;
        lines.extend(card.finish());
        if rows >= 25 && !self.recent.is_empty() {
            let label = app.tr("Recent:", "Récents :", "Recentes:");
            let history = theme.icons.history;
            let mut used = visible_len(history) + visible_len(label) + 3;
            let mut chunks = Vec::new();
            for q in &self.recent {
                used += visible_len(q) + if chunks.is_empty() { 0 } else { 5 };
                if used > width {
                    break;
                }
                chunks.push(format!("{txt}{q}{RESET}"));
            }
            if !chunks.is_empty() {
                let recent = chunks.join(&format!("  {muted}•{RESET}  "));
                lines.push(centered(
                    &format!("{muted}{history} {label}{RESET}  {recent}"),
                    cols,
                ));
            }
        }
        let nav = app.tr("Navigate", "Naviguer", "Navegar");
        let enter = app.tr("[Enter]", "[Entrée]", "[Enter]");
        let open = app.tr("Open", "Ouvrir", "Abrir");
        let search = app.tr("Search", "Chercher", "Buscar");
        let quit = app.tr("Quit", "Quitter", "Sair");
        let mut legend = shortcuts(
            theme,
            &[
                ("yellow", "[↑/↓ j/k]", nav),
                ("yellow", enter, open),
                ("yellow", "[/]", search),
                ("yellow", "[1-7]", app.tr("Shortcut", "Raccourci", "Atalho")),
                ("red", app.tr("[q/Esc]", "[q/Échap]", "[q/Esc]"), quit),
            ],
            "   ",
        );
        if visible_len(&legend) > cols.saturating_sub(2) {
            let yel = theme.bold_fg("yellow");
            let red = theme.bold_fg("red");
            legend = format!("{yel}[↑/↓]{RESET} {nav}  {yel}{enter}{RESET} {open}  {yel}[/]{RESET} {search}  {red}[q]{RESET} {quit}");
        }
        if visible_len(&legend) > cols.saturating_sub(2) {
            let yel = theme.bold_fg("yellow");
            let red = theme.bold_fg("red");
            legend = format!("{yel}[↑/↓] {enter} [/]{RESET} {red}[q]{RESET}");
            if visible_len(&legend) > cols.saturating_sub(2) {
                legend = format!("{yel}{enter}{RESET} {red}[q]{RESET}");
            }
        }
        if rows >= 16 {
            lines.push(String::new());
        }
        lines.push(centered(&legend, cols));
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{card::frame, intro::Intro};

    fn app() -> App {
        let mut app = App::new();
        app.lang = "pt";
        app.theme.icons = &crate::terminal::icons::NERD;
        app.config = "/dev/null".into();
        app.cache = app.config.clone();
        app.downloads = app.config.clone();
        app
    }

    #[test]
    fn selected_row_has_continuous_background_and_a_contextual_footer() {
        let app = app();
        let home = Home::load(&app);
        let bg = app.theme.blend_bg("lighter_background", "accent", 0.16);
        for selected in 0..home.len() {
            let lines = home.render(&app, (100, 32), selected);
            let highlighted = lines.iter().find(|line| line.contains("┃ ❯")).unwrap();
            assert!(clean(highlighted).contains(home.items[selected].label));
            let (_, styled) = highlighted.split_once(&bg).unwrap();
            assert!(styled
                .split_once(RESET)
                .unwrap()
                .0
                .contains(&home.items[selected].badge));
            assert_eq!(lines.iter().filter(|l| l.contains("┃ ❯")).count(), 1);
            let footer = lines.iter().find(|s| s.contains('󰋼')).unwrap();
            assert!(clean(footer).contains(&clip(home.items[selected].description, 67)));
        }
    }

    #[test]
    fn both_icon_styles_keep_the_labels_and_borders_aligned() {
        use crate::terminal::icons::{EMOJI, NERD};
        let mut app = app();
        for lang in ["pt", "fr", "en"] {
            app.lang = lang;
            for cols in [28, 32, 48, 60, 80, 160] {
                let mut reference = None;
                for style in [&NERD, &EMOJI] {
                    app.theme.icons = style;
                    let home = Home::load(&app);
                    let lines = home.render(&app, (cols, 32), 0);
                    let row = clean(lines.iter().find(|l| l.contains("┃ ❯")).unwrap());
                    let (_, label) = row.split_once(style.search).unwrap();
                    let start = visible_len(&row) - visible_len(label.trim_start());
                    assert_eq!(*reference.get_or_insert(start), start);
                    let end = visible_len(&lines[1]);
                    for line in &lines {
                        if line.contains(['╭', '│', '╰']) {
                            assert_eq!(visible_len(line), end);
                            assert!(end < cols);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn menu_omits_technical_status_at_every_size() {
        let app = app();
        let home = Home::load(&app);
        for cols in [32, 48, 64, 80, 120] {
            let menu = clean(&home.render(&app, (cols, 32), 0).join("\n"));
            for text in ["Rust v", "VA-API", "Anti-403", "no histórico"] {
                assert!(!menu.contains(text));
            }
        }
    }

    #[test]
    fn small_windows_keep_all_short_labels_and_the_selected_key() {
        let mut app = app();
        for lang in ["pt", "fr", "en"] {
            app.lang = lang;
            let home = Home::load(&app);
            for cols in [18, 24, 32, 40] {
                let lines = home.render(&app, (cols, 12), 7);
                let screen = clean(&frame(&lines, (cols, 12)));
                assert!(screen.contains("┃ ❯"));
                for item in &home.items {
                    assert!(screen.contains(item.short), "{cols}: {screen}");
                }
            }
        }
    }

    #[test]
    fn short_panes_keep_focus_and_do_not_scroll() {
        let app = app();
        let home = Home::load(&app);
        let intro = Intro::new(&app.theme);
        for rows in [4, 10, 16, 24, 27, 32] {
            for selected in [0, 3, 7] {
                let mut lines = intro.render(0.0, 64, rows);
                lines.extend(home.render(&app, (64, rows), selected));
                let output = frame(&lines, (64, rows));
                assert!(output.contains("┃ ❯"));
                assert!(output.lines().count() <= rows);
                assert!(output.lines().all(|line| visible_len(line) <= 64));
                assert!(output.starts_with("\x1b[?2026h\x1b[H"));
                assert!(!output.starts_with("\x1b[?2026h\x1b[H\r\n"));
                assert!(output.ends_with("\x1b[J\x1b[?2026l"));
            }
        }
    }
}
