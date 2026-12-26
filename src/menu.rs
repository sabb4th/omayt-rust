//! The alternate screen stays open while switching between menu dialogs. Leave
//! it before launching fzf or the player, then continue at the same logo phase.
use crate::config::{load, App};
use crate::json::Value;
use crate::terminal::{installed, pause, Screen};
use crate::{explorer, library, media, player, youtube};
pub(crate) use card::{centered, Card};
use std::io::{self, IsTerminal};
use std::time::{Duration, Instant};

mod card;
mod dialogs;
mod downloads;
mod home;
mod intro;
#[cfg(test)]
mod oracle;
mod settings;

pub use dialogs::choose_filter;

const FRAME_PERIOD: Duration = Duration::from_millis(65);
const MODAL_PERIOD: Duration = Duration::from_millis(150);

enum Action {
    Search {
        query: String,
        filter: usize,
        music: bool,
    },
    Resume,
    History,
    Link(String, usize),
    Library,
    Local(Value, bool),
    Quit,
}

fn modal(
    screen: &mut Screen,
    render: impl Fn((usize, usize)) -> Vec<String>,
) -> io::Result<String> {
    let mut previous = None;
    loop {
        let dims = screen.size();
        if previous != Some(dims) {
            card::show(&render(dims), dims)?;
            previous = Some(dims);
        }
        let key = screen.key_timeout(MODAL_PERIOD)?;
        if !key.is_empty() {
            return Ok(key);
        }
    }
}

fn choose(
    app: &mut App,
    screen: &mut Screen,
    selected: &mut usize,
    started: Instant,
) -> io::Result<Action> {
    let mut intro = intro::Intro::new(&app.theme);
    let mut home = home::Home::load(app);
    let mut body = Vec::new();
    let mut previous = None;
    loop {
        let dims = screen.size();
        let count = home.len();
        *selected = (*selected).min(count - 1);
        let changed = previous != Some((dims, *selected));
        if changed {
            body = home.render(app, dims, *selected);
            previous = Some((dims, *selected));
        }
        if changed || intro::animated(dims.0, dims.1) {
            let mut lines = intro.render(started.elapsed().as_secs_f64(), dims.0, dims.1);
            lines.extend_from_slice(&body);
            card::show(&lines, dims)?;
        }
        let key = screen.key_timeout(FRAME_PERIOD)?;
        let choice = match key.as_str() {
            "q" | "Q" | "\x1b" | "\x03" | "0" => return Ok(Action::Quit),
            "\x1b[A" | "k" | "K" => {
                *selected = (*selected + count - 1) % count;
                continue;
            }
            "\x1b[B" | "j" | "J" | "\t" => {
                *selected = (*selected + 1) % count;
                continue;
            }
            "g" | "\x1b[H" => {
                *selected = 0;
                continue;
            }
            "G" | "\x1b[F" => {
                *selected = count - 1;
                continue;
            }
            "\r" | "\n" => *selected,
            "/" => 0,
            key if matches!(key.as_bytes(), [b'1'..=b'7']) => {
                *selected = (key.as_bytes()[0] - b'1') as usize;
                *selected
            }
            _ => continue,
        };
        let action = match choice {
            0 | 3 => dialogs::search(app, screen, choice == 3)?,
            1 => Some(Action::Resume),
            2 => Some(Action::History),
            4 => dialogs::link(app, screen)?,
            5 if installed("fzf") && !media::files(app)?.is_empty() => Some(Action::Library),
            5 => downloads::browse(app, screen)?,
            6 => {
                settings::run(app, screen)?;
                intro = intro::Intro::new(&app.theme);
                None
            }
            _ => Some(Action::Quit),
        };
        if let Some(action) = action {
            return Ok(action);
        }
        home = home::Home::load(app);
        previous = None;
    }
}

fn play_link(app: &App, raw: &str, mode: usize) -> io::Result<()> {
    let id = youtube::extract_id(raw).unwrap_or("");
    let url = if id.is_empty() {
        raw.to_string()
    } else {
        youtube::watch_url(id)
    };
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err(io::Error::other("URL"));
    }
    if mode == 2 {
        return media::download(app, &url).map(|_| ());
    }
    let mut video = load(&app.cache.join("videos_db.json"))[id].clone();
    if !id.is_empty() && video == Value::Null {
        video = load(&app.config.join("watch_history.json"))
            .list()
            .iter()
            .find(|v| v["id"].text() == id)
            .cloned()
            .unwrap_or_default();
    }
    video.set("url", url);
    video.set("id", id);
    if video["title"].text().is_empty() {
        video.set(
            "title",
            if id.is_empty() {
                raw.to_owned()
            } else {
                format!("YouTube ({id})")
            },
        );
        video.set("channel", "YouTube");
    }
    player::remote(app, &video, mode == 1, None)
}

pub fn run(app: &mut App) -> io::Result<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return explorer::run(app, "", 0, false, false);
    }
    let started = Instant::now();
    let mut selected = 0;
    loop {
        let action = {
            let Ok(mut screen) = Screen::open() else {
                return explorer::run(app, "", 0, false, false);
            };
            choose(app, &mut screen, &mut selected, started)?
        };
        let result = match action {
            Action::Search {
                query,
                filter,
                music,
            } => explorer::from_menu(app, &query, filter, false, music),
            Action::Resume => explorer::from_menu(app, "", 0, false, false),
            Action::History => explorer::from_menu(app, "", 0, true, false),
            Action::Link(url, mode) => play_link(app, &url, mode),
            Action::Library => library::from_menu(app),
            Action::Local(item, audio) => {
                player::local(app, &[item], 0, if audio { "alt-a" } else { "enter" })
            }
            Action::Quit => return Ok(()),
        };
        if let Err(e) = result {
            app.message(&e.to_string());
            pause();
        }
    }
}
