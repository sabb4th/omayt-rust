use crate::config::{load, App};
use crate::json::Value;
use crate::terminal::{clean, clip, copy, input, pause, visible_len, Picker, RESET};
use crate::{library, media, menu, player, preview, youtube};
use std::io;
use youtube::{display_duration, filter_index, labels, valid_id, watch_url, FILTERS, PAGE};

fn valid_videos(list: Value) -> Vec<Value> {
    let mut videos = list.into_list();
    videos.retain(|item| valid_id(item["id"].text()));
    videos
}

pub fn last_search(app: &App, state: &Value) -> Vec<Value> {
    // Older versions also stored the watch history in last_list.json.
    if state["mode"].text() == "history" {
        return Vec::new();
    }
    valid_videos(load(&app.cache.join("last_list.json")))
}

pub fn history(app: &App) -> Vec<Value> {
    valid_videos(load(&app.config.join("watch_history.json")))
}

pub fn filter_short(app: &App, filter: usize) -> &'static str {
    match filter {
        0 => app.tr("Default", "Défaut", "Padrão"),
        2 if app.lang == "fr" => "Semaine",
        3 if app.lang == "fr" => "Ce mois",
        5 if app.lang == "fr" => "Plus vues",
        6 => app.tr("Short", "Courtes", "Curtos"),
        7 => app.tr("Medium", "Moyennes", "Médios"),
        8 => app.tr("Long", "Longues", "Longos"),
        9 if app.lang == "fr" => "Direct",
        _ => labels(app)[filter],
    }
}

pub fn title(app: &App, raw: &str) -> String {
    let text = clean(&raw.replace(['\t', '\n', '\r'], " "));
    let text = text.trim();
    if matches!(text, "" | "Untitled" | "Sans titre" | "Sem título") {
        return app.tr("Untitled", "Sans titre", "Sem título").into();
    }
    if let Some((prefix, id)) = text.split_once(' ') {
        if matches!(prefix, "Video" | "Vidéo" | "Vídeo") && valid_id(id.trim()) {
            return format!("{} {}", app.tr("Video", "Vidéo", "Vídeo"), id.trim());
        }
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn video_rows(app: &App, videos: &[Value], out: &mut String) -> usize {
    let muted = app.theme.fg("muted");
    let fg = app.theme.fg("foreground");
    let yellow = app.theme.bold_fg("yellow");
    let mut title_width = 0;
    let mut duration_width = 7;
    let mut items = Vec::with_capacity(videos.len());
    for video in videos {
        let id = video["id"].text();
        if !valid_id(id) {
            continue;
        }
        // Keep a malformed cached title from expanding every row indefinitely.
        let title = clip(&title(app, video["title"].text()), 512);
        let width = visible_len(&title);
        let dur = if video["duration"] == Value::Null && video["duration_raw"] == Value::Null {
            "??:??".into()
        } else {
            clip(&display_duration(app, video), 16)
        };
        title_width = title_width.max(width);
        duration_width = duration_width.max(dur.chars().count());
        items.push((id, title, width, dur));
    }
    let count = items.len();
    let index_width = count.to_string().len().max(2);
    for (n, (id, title, width, dur)) in items.into_iter().enumerate() {
        use std::fmt::Write as _;
        let pad = title_width - width;
        let _ = writeln!(
            out,
            "{id}\t{muted}{:0index_width$}.{RESET} {fg}{title}{RESET}{:pad$}\t {yellow}[{dur:>duration_width$}]{RESET}",
            n + 1,
            ""
        );
    }
    count
}

pub fn rows(app: &App, videos: &[Value], note: &str, more: bool) -> String {
    let cyan = app.theme.bold_fg("cyan");
    let muted = app.theme.fg("muted");
    let search = app.tr(
        "Search YouTube for the text typed above",
        "Rechercher sur YouTube le texte saisi ci-dessus",
        "Buscar no YouTube o texto digitado acima",
    );
    let hint = if note.is_empty() {
        app.tr(
            "Type above and press Enter or Ctrl+S",
            "Saisissez un terme ci-dessus puis Entrée ou Ctrl+S",
            "Digite acima e pressione Enter ou Ctrl+S",
        )
    } else {
        note
    };
    let search_icon = app.theme.icons.search;
    let history_icon = app.theme.icons.history;
    let more_icon = app.theme.icons.more;
    let mut out = format!(
        "__SEARCH__\t{cyan}{search_icon}  [{search}]{RESET}{muted} ({}){RESET}\n",
        clean(hint)
    );
    let count = video_rows(app, videos, &mut out);
    if count == 0 {
        let msg = app.tr(
            "No videos loaded — type your search above and press Enter or Ctrl+S",
            "Aucune vidéo chargée — saisissez une recherche ci-dessus puis Entrée ou Ctrl+S",
            "Nenhum vídeo carregado — digite sua busca acima e pressione Enter ou Ctrl+S",
        );
        let accent = app.theme.bold_fg("accent");
        out.push_str(&format!(
            "__HISTORY__\t{accent}{history_icon}  [{msg}]{RESET}\n"
        ));
    } else if more {
        let msg = app.tr(
            "Load 30 more results",
            "Charger 30 résultats de plus",
            "Carregar mais 30 resultados",
        );
        let hint = app.tr("Enter here or", "Entrée ici ou", "Enter aqui ou");
        let loaded = app.tr("loaded", "chargées", "carregados");
        out.push_str(&format!("__MORE__\t{cyan}{more_icon}  [{msg}]{RESET}{muted} ({hint} Alt+M / Ctrl+E • {count} {loaded}){RESET}\n"));
    }
    out
}

#[derive(Default)]
struct Search {
    query: String,
    channel: String,
    subquery: String,
    filter: usize,
    last: bool,
    history: bool,
    end: bool,
    empty_note: String,
}

impl Search {
    fn new(query: &str, filter: usize, state: &Value) -> Self {
        Self {
            query: clean(query.trim()),
            channel: clean(state["channel_title"].text().trim()),
            subquery: clean(state["channel_subquery"].text().trim()),
            filter,
            ..Self::default()
        }
    }

    fn note(&self, app: &App, count: usize) -> String {
        if self.query.is_empty() {
            return self.empty_note.clone();
        }
        let mut prefix = if self.channel.is_empty() {
            let label = if self.last {
                app.tr("Last search:", "Dernière recherche :", "Última busca:")
            } else {
                app.tr("Search:", "Recherche :", "Busca:")
            };
            format!("{label} {}", self.query)
        } else {
            let label = app.tr("Channel:", "Chaîne :", "Canal:");
            let sub = if self.subquery.is_empty() {
                String::new()
            } else {
                format!(" / {}", self.subquery)
            };
            format!("{label} {}{sub} ({})", self.channel, self.query)
        };
        let video = app.tr("video", "vidéo", "vídeo");
        let plural = if count == 1 { "" } else { "s" };
        prefix.push_str(&format!(" • {count} {video}{plural}"));
        if self.filter != 0 {
            prefix.push_str(&format!(
                " • [{} {}]",
                app.tr("Filter:", "Filtre :", "Filtro:"),
                filter_short(app, self.filter)
            ));
        }
        if self.end {
            prefix.push_str(app.tr(" (end)", " (fin)", " (fim)"));
        }
        prefix
    }

    fn label(&self, app: &App, music: bool, count: usize) -> String {
        let mut label = format!("{} omayt", app.theme.icons.brand);
        if self.history {
            label.push_str(app.tr(" • History", " • Historique", " • Histórico"));
        }
        if music {
            label.push_str(app.tr(" • Music Mode", " • Mode musique", " • Modo música"));
        }
        if !self.query.is_empty() {
            let (kind, name) = if self.channel.is_empty() {
                (app.tr("Search:", "Recherche :", "Busca:"), &self.query)
            } else {
                (app.tr("Channel:", "Chaîne :", "Canal:"), &self.channel)
            };
            label.push_str(&format!(" • {kind} {name} ({count})"));
        }
        if self.filter != 0 {
            label.push_str(&format!(
                " • {} {}",
                app.tr("Filter:", "Filtre :", "Filtro:"),
                filter_short(app, self.filter)
            ));
        }
        label
    }

    fn header(&self, app: &App, music: bool, more: bool, from_menu: bool) -> String {
        let note = app.theme.icons.music;
        let enter = if music {
            format!(
                "{note} {}",
                app.tr("Play Cava", "Lire Cava", "Reproduzir Cava")
            )
        } else {
            app.tr("Open/Search", "Ouvrir/Chercher", "Abrir/Buscar")
                .to_string()
        };
        let search = app.tr("Search", "Chercher", "Buscar");
        let filter = if self.filter == 0 {
            app.tr("Filter", "Filtre", "Filtro").to_string()
        } else {
            format!(
                "{} {}",
                app.theme.icons.filter,
                filter_short(app, self.filter)
            )
        };
        let more = if more { " │ Alt-M:+30" } else { "" };
        let download = app.tr("Download", "Téléch.", "Baixar");
        let library = app.tr("Library", "Biblio.", "Biblioteca");
        let history = app.tr("History", "Histo.", "Histórico");
        let back = if from_menu { " │ Esc:Menu" } else { "" };
        format!("Enter:{enter} │ Ctrl-S:{search} │ Alt-F:{filter}{more} │ Alt-A:{note} Cava │ Alt-D:{download} │ Ctrl-B:{library} │ Ctrl-H:{history}{back}")
    }
}

pub fn search_rows(app: &App, list: &[Value], query: &str, filter: usize) -> String {
    let note = if query.is_empty() {
        app.tr(
            "Type a term above and press Enter or Ctrl+S",
            "Saisissez un terme ci-dessus puis Entrée ou Ctrl+S",
            "Digite um termo acima e pressione Enter ou Ctrl+S",
        )
        .to_string()
    } else {
        let state = load(&app.cache.join("state.json"));
        Search::new(query, filter, &state).note(app, list.len())
    };
    rows(app, list, &note, false)
}

fn choose_filter(app: &App, current: usize) -> io::Result<Option<usize>> {
    if let Ok(result) = menu::choose_filter(app, current) {
        return Ok(result);
    }
    let accent = app.theme.bold_fg("accent");
    let yellow = app.theme.bold_fg("yellow");
    let green = app.theme.bold_fg("green");
    let fg = app.theme.fg("foreground");
    let mut data = String::new();
    for (i, label) in labels(app).iter().enumerate() {
        let marker = if i == current {
            format!("{green}✓{RESET}")
        } else {
            " ".into()
        };
        let icon = app.theme.icons.filters[i];
        data.push_str(&format!(
            "{i}\t{marker} {yellow}[{i}]{RESET} {accent}{icon}{RESET}  {fg}{label}{RESET}\n"
        ));
    }
    let picker = Picker {
        label: &format!(
            "{} {}",
            app.theme.icons.filter,
            app.tr("Search Filter", "Filtre de recherche", "Filtro de pesquisa")
        ),
        prompt: app.tr("Filter", "Filtre", "Filtro"),
        keys: "enter,0,1,2,3,4,5,6,7,8,9",
        position: current + 1,
        ..Picker::default()
    };
    let Some(selection) = picker.run(app, &data)? else {
        return Ok(None);
    };
    Ok(selection
        .key
        .parse::<usize>()
        .or_else(|_| selection.id.parse())
        .ok()
        .filter(|i| *i < FILTERS.len()))
}

fn act(app: &App, items: &[Value], idx: usize, key: &str, music: bool) -> io::Result<usize> {
    let video = &items[idx];
    let url = watch_url(video["id"].text());
    match key {
        "alt-l" => {
            copy(app, &url)?;
            Ok(idx)
        }
        "alt-d" => {
            if media::download(app, &url)? {
                pause();
            }
            Ok(idx)
        }
        _ => {
            let audio = key == "alt-a" || (music && key != "alt-w");
            if audio {
                player::remote_playlist(app, items, idx)
            } else {
                player::remote(app, video, false, items.get(idx + 1))?;
                Ok(idx)
            }
        }
    }
}

fn search_status(app: &App, query: &str, filter: usize) {
    let mut message = match youtube::channel_query(query) {
        Some((channel, term)) if term.is_empty() => app
            .tr(
                &format!("Loading videos from channel “{channel}”"),
                &format!("Chargement des vidéos de la chaîne « {channel} »"),
                &format!("Carregando vídeos do canal “{channel}”"),
            )
            .to_string(),
        Some((channel, term)) => app
            .tr(
                &format!("Searching for “{term}” in channel “{channel}”"),
                &format!("Recherche de « {term} » sur la chaîne « {channel} »"),
                &format!("Pesquisando “{term}” no canal “{channel}”"),
            )
            .to_string(),
        None => app
            .tr(
                &format!("Searching YouTube for “{query}”"),
                &format!("Recherche de « {query} » sur YouTube"),
                &format!("Pesquisando “{query}” no YouTube"),
            )
            .to_string(),
    };
    if filter != 0 {
        message.push_str(&format!(" [{}]", filter_short(app, filter)));
    }
    eprint!(
        "  {}omayt{RESET} · {}…\r",
        app.theme.bold_fg("accent"),
        clean(&message)
    );
}

pub fn run(
    app: &App,
    initial: &str,
    filter: usize,
    start_history: bool,
    music: bool,
) -> io::Result<()> {
    browse(app, initial, filter, start_history, music, false)
}

pub fn from_menu(
    app: &App,
    initial: &str,
    filter: usize,
    start_history: bool,
    music: bool,
) -> io::Result<()> {
    browse(app, initial, filter, start_history, music, true)
}

fn browse(
    app: &App,
    initial: &str,
    filter: usize,
    start_history: bool,
    music: bool,
    from_menu: bool,
) -> io::Result<()> {
    let state_path = app.cache.join("state.json");
    let history_label = app.tr(
        "Watched Video History",
        "Historique des vidéos vues",
        "Histórico de vídeos assistidos",
    );
    let mut search = Search::new(initial, filter, &Value::Null);
    let mut limit = PAGE;
    let mut more = false;
    let mut videos = if start_history {
        search.history = true;
        search.empty_note = history_label.into();
        history(app)
    } else if search.query.is_empty() {
        let state = load(&state_path);
        let list = last_search(app, &state);
        if !list.is_empty() {
            search = Search::new(
                state["query"].text(),
                if filter == 0 {
                    filter_index(state["filter"].text())
                } else {
                    filter
                },
                &state,
            );
            search.last = true;
            limit = (state["limit"].num() as usize)
                .max(list.len())
                .clamp(PAGE, 100_000);
            more = !search.query.is_empty() && state["has_more"] != Value::Bool(false);
        }
        list
    } else {
        search_status(app, &search.query, filter);
        let list = youtube::search(app, &search.query, filter, limit, &[])?;
        search = Search::new(&search.query, filter, &load(&state_path));
        more = !list.is_empty();
        list
    };
    preview::background(app, &videos);
    player::prefetch_first(app, &videos, music);
    let mut position = if videos.is_empty() { 1 } else { 2 };
    loop {
        let picker = Picker {
            label: &search.label(app, music, videos.len()),
            header: &search.header(app, music, more, from_menu),
            position,
            search: true,
            keys:
                "enter,ctrl-s,alt-f,ctrl-o,alt-m,ctrl-e,ctrl-h,ctrl-b,alt-a,alt-w,alt-d,alt-l,alt-c",
            prompt: app.tr(
                "Search YouTube",
                "Rechercher sur YouTube",
                "Buscar no YouTube",
            ),
            preview: &format!(
                "--internal-preview {}{}--filter {} {{1}} {{q}}",
                if search.history { "--history " } else { "" },
                if music {
                    "--prefetch-audio "
                } else {
                    "--prefetch-video "
                },
                FILTERS[search.filter]
            ),
        };
        let note = search.note(app, videos.len());
        let Some(choice) = picker.run(app, &rows(app, &videos, &note, more))? else {
            return Ok(());
        };
        let key = choice.key.as_str();
        let mut typed = choice.query;
        let mut next_filter = search.filter;
        let mut paginate = false;
        match key {
            "ctrl-b" => {
                library::from_menu(app)?;
                continue;
            }
            "alt-f" | "ctrl-o" => {
                let Some(new_filter) = choose_filter(app, search.filter)? else {
                    continue;
                };
                next_filter = new_filter;
                if typed.is_empty() {
                    typed.clone_from(&search.query);
                }
                if typed.is_empty() {
                    search.filter = new_filter;
                    search.empty_note = format!(
                        "{} {}",
                        app.tr("Filter:", "Filtre :", "Filtro:"),
                        labels(app)[new_filter]
                    );
                    continue;
                }
            }
            _ if key == "ctrl-h" || (choice.id == "__HISTORY__" && typed.is_empty()) => {
                videos = history(app);
                preview::background(app, &videos);
                search = Search {
                    filter: search.filter,
                    history: true,
                    empty_note: history_label.into(),
                    ..Search::default()
                };
                more = false;
                position = if videos.is_empty() { 1 } else { 2 };
                continue;
            }
            "alt-m" | "ctrl-e" => paginate = true,
            "ctrl-s" => {}
            "alt-c" if valid_id(&choice.id) => {
                let Some(video) = videos.iter().find(|v| v["id"].text() == choice.id) else {
                    continue;
                };
                let cid = video["channel_id"].text().trim();
                let cname = video["channel"].text().trim();
                typed = if youtube::valid_channel_id(cid) {
                    if !cname.is_empty() && !cname.contains('/') {
                        youtube::cache_channel(app, cname, cid, cname);
                        format!("{cname}/")
                    } else {
                        format!("{cid}/")
                    }
                } else if !cname.is_empty() && cname != "YouTube" && !cname.contains('/') {
                    format!("{cname}/")
                } else {
                    continue;
                };
                next_filter = 0;
            }
            _ if choice.id == "__MORE__" => paginate = true,
            _ if valid_id(&choice.id) => {
                if let Some(i) = videos.iter().position(|v| v["id"].text() == choice.id) {
                    position = i + 2;
                    match act(app, &videos, i, key, music) {
                        Ok(last_idx) => position = last_idx + 2,
                        Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                        Err(e) => {
                            app.message(&e.to_string());
                            pause();
                        }
                    }
                }
                continue;
            }
            _ => {}
        }
        let old = if paginate {
            if !more || search.query.is_empty() {
                continue;
            }
            typed.clone_from(&search.query);
            let loading = app.tr(
                "Loading +30 results for",
                "Chargement de +30 résultats pour",
                "Carregando +30 resultados de",
            );
            app.message(&format!(
                "{loading} “{typed}” ({}–{})...",
                videos.len() + 1,
                videos.len() + PAGE
            ));
            videos.as_slice()
        } else {
            if typed.is_empty() {
                println!(
                    "\n  {}{} omayt • {}{RESET}",
                    app.theme.bold_fg("accent"),
                    app.theme.icons.brand,
                    app.tr(
                        "New YouTube Search",
                        "Nouvelle recherche YouTube",
                        "Nova busca no YouTube"
                    )
                );
                println!(
                    "  {}{}{RESET}",
                    app.theme.fg("muted"),
                    app.tr(
                        "Tip: type channel/ (e.g. raimundo/) for all videos from a channel",
                        "Astuce : tapez chaîne/ (ex. raimundo/) pour les vidéos d’une chaîne",
                        "Dica: digite canal/ (ex.: raimundo/) para os vídeos de um canal"
                    )
                );
                typed = input(app.tr(
                    "Type your search",
                    "Saisissez votre recherche",
                    "Digite sua busca",
                ))?;
            }
            if typed.is_empty() {
                continue;
            }
            search_status(app, &typed, next_filter);
            &[]
        };
        let new_limit = if paginate { limit + PAGE } else { PAGE };
        match youtube::search(app, &typed, next_filter, new_limit, old) {
            Ok(list) => {
                more = list.len() > old.len();
                position = (old.len() + 2).min(list.len() + 1);
                preview::background(app, &list[old.len()..]);
                if old.is_empty() {
                    player::prefetch_first(app, &list, music);
                }
                videos = list;
                search = Search::new(&typed, next_filter, &load(&state_path));
                search.end = paginate && !more;
                limit = new_limit;
            }
            Err(e) => {
                app.message(&e.to_string());
                pause();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_columns_align_by_terminal_cells_and_localize_cached_titles() {
        let mut app = App::new();
        app.lang = "pt";
        let videos = [
            obj!("id"=>"12345678901", "title"=>"画面", "duration"=>"1:04:32"),
            obj!("id"=>"22222222222", "title"=>"a\tb", "duration"=>"LIVE"),
        ];
        let rows = rows(&app, &videos, "", true);
        let mut lines = rows.lines();
        assert!(clean(lines.next().unwrap()).contains("Digite acima e pressione Enter ou Ctrl+S"));
        assert_eq!(
            clean(lines.next().unwrap()),
            "1234567890101. 画面 [1:04:32]"
        );
        assert_eq!(
            clean(lines.next().unwrap()),
            "2222222222202. a b  [AO VIVO]"
        );
        assert!(clean(lines.next().unwrap()).contains("Alt+M / Ctrl+E • 2 carregados"));
        assert_eq!(title(&app, "Video 12345678901"), "Vídeo 12345678901");
        assert_eq!(title(&app, "Sans titre"), "Sem título");
    }

    #[test]
    fn channel_and_paging_context_match_python() {
        let mut app = App::new();
        app.theme.icons = &crate::terminal::icons::NERD;
        app.lang = "pt";
        let mut search = Search::new(
            "@ex/teste",
            6,
            &obj!("channel_title"=>"Exemplo", "channel_subquery"=>"teste"),
        );
        search.end = true;
        assert_eq!(
            search.note(&app, 1),
            "Canal: Exemplo / teste (@ex/teste) • 1 vídeo • [Filtro: Curtos] (fim)"
        );
        assert_eq!(
            search.label(&app, true, 1),
            "󰗃 omayt • Modo música • Canal: Exemplo (1) • Filtro: Curtos"
        );
        assert_eq!(search.header(&app, true, false, true), "Enter:󰎆 Reproduzir Cava │ Ctrl-S:Buscar │ Alt-F:󰈲 Curtos │ Alt-A:󰎆 Cava │ Alt-D:Baixar │ Ctrl-B:Biblioteca │ Ctrl-H:Histórico │ Esc:Menu");
    }
}
