use super::card::{centered, shortcuts, Badge, Card};
use crate::config::{load, App};
use crate::media;
use crate::terminal::{clean, clip, visible_len, RESET};

struct Item {
    icon: &'static str,
    color: &'static str,
    label: &'static str,
    badge: String,
    description: &'static str,
}

// The logo is animated. Keep file system reads and layout of the static rows
// out of the frame loop.
pub(super) struct Home {
    items: Vec<Item>,
    watched: usize,
    recent: Vec<String>,
}

pub(super) fn count(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

impl Home {
    pub fn load(app: &App) -> Self {
        let resume = load(&app.cache.join("last_list.json")).list().len();
        let state = load(&app.cache.join("state.json"));
        let query = clean(state["query"].text().trim());
        let watched = load(&app.config.join("watch_history.json")).list().len();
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
        let video = app.tr("video", "vidéo", "vídeo");
        let items = vec![
            Item {
                icon: "", color: "cyan",
                label: app.tr("Search YouTube", "Rechercher sur YouTube", "Buscar no YouTube"),
                badge: app.tr("HD Search","Recherche HD","Busca HD").into(),
                description: app.tr("Search YouTube videos with HD Sixel/Kitty thumbnails",
                    "Chercher des vidéos YouTube avec vignettes HD Sixel/Kitty",
                    "Buscar vídeos do YouTube com miniaturas HD Sixel/Kitty"),
            },
            if resume > 0 {
                Item {
                    icon: "󰑈", color: "accent",
                    label: app.tr("Resume Last Session", "Reprendre la dernière session", "Retomar a última sessão"),
                    badge: if query.is_empty() { count(resume,video) } else {format!("“{}” • {resume}", clip(&query,14))},
                    description: app.tr("Instantly resumes your last loaded list in the TUI explorer (fzf)",
                        "Reprend immédiatement votre dernière liste dans l’explorateur TUI (fzf)",
                        "Retoma na hora sua última lista carregada no explorador TUI (fzf)"),
                }
            } else {
                Item {
                    icon: "󰕧", color: "accent",
                    label: app.tr("Open TUI Explorer", "Ouvrir l’explorateur TUI", "Abrir o explorador TUI"),
                    badge: app.tr("Explorer","Explorer","Explorar").into(),
                    description: app.tr("Opens the main fzf interface directly with Sixel/Kitty thumbnail preview",
                        "Ouvre directement l’interface fzf avec l’aperçu des vignettes Sixel/Kitty",
                        "Abre direto a interface fzf com preview de miniaturas Sixel/Kitty"),
                }
            },
            Item {
                icon: "󰋚", color: "yellow",
                label: app.tr("Video History","Historique des vidéos","Histórico de vídeos"),
                badge: count(watched, video),
                description: app.tr("Review and rewatch the latest videos opened in omayt",
                    "Revoir et relancer les dernières vidéos ouvertes dans omayt",
                    "Rever e reassistir aos últimos vídeos abertos no omayt"),
            },
            Item {
                icon: "󰎆", color: "magenta",
                label: app.tr("Music Mode (Cava Visualizer)", "Mode musique (visualiseur Cava)", "Modo música (visualizador Cava)"),
                badge: "FFT 60 FPS".into(),
                description: app.tr("Listen to songs in audio mode with a 60 FPS Cava spectrum",
                    "Écouter des morceaux en mode audio avec un spectre Cava à 60 FPS",
                    "Ouvir músicas no modo áudio com espectro Cava a 60 FPS"),
            },
            Item {
                icon: "󰌷", color: "green",
                label: app.tr("Play Link / Direct URL", "Lire un lien / une URL directe", "Reproduzir link / URL direta"),
                badge: "MPV / Cava".into(),
                description: app.tr("Paste a YouTube link (auto-detects clipboard) and choose the player",
                    "Coller un lien YouTube (détection automatique du presse-papiers) et choisir le lecteur",
                    "Colar um link do YouTube (detecta a área de transferência) e escolher o player"),
            },
            Item {
                icon: "󰇚", color: "blue",
                label: app.tr("Downloads Library", "Bibliothèque de téléchargements", "Biblioteca de downloads"),
                badge: downloads,
                description: app.tr("Browse & play local videos/music in ~/Videos/omayt with cover art and metadata",
                    "Parcourir et lire vidéos/musiques dans ~/Videos/omayt avec jaquette et tags",
                    "Explorar e reproduzir vídeos/músicas em ~/Videos/omayt com capa e metadados"),
            },
            Item {
                icon: "󰒓", color: "orange",
                label: app.tr("Settings & Diagnostics", "Paramètres & diagnostics", "Ajustes & diagnóstico"),
                badge: app.theme.name.clone(),
                description: app.tr("Language (EN/FR/PT), dependencies, active Omarchy palette, cache and VA-API",
                    "Langue (EN/FR/PT), dépendances, palette Omarchy active, cache et VA-API",
                    "Idioma (EN/FR/PT), dependências, paleta Omarchy ativa, cache e VA-API"),
            },
            Item {
                icon: "󰗼", color: "red",
                label: app.tr("Quit omayt","Quitter omayt","Sair do omayt"),
                badge: "q / Esc".into(),
                description: app.tr("Closes omayt and returns to your terminal",
                    "Ferme omayt et revient à votre terminal", "Fecha o omayt e volta ao seu terminal"),
            },
        ];
        Self {
            items,
            watched,
            recent,
        }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn render(&self, app: &App, (cols, rows): (usize, usize), selected: usize) -> Vec<String> {
        let theme = &app.theme;
        let muted = theme.fg("muted");
        let txt = theme.fg("light_foreground");
        let mut lines = Vec::new();
        if rows >= 23 {
            let history = app.tr("in history", "dans l’historique", "no histórico");
            let parts = [
                format!("{}󰏘 {}{RESET}", theme.bold_fg("magenta"), theme.name),
                format!(
                    "{} Rust v{}{RESET}",
                    theme.bold_fg("orange"),
                    env!("CARGO_PKG_VERSION")
                ),
                format!("{}󰍛 VA-API{RESET}", theme.bold_fg("green")),
                format!("{}󰒃 Anti-403{RESET}", theme.bold_fg("cyan")),
                format!(
                    "{}󰋚 {} {history}{RESET}",
                    theme.bold_fg("yellow"),
                    self.watched
                ),
            ];
            let mut status = parts.join(&format!("  {muted}│{RESET}  "));
            if visible_len(&status) > cols {
                let separator = format!(" {muted}│{RESET} ");
                status = parts.join(&separator);
                if visible_len(&status) > cols {
                    status = parts[1..4].join(&separator);
                }
                if visible_len(&status) > cols {
                    status = parts[1..3].join(&separator);
                }
            }
            lines.push(centered(&status, cols));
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
        card.title(&format!("󰕧 {title}"), subtitle);
        for (i, item) in self.items.iter().enumerate() {
            if i == 6 {
                card.divider();
            }
            card.choice(
                (i + 1) % self.items.len(),
                item.icon,
                item.color,
                item.label,
                Badge::Text(&item.badge),
                i == selected,
            );
        }
        card.divider();
        let description = clip(
            self.items[selected].description,
            card.inner.saturating_sub(5),
        );
        card.line(&format!(
            " {}󰋼{RESET}  {txt}{description}{RESET}",
            theme.bold_fg("cyan")
        ));
        let width = card.inner + 4;
        lines.extend(card.finish());
        if rows >= 25 && !self.recent.is_empty() {
            let mut used = 14;
            let mut chunks = Vec::new();
            for q in &self.recent {
                used += visible_len(q) + 4;
                if used > width {
                    break;
                }
                chunks.push(format!("{txt}{q}{RESET}"));
            }
            if !chunks.is_empty() {
                let label = app.tr("Recent:", "Récents :", "Recentes:");
                let recent = chunks.join(&format!("  {muted}•{RESET}  "));
                lines.push(centered(
                    &format!("{muted}󰋚 {label}{RESET}  {recent}"),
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
    fn rust_version_stays_next_to_va_api_on_narrow_terminals() {
        let app = app();
        let home = Home::load(&app);
        for cols in [32, 48, 64, 80, 120] {
            let lines = home.render(&app, (cols, 24), 0);
            let status = clean(&lines[0]);
            assert!(visible_len(&status) <= cols);
            let version = concat!("Rust v", env!("CARGO_PKG_VERSION"));
            let (_, rest) = status.split_once(version).unwrap();
            assert!(rest.trim_start().starts_with('│') && rest.contains("VA-API"));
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
