#![forbid(unsafe_code)]

#[macro_use]
mod json;
mod audio;
mod config;
mod explorer;
mod innertube;
mod library;
mod media;
mod menu;
#[cfg(test)]
mod oracle;
mod player;
mod preview;
mod terminal;
mod youtube;

use config::{language, load, App};
use std::{env, io, path::Path, process::ExitCode};
use youtube::{filter_index, try_filter_index, FILTERS, PAGE};

fn parse_filter_or_err(app: &App, raw: &str) -> io::Result<usize> {
    try_filter_index(raw).ok_or_else(|| {
        let valid = FILTERS.join("|");
        io::Error::other(format!(
            "{}: --filter {valid}",
            app.tr("Invalid filter", "Filtre invalide", "Filtro inválido")
        ))
    })
}

fn unknown_option_err(app: &App) -> io::Error {
    io::Error::other(app.tr(
        "Unknown option. See omayt --help.",
        "Option inconnue. Voir omayt --help.",
        "Opção desconhecida. Consulte omayt --help.",
    ))
}

fn run() -> io::Result<i32> {
    let mut app = App::new();
    let args: Vec<_> = env::args().skip(1).collect();
    let mut rest = args.as_slice();
    let mut chosen_filter: Option<usize> = None;
    let mut force_no_menu = false;

    while let Some(first) = rest.first() {
        let s = first.as_str();
        if s == "--lang" || s == "-L" {
            rest = &rest[1..];
            let raw = rest.first().map(String::as_str).unwrap_or("");
            app.lang = language(raw).ok_or_else(|| io::Error::other("--lang en|fr|pt"))?;
            app.lang_source = "cli";
            rest = &rest[1..];
        } else if let Some(raw) = s.strip_prefix("--lang=") {
            app.lang = language(raw).ok_or_else(|| io::Error::other("--lang en|fr|pt"))?;
            app.lang_source = "cli";
            rest = &rest[1..];
        } else if s == "-F" || s == "--filter" {
            rest = &rest[1..];
            let raw = rest
                .first()
                .map(String::as_str)
                .ok_or_else(|| parse_filter_or_err(&app, "").unwrap_err())?;
            chosen_filter = Some(parse_filter_or_err(&app, raw)?);
            rest = &rest[1..];
        } else if let Some(raw) = s.strip_prefix("--filter=") {
            chosen_filter = Some(parse_filter_or_err(&app, raw)?);
            rest = &rest[1..];
        } else if s == "-t" || s == "--no-menu" {
            force_no_menu = true;
            rest = &rest[1..];
        } else {
            break;
        }
    }

    if rest.is_empty() && (force_no_menu || chosen_filter.is_some()) {
        app.init()?;
        explorer::run(&app, "", chosen_filter.unwrap_or(0), false, false)?;
        return Ok(0);
    }

    let (command, args) = rest
        .split_first()
        .map_or(("--menu", &[][..]), |(first, tail)| (first.as_str(), tail));
    let arg = args.first().map(String::as_str).unwrap_or("");
    let tail = args.get(1..).unwrap_or_default();
    match command {
        "-v" | "--version" => {
            println!("omayt {}", env!("CARGO_PKG_VERSION"));
            return Ok(0);
        }
        "-h" | "--help" => {
            print!(
                "{} {}",
                app.theme.icons.brand,
                app.tr(
                    include_str!("../assets/help-en.txt"),
                    include_str!("../assets/help-fr.txt"),
                    include_str!("../assets/help-pt.txt")
                )
            );
            return Ok(0);
        }
        "--fix-ytdlp" => {
            app.fix()?;
            println!(
                "✓ {}",
                app.tr(
                    "Configured yt-dlp and mpv",
                    "yt-dlp et mpv configurés",
                    "yt-dlp e mpv configurados"
                )
            );
            return Ok(0);
        }
        "--internal-ytdl-hook" => return player::hook(&app, args),
        "--sixel" => {
            if arg.is_empty() {
                return Err(io::Error::other("Usage: omayt --sixel <image> [width]"));
            }
            let width = args
                .get(1)
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(640);
            preview::sixel(Path::new(arg), width.clamp(320, 1280), 1280)?;
            return Ok(0);
        }
        _ => {}
    }
    app.init()?;
    let active_filter = chosen_filter.unwrap_or(0);
    match command {
        "-m" | "--menu" if !force_no_menu && chosen_filter.is_none() => menu::run(&mut app)?,
        "-H" | "--history" => explorer::run(&app, "", active_filter, true, false)?,
        "-b" | "--library" | "--downloads" => library::run(&app)?,
        "--internal-prefetch" => preview::prefetch(&app, args),
        "--internal-stream-prefetch" => {
            let (audio, args) = match args.split_first() {
                Some((flag, rest)) if flag == "--audio" => (true, rest),
                _ => (false, args),
            };
            if let Some(id) = args.first() {
                player::run_hover_prefetch(&app, id, audio);
            }
        }
        "--internal-library-preview" => library::show(&app, arg),
        "--internal-preview" => {
            let mut rest_args = args;
            let mut history = false;
            let mut prefetch_mode: Option<bool> = None;
            while let Some((flag, tail_args)) = rest_args.split_first() {
                match flag.as_str() {
                    "--history" => {
                        history = true;
                        rest_args = tail_args;
                    }
                    "--prefetch-video" => {
                        prefetch_mode = Some(false);
                        rest_args = tail_args;
                    }
                    "--prefetch-audio" => {
                        prefetch_mode = Some(true);
                        rest_args = tail_args;
                    }
                    _ => break,
                }
            }
            let (filter, rest_args) = match rest_args {
                [flag, name, tail_args @ ..] if flag == "--filter" => {
                    (Some(filter_index(name)), tail_args)
                }
                _ => (chosen_filter, rest_args),
            };
            if let Some((id, query)) = rest_args.split_first() {
                preview::video(&app, id, &query.join(" "), filter, history);
                let _ = io::Write::flush(&mut io::stdout());
                if let Some(audio) = prefetch_mode {
                    player::spawn_hover_prefetch(&app, id, audio);
                }
            }
        }
        "--internal-history" => {
            let list = explorer::history(&app);
            print!(
                "{}",
                explorer::rows(
                    &app,
                    &list,
                    app.tr(
                        "Watched Video History",
                        "Historique des vidéos vues",
                        "Histórico de vídeos assistidos"
                    ),
                    false
                )
            );
        }
        "--internal-search" => {
            let state = load(&app.cache.join("state.json"));
            let (filter, query) = if arg == "--filter" && !tail.is_empty() {
                (parse_filter_or_err(&app, &tail[0])?, tail[1..].join(" "))
            } else if let Some(f) = chosen_filter {
                (f, args.join(" "))
            } else {
                (filter_index(state["filter"].text()), args.join(" "))
            };
            let list = if query.is_empty() {
                explorer::last_search(&app, &state)
            } else {
                youtube::search(&app, &query, filter, PAGE, &[])?
            };
            print!("{}", explorer::search_rows(&app, &list, &query, filter));
        }
        "--" => explorer::run(&app, &args.join(" "), active_filter, false, false)?,
        flag if flag.starts_with('-') && flag.len() > 1 => {
            return Err(unknown_option_err(&app));
        }
        _ => explorer::run(&app, &rest.join(" "), active_filter, false, false)?,
    }
    Ok(0)
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code as u8),
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("omayt · {}", terminal::clean(&e.to_string()));
            ExitCode::FAILURE
        }
    }
}
