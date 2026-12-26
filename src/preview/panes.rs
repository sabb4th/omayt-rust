use super::{dimension, image, thumbnail_with_url};
use crate::config::{load, local_parts, now, utc_noon, App};
use crate::explorer;
use crate::json::Value;
use crate::terminal::{clean, visible_len, RESET};
use crate::youtube::{self, display_duration, filter_index, labels, valid_id, PAGE};

pub struct Pane {
    pub cols: usize,
    pub accent: String,
    pub fg: String,
    pub text: String,
    pub yellow: String,
    pub green: String,
    pub magenta: String,
    pub cyan: String,
    pub red: String,
    pub muted: String,
    pub sep: String,
}

impl Pane {
    pub fn new(app: &App) -> Self {
        let theme = &app.theme;
        let cols = dimension("FZF_PREVIEW_COLUMNS", 60);
        let muted = theme.fg("muted");
        let sep = format!("{muted}{}{RESET}", "─".repeat(cols - 2));
        Self {
            cols,
            accent: theme.bold_fg("accent"),
            fg: theme.bold_fg("foreground"),
            text: theme.fg("light_foreground"),
            yellow: theme.bold_fg("yellow"),
            green: theme.bold_fg("green"),
            magenta: theme.bold_fg("magenta"),
            cyan: theme.bold_fg("cyan"),
            red: theme.bold_fg("red"),
            muted,
            sep,
        }
    }

    pub fn wrapped(&self, raw: &str, color: &str) {
        for line in wrap(raw, self.cols - 2) {
            println!(" {color}{line}{RESET}");
        }
    }

    pub fn title(&self, title: &str) {
        println!(" {}", self.sep);
        self.wrapped(title, &self.fg);
        println!(" {}", self.sep);
    }
}

fn wrap(raw: &str, width: usize) -> Vec<String> {
    let text = clean(&raw.replace(['\n', '\t', '\r'], " "));
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut cells = 0;
    for word in text.split_whitespace() {
        let len = visible_len(word);
        if cells > 0 && cells + len + 1 > width && len <= width {
            lines.push(std::mem::take(&mut line));
            if lines.len() == 2 {
                return lines;
            }
            cells = 0;
        }
        if cells > 0 && cells < width {
            line.push(' ');
            cells += 1;
        }
        if len <= width {
            line.push_str(word);
            cells += len;
            continue;
        }
        for ch in word.chars() {
            let len = visible_len(ch.encode_utf8(&mut [0; 4]));
            if cells + len > width && !line.is_empty() {
                lines.push(line.trim_end().into());
                if lines.len() == 2 {
                    return lines;
                }
                line.clear();
                cells = 0;
            }
            line.push(ch);
            cells += len;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

pub fn local_date(app: &App, timestamp: u64) -> Option<String> {
    let (y, m, d, _, _, _) = local_parts(timestamp);
    Some(if app.lang == "en" {
        format!("{y:04}-{m:02}-{d:02}")
    } else {
        format!("{d:02}/{m:02}/{y:04}")
    })
}

fn age(app: &App, delta: u64, date_only: bool) -> String {
    let days = delta / 86400;
    let (n, unit) = match days {
        0 if date_only || delta < 3600 => return app.tr("today", "aujourd’hui", "hoje").into(),
        0 => (delta / 3600, app.tr("hour", "heure", "hora")),
        1 => return app.tr("yesterday", "hier", "ontem").into(),
        2..=6 => (days, app.tr("day", "jour", "dia")),
        7..=29 => (days / 7, app.tr("week", "semaine", "semana")),
        30..=364 => (days / 30, app.tr("month", "mois", "mês")),
        _ => (days / 365, app.tr("year", "an", "ano")),
    };
    let unit = match (unit, n) {
        (_, 1) | ("mois", _) => unit.to_string(),
        ("mês", _) => "meses".into(),
        _ => format!("{unit}s"),
    };
    match app.lang {
        "pt" => format!("há {n} {unit}"),
        "fr" => format!("il y a {n} {unit}"),
        _ => format!("{n} {unit} ago"),
    }
}

fn published(app: &App, video: &Value, now: u64) -> String {
    let release = video["release_ts"]
        .num()
        .max(video["release_timestamp"].num());
    if release > now.saturating_add(60) {
        if let Some(date) = local_date(app, release) {
            return format!("{} {date}", app.tr("Scheduled:", "Prévu :", "Agendado:"));
        }
    }
    let timestamp = video["upload_ts"].num();
    let date = if timestamp > 0 {
        local_date(app, timestamp).map(|display| (timestamp, display))
    } else {
        let digits: String = video["upload_date"]
            .text()
            .chars()
            .filter(char::is_ascii_digit)
            .take(8)
            .collect();
        if digits.len() == 8 {
            let y = digits[..4].parse::<i64>().ok();
            let m = digits[4..6].parse::<u64>().ok();
            let d = digits[6..].parse::<u64>().ok();
            match (y, m, d) {
                (Some(y), Some(m), Some(d)) => utc_noon(y, m, d)
                    .and_then(|ts| local_date(app, ts).map(|display| (ts, display))),
                _ => None,
            }
        } else {
            None
        }
    };
    if let Some((time, date)) = date {
        return format!(
            "{date} ({})",
            age(app, now.saturating_sub(time), timestamp == 0)
        );
    }
    let rel = clean(video["published_text"].text().trim());
    if !rel.is_empty() {
        return rel;
    }
    if video["live_status"].text() == "is_live"
        || (video["duration_raw"] == Value::Null
            && matches!(video["duration"].text(), "LIVE" | "DIRECT" | "AO VIVO"))
    {
        return app.tr("Live now", "En direct", "Ao vivo agora").into();
    }
    "—".into()
}

fn views(video: &Value) -> String {
    if matches!(video["views_raw"], Value::Number(_)) {
        return youtube::views(&video["views_raw"]);
    }
    let text = clean(video["views"].text().trim());
    let lower = text.to_lowercase();
    match lower.as_str() {
        "" => return "—".into(),
        "no views" | "aucune vue" | "sem visualizações" => return "0".into(),
        _ => {}
    }
    for suffix in [
        " visualizações",
        " visualização",
        " vues",
        " vue",
        " views",
        " view",
    ] {
        if lower.ends_with(suffix) {
            let number = text.rsplit_once(' ').map_or("", |(n, _)| n.trim());
            let digits: String = number
                .chars()
                .filter(|c| !matches!(c, '.' | ',') && !c.is_whitespace())
                .collect();
            return if let Ok(n) = digits.parse::<u64>() {
                youtube::views(&Value::from(n))
            } else {
                number.into()
            };
        }
    }
    text
}

pub fn video(app: &App, id: &str, query: &str, filter: Option<usize>, history: bool) {
    let pane = Pane::new(app);
    if id == "__MORE__" {
        more(app, &pane, &clean(query.trim()));
        return;
    }
    if !valid_id(id) {
        search(app, &pane, &clean(query.trim()), filter);
        return;
    }
    let Pane {
        accent,
        green,
        magenta,
        cyan,
        yellow,
        muted,
        sep,
        ..
    } = &pane;
    let mut files = [
        app.cache.join("last_list.json"),
        app.config.join("watch_history.json"),
    ];
    if history {
        files.reverse();
    }
    let mut video = files
        .iter()
        .find_map(|path| {
            load(path)
                .into_list()
                .into_iter()
                .find(|item| item["id"].text() == id)
        })
        .unwrap_or_default();
    if video == Value::Null {
        video = load(&app.cache.join("videos_db.json")).take(id);
    }
    if video == Value::Null {
        video = obj!("title"=>format!("Video {id}"), "channel"=>"YouTube");
    }
    if let Some(path) = thumbnail_with_url(app, id, Some(video["thumb_url"].text())) {
        image(&path, false);
    } else {
        println!(
            "\n {muted}[{} {id}]{RESET}\n",
            app.tr(
                "Thumbnail unavailable for",
                "Vignette indisponible pour",
                "Miniatura indisponível para"
            )
        );
    }
    pane.title(&explorer::title(app, video["title"].text()));
    let duration = if video["duration"] == Value::Null && video["duration_raw"] == Value::Null {
        "—".into()
    } else {
        display_duration(app, &video)
    };
    let channel = match video["channel"].text() {
        "" => "—".into(),
        channel => clean(channel),
    };
    let link = match video["url"].text() {
        "" => youtube::watch_url(id),
        url => clean(url),
    };
    println!(
        " {accent}{channel_icon} {}{RESET} {green}{channel}{RESET}",
        app.tr("Channel:", "Chaîne :", "Canal:"),
        channel_icon = app.theme.icons.channel
    );
    println!(
        " {accent}{time_icon} {}{RESET} {yellow}{duration}{RESET}   {accent}{views_icon} {}{RESET} {magenta}{}{RESET}",
        app.tr("Runtime:", "Durée :", "Duração:"),
        app.tr("Views:", "Vues :", "Visualizações:"),
        views(&video),
        time_icon = app.theme.icons.time,
        views_icon = app.theme.icons.views,
    );
    println!(
        " {accent}{date_icon} {}{RESET} {cyan}{}{RESET}",
        app.tr("Posted :", "Publié :", "Postado:"),
        published(app, &video, now()),
        date_icon = app.theme.icons.date
    );
    println!(
        " {accent}{link_icon} {}{RESET} {muted}{link}{RESET}\n {sep}",
        app.tr("Link   :", "Lien   :", "Link   :"),
        link_icon = app.theme.icons.link
    );
    println!(" {yellow}{}{RESET} MPV  {magenta}[Alt+A]{RESET} {music_icon} {}  {cyan}[Alt+D]{RESET} {}  {green}[Alt+C]{RESET} {}  {green}[Alt+L]{RESET} {}",
        app.tr("[Enter]", "[Entrée]", "[Enter]"),
        app.tr("Audio+Cava", "Audio+Cava", "Áudio+Cava"),
        app.tr("Download", "Télécharger", "Baixar"),
        app.tr("Channel", "Chaîne", "Canal"),
        app.tr("Copy link", "Copier lien", "Copiar link"),
        music_icon = app.theme.icons.music);
}

fn more(app: &App, pane: &Pane, query: &str) {
    let Pane {
        accent,
        fg,
        text,
        green,
        magenta,
        cyan,
        yellow,
        sep,
        ..
    } = pane;
    let state = load(&app.cache.join("state.json"));
    let query = match state["query"].text() {
        "" if query.is_empty() => app.tr("your term", "votre terme", "seu termo").into(),
        "" => query.into(),
        value => clean(value),
    };
    let channel = clean(state["channel_title"].text());
    let filter = labels(app)[filter_index(state["filter"].text())];
    let count = match state["count"].num() {
        0 => load(&app.cache.join("last_list.json")).list().len() as u64,
        count => count,
    };
    let plural = if count == 1 { "" } else { "s" };
    let video = app.tr("video", "vidéo", "vídeo");
    let title = app.tr(
        "Load More Results (+30 per page)",
        "Charger plus de résultats (30 sur 30)",
        "Carregar mais resultados (30 de 30)",
    );
    println!(
        "\n {cyan}{more_icon}{RESET} {accent}{title}{RESET}\n {sep}",
        more_icon = app.theme.icons.more
    );
    println!(
        "\n {accent}{search_icon}  {}{RESET} {yellow}“{query}”{RESET}",
        app.tr("Search      :", "Recherche   :", "Busca       :"),
        search_icon = app.theme.icons.search
    );
    if !channel.is_empty() {
        println!(
            " {accent}{channel_icon}  {}{RESET} {green}{channel}{RESET}",
            app.tr("Channel     :", "Chaîne      :", "Canal       :"),
            channel_icon = app.theme.icons.channel
        );
    }
    println!(
        " {accent}{filter_icon}  {}{RESET} {magenta}{filter}{RESET}",
        app.tr("Filter      :", "Filtre      :", "Filtro      :"),
        filter_icon = app.theme.icons.filter
    );
    println!(
        " {accent}{video_icon}  {}{RESET} {fg}{count} {video}{plural}{RESET}",
        app.tr("Loaded      :", "Chargées    :", "Carregados  :"),
        video_icon = app.theme.icons.video
    );
    println!(
        " {accent}{more_icon}  {}{RESET} {green}+{PAGE} {video}s ({}–{}){RESET}\n\n {sep}",
        app.tr("Next batch  :", "Prochain lot:", "Próximo lote:"),
        count.saturating_add(1),
        count.saturating_add(PAGE as u64),
        more_icon = app.theme.icons.more
    );
    println!(
        " {green}↳ {}{RESET}",
        app.tr(
            "Press [Enter] on this line or [Alt+M] / [Ctrl+E] anywhere",
            "Appuyez sur [Entrée] sur cette ligne ou [Alt+M] / [Ctrl+E] n’importe où",
            "Pressione [Enter] nesta linha ou [Alt+M] / [Ctrl+E] em qualquer lugar"
        )
    );
    println!(
        " {text}  {}{RESET}",
        app.tr(
            "to load the next 30 videos while keeping the current list!",
            "pour charger les 30 vidéos suivantes en conservant la liste actuelle !",
            "para carregar os próximos 30 vídeos mantendo a lista atual!"
        )
    );
}

fn search(app: &App, pane: &Pane, query: &str, filter: Option<usize>) {
    let Pane {
        accent,
        fg,
        text,
        green,
        magenta,
        cyan,
        yellow,
        muted,
        red,
        sep,
        ..
    } = pane;
    let recent = load(&app.config.join("search_history.json"));
    let watched = load(&app.config.join("watch_history.json")).list().len();
    let filter = filter
        .unwrap_or_else(|| filter_index(load(&app.cache.join("state.json"))["filter"].text()));
    let version = env!("CARGO_PKG_VERSION");
    println!(
        "\n {red}{brand_icon}{RESET} {accent}omayt{RESET} {muted}(v{version}){RESET}\n {sep}",
        brand_icon = app.theme.icons.brand
    );
    if query.is_empty() {
        println!(
            "\n {cyan}{search_icon}  {}{RESET}",
            app.tr("How to search:", "Comment chercher :", "Como buscar:"),
            search_icon = app.theme.icons.search
        );
        println!(
            "    {text}{}{RESET}",
            app.tr(
                "1. Type any term in the search bar at the top",
                "1. Saisissez un terme dans la barre de recherche en haut",
                "1. Digite um termo na barra de busca no topo"
            )
        );
        println!(
            "    {text}2. {} {yellow}Enter{RESET}{text} {} {yellow}Ctrl+S{RESET}{text} {}{RESET}",
            app.tr("Press", "Appuyez sur", "Pressione"),
            app.tr(
                "(on this line) or",
                "(sur cette ligne) ou",
                "(nesta linha) ou"
            ),
            app.tr(
                "(on any line)",
                "(sur n’importe quelle ligne)",
                "(em qualquer linha)"
            )
        );
        println!("    {green}{channel_icon} {}{RESET} {text}{} {yellow}name/{RESET} {text}{} {yellow}name/topic{RESET}",
            app.tr("Channel videos:", "Vidéos d’une chaîne :", "Vídeos de um canal:"),
            app.tr("type", "tapez", "digite"),
            app.tr("(e.g. raimundo/) or", "(ex. raimundo/) ou", "(ex.: raimundo/) ou"), channel_icon = app.theme.icons.channel);
    } else {
        if let Some((channel, term)) = youtube::channel_query(query) {
            let label = if term.is_empty() {
                app.tr(
                    "Ready to list videos from channel",
                    "Prêt à lister les vidéos de la chaîne",
                    "Pronto para listar os vídeos do canal",
                )
            } else {
                app.tr(
                    "Ready to search inside channel",
                    "Prêt à chercher dans la chaîne",
                    "Pronto para buscar dentro do canal",
                )
            };
            if app.lang == "fr" {
                println!(
                    "\n {green}{channel_icon}  {label} « {channel} » :{RESET}",
                    channel_icon = app.theme.icons.channel
                );
            } else {
                println!(
                    "\n {green}{channel_icon}  {label} “{channel}”:{RESET}",
                    channel_icon = app.theme.icons.channel
                );
            }
        } else {
            println!(
                "\n {cyan}{search_icon}  {}{RESET}",
                app.tr(
                    "Ready to search YouTube:",
                    "Prêt à chercher sur YouTube :",
                    "Pronto para buscar no YouTube:"
                ),
                search_icon = app.theme.icons.search
            );
        }
        println!("    {yellow}“{query}”{RESET}");
        println!(
            "    {green}↳ {}{RESET}",
            app.tr(
                "Press [Enter] or [Ctrl+S] now to search (30 results)!",
                "Appuyez maintenant sur [Entrée] ou [Ctrl+S] pour chercher (30 résultats) !",
                "Pressione [Enter] ou [Ctrl+S] agora para buscar (30 resultados)!"
            )
        );
    }
    println!(
        "\n {magenta}{filter_icon}  {}{RESET} {fg}{} {}{RESET} {muted}({}){RESET}",
        app.tr("Active Filter:", "Filtre actif :", "Filtro ativo:"),
        app.theme.icons.filters[filter],
        labels(app)[filter],
        app.tr(
            "Alt+F to change",
            "Alt+F pour changer",
            "Alt+F para alterar"
        ),
        filter_icon = app.theme.icons.filter
    );
    println!(
        "\n {sep}\n {accent}⌨  {}{RESET}",
        app.tr(
            "TUI Quick Shortcuts:",
            "Raccourcis rapides de la TUI :",
            "Atalhos rápidos da TUI:"
        )
    );
    println!(
        "   {yellow}Enter{RESET}    {} {fg}mpv{RESET} ({} • {})",
        app.tr(
            "Watch video in",
            "Regarder la vidéo dans",
            "Assistir ao vídeo no"
        ),
        app.tr("Wayland Window", "Fenêtre Wayland", "Janela Wayland"),
        app.tr("VA-API GPU", "GPU VA-API", "GPU VA-API")
    );
    println!(
        "   {yellow}Alt+F{RESET}    {} {magenta}{}{RESET} ({})",
        app.tr("Change", "Changer le", "Alterar o"),
        app.tr(
            "YouTube search filter",
            "filtre de recherche YouTube",
            "filtro de busca do YouTube"
        ),
        app.tr(
            "date, views, duration, live",
            "date, vues, durée, direct",
            "data, views, duração, ao vivo"
        )
    );
    println!(
        "   {yellow}Alt+M{RESET}    {} {cyan}+{PAGE} {}{RESET} {} {yellow}Ctrl+E{RESET})",
        app.tr("Load", "Charger", "Carregar"),
        app.tr("more results", "résultats de plus", "resultados"),
        app.tr(
            "for this search (or",
            "pour cette recherche (ou",
            "para esta busca (ou"
        )
    );
    println!(
        "   {yellow}Alt+A{RESET}    {} {magenta}{}{RESET} {}",
        app.tr("Listen to", "Écouter la", "Ouvir"),
        app.tr(
            "Music with CAVA Visualizer",
            "musique avec le visualiseur CAVA",
            "música com o visualizador CAVA"
        ),
        app.tr("in the terminal!", "dans le terminal !", "no terminal!")
    );
    let downloads = if std::env::var_os("OMAYT_DOWNLOAD_DIR").is_some() {
        clean(&app.downloads.to_string_lossy())
    } else {
        "~/Videos/omayt".into()
    };
    println!(
        "   {yellow}Alt+D{RESET}    {} {text}{downloads}{RESET}",
        app.tr(
            "Download video (MP4) or audio (MP3/M4A) to",
            "Télécharger la vidéo (MP4) ou l’audio (MP3/M4A) vers",
            "Baixar o vídeo (MP4) ou o áudio (MP3/M4A) em"
        )
    );
    println!(
        "   {yellow}Alt+C{RESET}    {}",
        app.tr(
            "Open all videos from the selected video’s channel",
            "Ouvrir toutes les vidéos de la chaîne sélectionnée",
            "Abrir todos os vídeos do canal do vídeo selecionado"
        )
    );
    println!(
        "   {yellow}Alt+L{RESET}    {} ({text}wl-copy{RESET})",
        app.tr(
            "Copy the video link",
            "Copier le lien de la vidéo",
            "Copiar o link do vídeo"
        )
    );
    println!(
        "   {yellow}Ctrl+S{RESET}   {}",
        app.tr(
            "Search YouTube for the text in the bar",
            "Rechercher sur YouTube le texte de la barre",
            "Buscar no YouTube o texto da barra"
        )
    );
    let saved = if watched == 1 {
        app.tr("saved", "enregistrée", "salvo")
    } else {
        app.tr("saved", "enregistrées", "salvos")
    };
    println!(
        "   {yellow}Ctrl+H{RESET}   {} ({watched} {saved})",
        app.tr(
            "Open watched video history",
            "Ouvrir l’historique des vidéos vues",
            "Abrir o histórico de vídeos assistidos"
        )
    );
    println!(
        "   {yellow}Ctrl+B{RESET}   {}",
        app.tr(
            "Open Downloads Library (local videos & music)",
            "Ouvrir la bibliothèque de téléchargements",
            "Abrir a biblioteca de downloads (vídeos e músicas)"
        )
    );
    println!(
        "   {yellow}Ctrl+F{RESET}   {}",
        app.tr(
            "Toggle local list filter",
            "Activer/désactiver le filtre local",
            "Ativar/desativar o filtro local"
        )
    );
    println!(
        "   {yellow}Esc{RESET}      {}",
        app.tr(
            "Back to Menu / Quit",
            "Retour au menu / Quitter",
            "Voltar ao menu / Sair"
        )
    );
    if !recent.list().is_empty() {
        println!(
            "\n {sep}\n {accent}{history_icon}  {}{RESET}",
            app.tr(
                "Recent Searches:",
                "Recherches récentes :",
                "Buscas recentes:"
            ),
            history_icon = app.theme.icons.history
        );
        for q in recent.list().iter().take(6) {
            println!("   {muted}•{RESET} {text}{}{RESET}", clean(q.text()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn localized_dates_and_legacy_counts() {
        let mut app = App::new();
        app.lang = "pt";
        assert_eq!(age(&app, 2 * 3600, true), "hoje");
        assert_eq!(age(&app, 2 * 3600, false), "há 2 horas");
        assert_eq!(age(&app, 86400, false), "ontem");
        assert_eq!(age(&app, 14 * 86400, false), "há 2 semanas");
        assert_eq!(age(&app, 45 * 86400, false), "há 1 mês");
        assert_eq!(age(&app, 65 * 86400, false), "há 2 meses");
        assert_eq!(
            published(&app, &obj!("duration" => "DIRECT"), 0),
            "Ao vivo agora"
        );
        app.lang = "fr";
        assert_eq!(age(&app, 65 * 86400, false), "il y a 2 mois");
        assert_eq!(views(&obj!("views" => "15.000 visualizações")), "15.0K");
        assert_eq!(views(&obj!("views" => "aucune vue")), "0");
        assert_eq!(views(&obj!("views" => "1.2M views")), "1.2M");
        assert_eq!(views(&obj!("views_raw" => 5050u64)), "5.0K");
    }

    #[test]
    fn two_line_wrap_respects_terminal_width_and_removes_control_sequences() {
        assert_eq!(wrap("a  bc def gh ij", 5), ["a bc", "def"]);
        assert_eq!(wrap("abcdefghij", 4), ["abcd", "efgh"]);
        assert_eq!(wrap("\x1b[35m画面\x1b[0m\nmore", 4), ["画面", "more"]);
        assert!(wrap("  ", 10).is_empty());
    }
}
