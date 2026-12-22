use crate::config::{load, save, App};
use crate::json::Value;
use crate::preview::Pane;
use crate::terminal::{check, clean, clip, copy, input, pause, visible_len, Picker, RESET};
use crate::{explorer, media, player, preview, youtube};
use std::cmp::Reverse;
use std::fs;
use std::io::{self, IsTerminal};
use std::path::Path;
use std::process::Command;

pub fn bytes(n: u64) -> String {
    if n < 1024 {
        return format!("{n} B");
    }
    let mut value = n as f64 / 1024.0;
    for unit in ["KB", "MB", "GB"] {
        if value < 1024.0 || unit == "GB" {
            return format!("{value:.1} {unit}");
        }
        value /= 1024.0;
    }
    unreachable!()
}

pub fn duration(item: &Value) -> String {
    match item["duration"].num() {
        0 => "--:--".into(),
        sec => youtube::duration(sec),
    }
}

pub fn artist(item: &Value) -> String {
    let artist = clean(&item["artist"].text().replace(['\t', '\n'], " "));
    if artist.is_empty() {
        "—".into()
    } else {
        artist
    }
}

pub fn date(app: &App, item: &Value) -> String {
    let digits: String = item
        .first(&["raw_date", "date"])
        .chars()
        .filter(char::is_ascii_digit)
        .take(8)
        .collect();
    match digits.len() {
        8 if app.lang == "en" => format!("{}-{}-{}", &digits[..4], &digits[4..6], &digits[6..]),
        8 => format!("{}/{}/{}", &digits[6..], &digits[4..6], &digits[..4]),
        6 if app.lang == "en" => format!("{}-{}", &digits[..4], &digits[4..]),
        6 => format!("{}/{}", &digits[4..], &digits[..4]),
        4 => digits,
        _ => preview::local_date(app, item["mtime"].num()).unwrap_or_else(|| "—".into()),
    }
}

pub fn library_title(app: &App) -> &'static str {
    app.tr(
        "Downloads Library",
        "Bibliothèque de téléchargements",
        "Biblioteca de downloads",
    )
}

pub fn show(app: &App, key: &str) {
    let pane = Pane::new(app);
    let Pane {
        accent,
        text,
        yellow,
        green,
        magenta,
        cyan,
        muted,
        sep,
        ..
    } = &pane;
    if matches!(key, "" | "__EMPTY__") {
        println!(
            "\n {accent}{downloads_icon} {}{RESET}\n {sep}\n\n {muted}{}{RESET}",
            library_title(app),
            app.tr(
                "Use Alt+T to switch between All / Videos / Music.",
                "Utilisez Alt+T pour basculer entre Tout / Vidéos / Musique.",
                "Use Alt+T para alternar entre Todos / Vídeos / Músicas."
            ),
            downloads_icon = app.theme.icons.downloads
        );
        return;
    }
    let index = load(&app.cache.join("library_index.json"));
    let item = &index[key];
    if item["path"].text().is_empty() {
        println!(
            "\n {muted}{}{RESET}",
            app.tr(
                "Preview unavailable.",
                "Aperçu indisponible.",
                "Preview indisponível."
            )
        );
        return;
    }
    let path = Path::new(item["path"].text());
    if let Some(cover) = media::cover(app, item) {
        preview::image(&cover, true);
    } else {
        println!(
            "\n {muted}[{}]{RESET}\n",
            app.tr(
                "No cover image embedded — press Alt+R to fetch cover & tags",
                "Aucune jaquette intégrée — Alt+R pour récupérer la jaquette",
                "Sem capa embutida — pressione Alt+R para buscar capa e tags"
            )
        );
    }
    let title = if item["title"].text().is_empty() {
        path.file_stem().and_then(|s| s.to_str()).unwrap_or("")
    } else {
        item["title"].text()
    };
    pane.title(title);
    let audio = item["media_type"].text() == "audio";
    let (color, icon, kind) = if audio {
        (
            magenta,
            app.theme.icons.music,
            app.tr("Music", "Musique", "Música"),
        )
    } else {
        (
            cyan,
            app.theme.icons.video,
            app.tr("Video", "Vidéo", "Vídeo"),
        )
    };
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("MEDIA");
    let mut tech = vec![clean(ext).to_ascii_uppercase()];
    if !audio && !item["resolution"].text().is_empty() {
        tech.push(clean(item["resolution"].text()));
    }
    let codecs = [item["video_codec"].text(), item["audio_codec"].text()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .map(clean)
        .collect::<Vec<_>>()
        .join("/");
    if !codecs.is_empty() {
        tech.push(codecs);
    }
    if item["bit_rate"].num() > 0 {
        tech.push(format!("{} kbps", item["bit_rate"].num() / 1000));
    }
    println!(
        " {color}{icon} {kind}{RESET} {muted}• {}{RESET}",
        tech.join(" • ")
    );
    let width = pane.cols.saturating_sub(20).max(16);
    println!(
        " {accent}{channel_icon} {}{RESET} {green}{}{RESET}",
        app.tr("Artist/Channel:", "Artiste/Chaîne :", "Artista/Canal:"),
        clip(&artist(item), width),
        channel_icon = app.theme.icons.channel
    );
    if !item["album"].text().is_empty() {
        println!(
            " {accent}{album_icon} {}{RESET} {text}{}{RESET}",
            app.tr("Album         :", "Album          :", "Álbum         :"),
            clip(item["album"].text(), width),
            album_icon = app.theme.icons.album
        );
    }
    println!(
        " {accent}{time_icon} {}{RESET} {yellow}{}{RESET}   {accent}{size_icon} {}{RESET} {text}{}{RESET}",
        app.tr("Runtime:", "Durée :", "Duração:"),
        duration(item),
        app.tr("Size:", "Taille :", "Tamanho:"),
        bytes(item["size"].num()),
        time_icon = app.theme.icons.time,
        size_icon = app.theme.icons.size,
    );
    let chapters = item["chapters_count"].num();
    let suffix = if chapters > 0 {
        format!(
            "   {accent}{chapters_icon} {}{RESET} {text}{chapters}{RESET}",
            app.tr("Chapters:", "Chapitres :", "Capítulos:"),
            chapters_icon = app.theme.icons.chapters
        )
    } else {
        String::new()
    };
    println!(
        " {accent}{date_icon} {}{RESET} {text}{}{RESET}{suffix}",
        app.tr("Date   :", "Date  :", "Data   :"),
        date(app, item),
        date_icon = app.theme.icons.date
    );
    let cover = if item["has_cover"].yes() {
        let (w, h) = (item["cover_w"].num(), item["cover_h"].num());
        let dims = if w > 0 && h > 0 {
            format!(" ({w}×{h})")
        } else {
            String::new()
        };
        format!(
            "{green}{cover_icon} {} ✓{dims}",
            app.tr("Cover", "Jaquette", "Capa"),
            cover_icon = app.theme.icons.cover
        )
    } else {
        format!(
            "{muted}{cover_icon} {}",
            app.tr(
                "No cover (Alt+R)",
                "Sans jaquette (Alt+R)",
                "Sem capa (Alt+R)"
            ),
            cover_icon = app.theme.icons.cover
        )
    };
    let tags = if item["has_tags"].yes() {
        format!(
            "{green}{tags_icon} Tags ✓",
            tags_icon = app.theme.icons.tags
        )
    } else {
        format!(
            "{muted}{tags_icon} {}",
            app.tr("No tags (Alt+R)", "Sans tags (Alt+R)", "Sem tags (Alt+R)"),
            tags_icon = app.theme.icons.tags
        )
    };
    println!(" {cover}{RESET}   {tags}{RESET}");
    pane.wrapped(item["description"].text(), muted);
    let width = pane.cols.saturating_sub(14).max(16);
    if !item["url"].text().is_empty() {
        println!(
            " {accent}{link_icon} {}{RESET} {muted}{}{RESET}",
            app.tr("Source :", "Source :", "Fonte  :"),
            clip(item["url"].text(), width),
            link_icon = app.theme.icons.link
        );
    }
    let file = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
    println!(
        " {accent}{file_icon} {}{RESET} {muted}{}{RESET}\n {sep}",
        app.tr("File   :", "Fichier:", "Arquivo:"),
        clip(file, width),
        file_icon = app.theme.icons.file
    );
    println!(" {yellow}[Enter]{RESET} {}  {magenta}[Alt+A]{RESET} Cava  {cyan}[Alt+W]{RESET} MPV  {green}[Alt+R]{RESET} {}  {yellow}[Alt+E]{RESET} {}",
        app.tr("Play", "Lire", "Tocar"), app.tr("Metadata", "Métadonnées", "Metadados"), app.tr("Edit", "Éditer", "Editar"));
}

pub fn sort(items: &mut [Value], mode: usize) {
    match mode {
        1 => items.sort_by_cached_key(|v| v["title"].text().to_lowercase()),
        2 => items.sort_by_cached_key(|v| {
            (
                v["artist"].text().is_empty(),
                v["artist"].text().to_lowercase(),
                v["title"].text().to_lowercase(),
            )
        }),
        3 => items.sort_by_key(|v| Reverse(v["duration"].num())),
        4 => items.sort_by_key(|v| Reverse(v["size"].num())),
        _ => items.sort_by_key(|v| Reverse(v["mtime"].num())),
    }
}

fn rows(app: &App, items: &[Value]) -> io::Result<String> {
    let mut index = Value::object();
    let mut rows = String::new();
    let muted = app.theme.fg("muted");
    let fg = app.theme.fg("foreground");
    let yellow = app.theme.bold_fg("yellow");
    let green = app.theme.bold_fg("green");
    let text = app.theme.fg("light_foreground");
    let channel_icon = app.theme.icons.channel;
    let with_cover = format!("{green}{}", app.theme.icons.cover);
    let pad = " ".repeat(visible_len(app.theme.icons.cover).saturating_sub(1));
    let without_cover = format!("{muted}·{pad}");
    for (i, item) in items.iter().enumerate() {
        let n = i + 1;
        let key = format!("L{n:04}");
        let audio = item["media_type"].text() == "audio";
        let symbol = if audio {
            app.theme.icons.music
        } else {
            app.theme.icons.video
        };
        let color = app.theme.bold_fg(if audio { "magenta" } else { "cyan" });
        let cover = if item["has_cover"].yes() {
            &with_cover
        } else {
            &without_cover
        };
        let dur = duration(item);
        let title = clean(&item["title"].text().replace(['\t', '\n'], " "));
        let artist = artist(item);
        let size = bytes(item["size"].num());
        rows.push_str(&format!(
            "{key}\t{muted}{n:02}.{RESET} {color}{symbol}{RESET} {cover}{RESET} {yellow}[{dur:>5}]{RESET} {fg}{title}{RESET}  {text}{channel_icon} {artist}{RESET} {muted}{size:>8}{RESET}\n"
        ));
        index.set(&key, item.clone());
    }
    if rows.is_empty() {
        rows = format!(
            "__EMPTY__\t{muted}[{}]{RESET}\n",
            app.tr(
                "No items in this category — press Alt+T to switch tab or Esc to return",
                "Aucun élément dans cette catégorie — Alt+T pour changer d’onglet ou Échap",
                "Nenhum item nesta categoria — pressione Alt+T para trocar de aba ou Esc"
            )
        );
    }
    save(&app.cache.join("library_index.json"), &index)?;
    Ok(rows)
}

fn action(app: &App, key: &str, items: &[Value], idx: usize, all: &[Value]) -> io::Result<()> {
    let Some(item) = items.get(idx) else {
        return Ok(());
    };
    match key {
        "alt-l" => {
            if item["url"].text().is_empty() {
                copy(app, item["path"].text())
            } else {
                copy(app, item["url"].text())
            }
        }
        "alt-d" | "del" => {
            println!("{}", clean(item["path"].text()));
            let prompt = app.tr(
                "Delete permanently? [y/N]",
                "Supprimer définitivement ? [o/N]",
                "Excluir definitivamente? [s/N]",
            );
            if matches!(
                input(prompt)?.to_lowercase().as_str(),
                "s" | "sim" | "y" | "yes" | "o" | "oui"
            ) {
                fs::remove_file(item["path"].text())?;
            }
            Ok(())
        }
        "alt-e" => media::edit(app, item),
        "alt-r" => {
            println!("[1] {}", clean(item["title"].text()));
            println!(
                "[2] {}   [q] ↩",
                app.tr(
                    "All missing tags or covers",
                    "Tous sans tags ou jaquette",
                    "Todos sem tags ou capa"
                )
            );
            match input("")?.as_str() {
                "1" => media::repair(app, item)?,
                "2" => {
                    for v in all
                        .iter()
                        .filter(|v| !v["has_tags"].yes() || !v["has_cover"].yes())
                    {
                        app.message(v["title"].text());
                        if let Err(e) = media::repair(app, v) {
                            app.message(&e.to_string());
                        }
                    }
                    pause();
                }
                _ => {}
            }
            Ok(())
        }
        _ => player::local(app, items, idx, key),
    }
}

fn empty(app: &App) -> io::Result<bool> {
    let blue = app.theme.bold_fg("blue");
    let accent = app.theme.bold_fg("accent");
    let yellow = app.theme.bold_fg("yellow");
    let muted = app.theme.fg("muted");
    println!(
        "\n  {blue}{downloads_icon} {} • omayt{RESET}\n  {muted}{}{RESET}\n",
        library_title(app),
        clean(&app.downloads.to_string_lossy()),
        downloads_icon = app.theme.icons.downloads
    );
    println!("  {yellow}{}{RESET}\n  {muted}{}{RESET}\n",
        app.tr("Your library is empty.", "Votre bibliothèque est vide.", "Sua biblioteca está vazia."),
        app.tr(
            "Use Alt+D on any video/song in YouTube Search to download MP4, MP3 or M4A with cover art and metadata.",
            "Utilisez Alt+D dans la recherche YouTube pour télécharger en MP4, MP3 ou M4A avec jaquette et tags.",
            "Use Alt+D em qualquer vídeo ou música na busca do YouTube para baixar em MP4, MP3 ou M4A com capa e metadados."
        ));
    let prompt = format!(
        "  {accent}[s]{RESET} {}  •  {yellow}{}{RESET} {}",
        app.tr(
            "Search YouTube",
            "Rechercher sur YouTube",
            "Buscar no YouTube"
        ),
        app.tr("[Enter/q]", "[Entrée/q]", "[Enter/q]"),
        app.tr("Back", "Retour", "Voltar")
    );
    if !io::stdin().is_terminal() {
        return Ok(false);
    }
    match input(&prompt) {
        Ok(answer) => Ok(answer.eq_ignore_ascii_case("s")),
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
        Err(e) => Err(e),
    }
}

pub fn run(app: &App) -> io::Result<()> {
    browse(app, false)
}

pub fn from_menu(app: &App) -> io::Result<()> {
    browse(app, true)
}

fn browse(app: &App, from_menu: bool) -> io::Result<()> {
    let tabs = [
        app.tr("All", "Tous", "Todos"),
        app.tr("Videos", "Vidéos", "Vídeos"),
        app.tr("Music", "Musique", "Músicas"),
    ];
    let sorts = [
        app.tr("Recent", "Récents", "Recentes"),
        app.tr("Title", "Titre", "Título"),
        app.tr("Artist", "Artiste", "Artista"),
        app.tr("Duration", "Durée", "Duração"),
        app.tr("Size", "Taille", "Tamanho"),
    ];
    let (mut tab, mut order) = (0, 0);
    let mut selected = String::new();
    loop {
        let mut all = media::entries(app)?;
        if all.is_empty() {
            if empty(app)? {
                explorer::from_menu(app, "", 0, false, false)?;
                continue;
            }
            return Ok(());
        }
        sort(&mut all, order);
        let items: Vec<_> = all
            .iter()
            .filter(|v| tab == 0 || v["media_type"].text() == ["", "video", "audio"][tab])
            .cloned()
            .collect();
        let total = items.iter().map(|v| v["size"].num()).sum();
        let position = items
            .iter()
            .position(|v| v["path"].text() == selected)
            .unwrap_or(0)
            + 1;
        let videos = all
            .iter()
            .filter(|v| v["media_type"].text() == "video")
            .count();
        let counts = [all.len(), videos, all.len() - videos];
        let tab_labels = tabs
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let mark = if tab == i { "▸" } else { "" };
                format!("{mark}{name}({})", counts[i])
            })
            .collect::<Vec<_>>()
            .join(" · ");
        let label = format!(
            "{downloads_icon} {} [{tab_labels} • {} • {}]",
            app.tr("Downloads Library", "Bibliothèque", "Biblioteca"),
            sorts[order],
            bytes(total),
            downloads_icon = app.theme.icons.downloads
        );
        let esc = if from_menu {
            "Menu"
        } else {
            app.tr("Quit", "Quitter", "Sair")
        };
        let header = format!(
            "Enter:{} │ Alt-A:{music_icon} Cava │ Alt-W:MPV │ Alt-P:{} │ Alt-T:{} │ Alt-S:{} │ Alt-R:{} │ Alt-E:{} │ Alt-D:{} │ Esc:{esc}",
            app.tr("Play", "Lire", "Tocar"), app.tr("Play All", "Tout lire", "Tocar tudo"),
            app.tr("Tab", "Onglet", "Aba"), sorts[order], app.tr("Fix Meta", "Métas", "Metadados"),
            app.tr("Edit", "Éditer", "Editar"), app.tr("Del", "Sup.", "Exc."),
            music_icon = app.theme.icons.music,
        );
        let picker = Picker {
            label: &label,
            header: &header,
            position,
            prompt: app.tr(
                "Filter library",
                "Filtrer la bibliothèque",
                "Filtrar biblioteca",
            ),
            preview: "--internal-library-preview {1}",
            keys: "enter,alt-a,alt-w,alt-p,alt-t,alt-s,alt-r,alt-e,alt-l,alt-o,alt-d,del",
            search: false,
        };
        let Some(choice) = picker.run(app, &rows(app, &items)?)? else {
            return Ok(());
        };
        let idx = choice
            .id
            .strip_prefix('L')
            .and_then(|s| s.parse::<usize>().ok())
            .and_then(|n| n.checked_sub(1));
        if let Some(item) = idx.and_then(|i| items.get(i)) {
            selected = item["path"].text().to_string();
        }
        let result = match choice.key.as_str() {
            "alt-t" => {
                tab = (tab + 1) % tabs.len();
                continue;
            }
            "alt-s" => {
                order = (order + 1) % sorts.len();
                continue;
            }
            "alt-o" => check(Command::new("xdg-open").arg(&app.downloads)),
            key => {
                if let Some(i) = idx {
                    action(app, key, &items, i, &all)
                } else {
                    continue;
                }
            }
        };
        if let Err(e) = result {
            app.message(&e.to_string());
            pause();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_format_and_artist_order_match_python() {
        let mut app = App::new();
        app.lang = "pt";
        assert_eq!(bytes(254), "254 B");
        assert_eq!(bytes(1536), "1.5 KB");
        assert_eq!(bytes(1 << 20), "1.0 MB");
        assert_eq!(date(&app, &obj!("date" => "2024-09-10")), "10/09/2024");
        assert_eq!(date(&app, &obj!("date" => "199409")), "09/1994");
        let mut list = [
            obj!("title" => "No artist"),
            obj!("artist" => "Tom"),
            obj!("artist" => "Ada"),
        ];
        sort(&mut list, 2);
        assert_eq!(list.map(|item| artist(&item)), ["Ada", "Tom", "—"]);
    }
}
