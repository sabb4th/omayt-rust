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
use youtube::{filter_index, PAGE};

fn run() -> io::Result<i32> {
    let mut app = App::new();
    let args: Vec<_> = env::args().skip(1).collect();
    let mut rest = args.as_slice();
    while let Some(first) = rest.first() {
        let raw = match first.as_str() {
            "--lang" | "-L" => {
                rest = &rest[1..];
                rest.first().map(String::as_str).unwrap_or("")
            }
            _ if first.starts_with("--lang=") => &first[7..],
            _ => break,
        };
        app.lang = language(raw).ok_or_else(|| io::Error::other("--lang en|fr|pt"))?;
        app.lang_source = "cli";
        rest = &rest[1..];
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
    match command {
        "-m" | "--menu" => menu::run(&mut app)?,
        "-H" | "--history" => explorer::run(&app, "", 0, true, false)?,
        "-t" | "--no-menu" => explorer::run(&app, &args.join(" "), 0, false, false)?,
        "-b" | "--library" | "--downloads" => library::run(&app)?,
        "-F" | "--filter" => explorer::run(&app, &tail.join(" "), filter_index(arg), false, false)?,
        "--internal-prefetch" => preview::prefetch(&app, args),
        "--internal-library-preview" => library::show(&app, arg),
        "--internal-preview" => {
            let (history, args) = match args.split_first() {
                Some((flag, rest)) if flag == "--history" => (true, rest),
                _ => (false, args),
            };
            let (filter, args) = match args {
                [flag, name, rest @ ..] if flag == "--filter" => (Some(filter_index(name)), rest),
                _ => (None, args),
            };
            if let Some((id, query)) = args.split_first() {
                preview::video(&app, id, &query.join(" "), filter, history);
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
                (filter_index(&tail[0]), tail[1..].join(" "))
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
        "--" => explorer::run(&app, &args.join(" "), 0, false, false)?,
        flag if flag.starts_with("--") => {
            return Err(io::Error::other(app.tr(
                "Unknown option. See omayt --help.",
                "Option inconnue. Voir omayt --help.",
                "Opção desconhecida. Consulte omayt --help.",
            )))
        }
        _ => explorer::run(&app, &rest.join(" "), 0, false, false)?,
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
