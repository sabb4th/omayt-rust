//! Fallback for an empty downloads folder or systems without fzf.
use super::card::{shortcuts, Card};
use super::{modal, Action};
use crate::config::App;
use crate::json::Value;
use crate::terminal::{clip, visible_len, Screen, RESET};
use crate::{library, media};
use std::{fs, io, path::Path};

#[derive(Default)]
struct Downloads {
    entries: Vec<Value>,
    order: usize,
    selected: usize,
    confirm: bool,
    feedback: &'static str,
}

impl Downloads {
    fn render(&self, app: &App, (cols, rows): (usize, usize)) -> Vec<String> {
        let theme = &app.theme;
        let muted = theme.fg("muted");
        let txt = theme.fg("light_foreground");
        let green = theme.bold_fg("green");
        let red = theme.bold_fg("red");
        let yellow = theme.bold_fg("yellow");
        let fg = theme.bold_fg("bright_foreground");
        let mut card = Card::new(theme, cols, 54, 84, "blue");
        let w = card.inner;
        let n = self.entries.len();
        let total = library::bytes(self.entries.iter().map(|v| v["size"].num()).sum());
        let subtitle = clip(&format!("~/Videos/omayt ({n} • {total})"), (w / 2).max(12));
        card.title(
            &format!(
                "{downloads_icon} {}",
                library::library_title(app),
                downloads_icon = app.theme.icons.downloads
            ),
            &subtitle,
        );
        let mut hint;
        if let Some(current) = self.entries.get(self.selected) {
            let max_visible = n.min(rows.saturating_sub(14)).max(4);
            let first = self
                .selected
                .saturating_sub(max_visible / 2)
                .min(n.saturating_sub(max_visible));
            for (i, item) in self
                .entries
                .iter()
                .enumerate()
                .skip(first)
                .take(max_visible)
            {
                let (icon, color) = if item["media_type"].text() == "audio" {
                    (app.theme.icons.music, "magenta")
                } else {
                    (app.theme.icons.video, "cyan")
                };
                let cover = if item["has_cover"].yes() {
                    app.theme.icons.cover
                } else if visible_len(theme.icons.cover) == 2 {
                    "  "
                } else {
                    " "
                };
                let meta = format!(
                    "{}  {}",
                    library::duration(item),
                    library::bytes(item["size"].num())
                );
                let title = clip(
                    item["title"].text(),
                    w.saturating_sub(meta.len() + 12).max(12),
                );
                let (left, right) = if i == self.selected {
                    let bg = &card.selection;
                    (
                        format!(
                            "{}┃ ❯{bg} {}{icon} {green}{cover}{bg} {fg}{title}",
                            theme.bold_fg("blue"),
                            theme.bold_fg(color)
                        ),
                        format!("\x1b[22m{yellow}{meta} "),
                    )
                } else {
                    (
                        format!(
                            "    {}{icon}{RESET} {green}{cover}{RESET} {txt}{title}{RESET}",
                            theme.fg(color)
                        ),
                        format!("{muted}{meta}{RESET} "),
                    )
                };
                let gap = " ".repeat(
                    w.saturating_sub(visible_len(&left) + visible_len(&right))
                        .max(1),
                );
                let line = format!("{left}{gap}{right}");
                if i == self.selected {
                    card.selected(&line);
                } else {
                    card.line(&line);
                }
            }
            card.divider();
            let channel = app.tr("Channel:", "Chaîne :", "Canal:");
            let date = app.tr("Date:", "Date :", "Data:");
            let details = clip(
                &format!(
                    "{channel} {}   {date} {}",
                    library::artist(current),
                    library::date(app, current)
                ),
                w.saturating_sub(3),
            );
            card.line(&format!(
                " {}{channel_icon}{RESET} {txt}{details}{RESET}",
                theme.bold_fg("accent"),
                channel_icon = app.theme.icons.channel
            ));
            let cover = if current["has_cover"].yes() {
                format!(
                    "{green}{cover_icon} {} ✓{RESET}",
                    app.tr("cover", "jaquette", "capa"),
                    cover_icon = app.theme.icons.cover
                )
            } else {
                format!(
                    "{muted}{cover_icon} {}{RESET}",
                    app.tr("no cover", "sans jaquette", "sem capa"),
                    cover_icon = app.theme.icons.cover
                )
            };
            let tags = if current["has_tags"].yes() {
                format!(
                    "{green}{tags_icon} tags ✓{RESET}",
                    tags_icon = app.theme.icons.tags
                )
            } else {
                format!(
                    "{muted}{tags_icon} {}{RESET}",
                    app.tr("no tags", "sans tags", "sem tags"),
                    tags_icon = app.theme.icons.tags
                )
            };
            let filename = Path::new(current["path"].text())
                .file_name()
                .unwrap_or_default()
                .to_string_lossy();
            card.line(&format!(
                " {cover}  {tags}  {muted}{}{RESET}",
                clip(&filename, w.saturating_sub(36).max(10))
            ));
            hint = if self.confirm {
                let title = clip(current["title"].text(), w.saturating_sub(40).max(10));
                let delete = app.tr("Delete", "Supprimer", "Excluir");
                let keys = shortcuts(
                    theme,
                    &[
                        ("yellow", "[y]", app.tr("yes", "oui", "sim")),
                        ("yellow", "[n]", app.tr("no", "non", "não")),
                    ],
                    "  ",
                );
                format!("{red}{delete} “{title}”?{RESET} {keys}")
            } else {
                let sort = [
                    app.tr("recent", "récents", "recentes"),
                    app.tr("name", "nom", "nome"),
                    app.tr("size", "taille", "tamanho"),
                ][self.order];
                let enter = app.tr("[Enter]", "[Entrée]", "[Enter]");
                let back = app.tr("Back", "Retour", "Voltar");
                let full = shortcuts(
                    theme,
                    &[
                        ("yellow", enter, app.tr("Play", "Lire", "Reproduzir")),
                        ("magenta", "[a]", "Cava"),
                        ("yellow", "[s]", sort),
                        ("red", "[d]", app.tr("Delete", "Suppr.", "Excluir")),
                        ("red", app.tr("[q/Esc]", "[q/Échap]", "[q/Esc]"), back),
                    ],
                    "  ",
                );
                if visible_len(&full) < w {
                    full
                } else {
                    shortcuts(
                        theme,
                        &[
                            ("yellow", enter, app.tr("Play", "Lire", "Tocar")),
                            ("yellow", "[s]", sort),
                            ("red", "[d]", app.tr("Del", "Sup.", "Exc.")),
                            ("red", "[q]", back),
                        ],
                        "  ",
                    )
                }
            };
        } else {
            card.line("");
            let empty = clip(
                app.tr(
                    "No video or song downloaded yet.",
                    "Aucune vidéo ou chanson téléchargée pour le moment.",
                    "Nenhum vídeo ou música baixado ainda.",
                ),
                w.saturating_sub(2),
            );
            let tip = clip(app.tr(
                "Use Alt+D in the TUI to download MP4 or MP3 files (with cover art and tags).",
                "Utilisez Alt+D dans la TUI pour télécharger des MP4 ou MP3 (jaquette et tags inclus).",
                "Use Alt+D na TUI para baixar MP4 ou MP3 (com capa e tags).",
            ),w.saturating_sub(2));
            card.line(&format!(" {muted}{empty}{RESET}"));
            card.line(&format!(" {txt}{tip}{RESET}"));
            card.line("");
            hint = shortcuts(
                theme,
                &[(
                    "red",
                    app.tr("[Enter/q/Esc]", "[Entrée/q/Échap]", "[Enter/q/Esc]"),
                    app.tr(
                        "Back to Main Menu",
                        "Retour au menu principal",
                        "Voltar ao menu principal",
                    ),
                )],
                "",
            );
        }
        card.divider();
        if !self.feedback.is_empty() && !self.confirm {
            hint = format!(
                "{green}✓{RESET} {fg}{}{RESET}",
                clip(self.feedback, w.saturating_sub(4))
            );
        }
        card.line(&format!(" {hint}"));
        card.finish()
    }
}

pub(super) fn browse(app: &App, screen: &mut Screen) -> io::Result<Option<Action>> {
    let mut view = Downloads {
        entries: media::entries(app)?,
        ..Downloads::default()
    };
    library::sort(&mut view.entries, 0);
    loop {
        let key = modal(screen, |dims| view.render(app, dims))?;
        view.feedback = "";
        let n = view.entries.len();
        if view.confirm {
            view.confirm = false;
            if matches!(key.as_str(), "y" | "Y") {
                let path = view.entries[view.selected]["path"].text();
                view.feedback = if fs::remove_file(path).is_ok() {
                    app.tr("File deleted.", "Fichier supprimé.", "Arquivo excluído.")
                } else {
                    app.tr(
                        "Could not delete the file.",
                        "Impossible de supprimer le fichier.",
                        "Não foi possível excluir o arquivo.",
                    )
                };
                view.entries = media::entries(app)?;
                library::sort(&mut view.entries, [0, 1, 4][view.order]);
                view.selected = view.selected.min(view.entries.len().saturating_sub(1));
            }
            continue;
        }
        match key.as_str() {
            "\x1b" | "\x03" | "q" | "Q" => return Ok(None),
            "\r" | "\n" if n == 0 => return Ok(None),
            _ if n == 0 => continue,
            "\x1b[B" | "j" | "J" => view.selected = (view.selected + 1) % n,
            "\x1b[A" | "k" | "K" => view.selected = (view.selected + n - 1) % n,
            "\r" | "\n" | "a" | "A" => {
                return Ok(Some(Action::Local(
                    view.entries.swap_remove(view.selected),
                    key.eq_ignore_ascii_case("a"),
                )))
            }
            "s" | "S" => {
                let keep = view.entries[view.selected]["path"].clone();
                view.order = (view.order + 1) % 3;
                library::sort(&mut view.entries, [0, 1, 4][view.order]);
                view.selected = view
                    .entries
                    .iter()
                    .position(|v| v["path"] == keep)
                    .unwrap_or_default();
            }
            "d" | "D" | "\x1b[3~" => view.confirm = true,
            _ => {}
        }
    }
}
