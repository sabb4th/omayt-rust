use super::card::{shortcuts, Card};
use super::home::count;
use super::modal;
use crate::config::{load, save, App};
use crate::json::Value;
use crate::terminal::{clip, installed, visible_len, Screen, RESET};
use crate::{library, media};
use std::{fs, io, path::Path};

fn cache_stats(app: &App) -> (usize, u64) {
    ["thumbs_hd", "library_covers"]
        .iter()
        .filter_map(|sub| fs::read_dir(app.cache.join(sub)).ok())
        .flatten()
        .flatten()
        .filter_map(|entry| entry.metadata().ok())
        .filter(|m| m.is_file())
        .fold((0, 0), |(n, total), m| (n + 1, total + m.len()))
}

fn language_name(app: &App, lang: &str) -> &'static str {
    match lang {
        "pt" => app.tr(
            "Portuguese (Brazil)",
            "Portugais (Brésil)",
            "Português (Brasil)",
        ),
        "fr" => app.tr("French", "Français", "Francês"),
        _ => "English",
    }
}

fn language_rows(app: &App, card: &mut Card<'_>) {
    let t = &app.theme;
    let accent = t.bold_fg("accent");
    let fg = t.bold_fg("bright_foreground");
    let muted = t.fg("muted");
    let yellow = t.bold_fg("yellow");
    let green = t.bold_fg("green");
    let source = match app.lang_source {
        "env" => app.tr(
            "forced by OMAYT_LANG",
            "forcé par OMAYT_LANG",
            "forçado por OMAYT_LANG",
        ),
        "cli" => app.tr("from --lang", "via --lang", "via --lang"),
        "settings" => app.tr("saved here", "enregistré ici", "salvo aqui"),
        "omarchy" => app.tr("from Omarchy", "d'après Omarchy", "do Omarchy"),
        "locale" => app.tr(
            "from the system locale",
            "d'après la locale système",
            "da locale do sistema",
        ),
        _ => app.tr("default", "par défaut", "padrão"),
    };
    let label = app.tr(
        "Interface Language:",
        "Langue de l’interface :",
        "Idioma da interface:",
    );
    let heading = |label: &str| {
        format!(
            "{accent}{} {label}{RESET} {fg}{}{RESET}",
            t.icons.language,
            language_name(app, app.lang)
        )
    };
    let mut line = format!("{} {muted}({}, {source}){RESET}", heading(label), app.lang);
    if visible_len(&line) > card.inner {
        line = heading(label);
    }
    if visible_len(&line) > card.inner {
        line = heading(app.tr("Language:", "Langue :", "Idioma:"));
    }
    card.line(&line);
    let [en, pt, fr] = [("e", "en"), ("p", "pt"), ("r", "fr")].map(|(key, lang)| {
        let title = language_name(app, lang);
        if app.lang == lang {
            format!("{yellow}[{key}]{RESET} {green}✓{RESET} {fg}{title}{RESET}")
        } else {
            format!("{yellow}[{key}]{RESET} {muted}○ {title}{RESET}")
        }
    });
    let toggle = app.tr("toggle", "basculer", "alternar");
    let toggle = format!("{yellow}[l]{RESET} {muted}{toggle}{RESET}");
    let all = format!("  {en}  {pt}  {fr}  {toggle}");
    if visible_len(&all) <= card.inner {
        card.line(&all);
    } else {
        card.line(&format!("  {en}   {pt}"));
        card.line(&format!("  {fr}   {toggle}"));
    }
    if app.lang_source == "env" {
        let warning = app.tr(
            "OMAYT_LANG has priority over saved settings",
            "OMAYT_LANG a la priorité sur le réglage enregistré",
            "OMAYT_LANG tem prioridade sobre o ajuste salvo",
        );
        card.line(&format!("  {}⚠ {warning}{RESET}", t.bold_fg("red")));
    }
}

fn render(app: &App, cols: usize, feedback: &str) -> Vec<String> {
    let t = &app.theme;
    let accent = t.bold_fg("accent");
    let fg = t.bold_fg("bright_foreground");
    let muted = t.fg("muted");
    let txt = t.fg("light_foreground");
    let green = t.bold_fg("green");
    let red = t.bold_fg("red");
    let mut card = Card::new(t, cols, 56, 78, "orange");
    let w = card.inner;
    let title = app.tr(
        "Settings & Diagnostics",
        "Paramètres & diagnostics",
        "Ajustes & diagnóstico",
    );
    card.title(
        &format!("{} {title}", t.icons.settings),
        concat!("omayt v", env!("CARGO_PKG_VERSION")),
    );
    let icons = app.tr("Icons", "Icônes", "Ícones");
    let yellow = t.bold_fg("yellow");
    let mut style = format!(
        "{yellow}[i]{RESET} {accent}{icons}{RESET}  {fg}{}{RESET}",
        t.icons.name
    );
    let hint = format!(
        "  {}  {}  {}   {muted}→ {}{RESET}",
        t.icons.search,
        t.icons.music,
        t.icons.downloads,
        t.icons.next().name
    );
    if visible_len(&style) + visible_len(&hint) <= w {
        style.push_str(&hint);
    } else if visible_len(&style) > w {
        style = format!("{yellow}[i]{RESET} {fg}{}{RESET}", t.icons.name);
    }
    card.line(&style);
    card.divider();
    let deps = app.tr(
        "System Dependencies:",
        "Dépendances système :",
        "Dependências do sistema:",
    );
    card.line(&format!("{accent}{deps}{RESET}"));
    let checks = [
        (installed("fzf"), "fzf"),
        (installed("yt-dlp"), "yt-dlp"),
        (installed("mpv"), "mpv"),
        (installed("ffmpeg"), "ffmpeg"),
        (Path::new("/usr/lib/libsixel.so.1").is_file(), "libsixel"),
        (installed("wl-copy"), "wl-copy"),
        (installed("parec") || installed("pw-record"), "PipeWire"),
    ];
    for group in checks.chunks(4) {
        let row = group
            .iter()
            .map(|&(ok, name)| {
                if ok {
                    format!("{green}✓{RESET} {txt}{name}{RESET}")
                } else {
                    format!("{red}✗{RESET} {muted}{name}{RESET}")
                }
            })
            .collect::<Vec<_>>()
            .join("   ");
        card.line(&format!("  {row}"));
    }
    card.divider();
    let active = app.tr(
        "Active Omarchy Theme:",
        "Thème Omarchy actif :",
        "Tema Omarchy ativo:",
    );
    card.line(&format!("{accent}{active}{RESET} {fg}{}{RESET}", t.name));
    let swatches = [
        "accent", "cyan", "blue", "green", "yellow", "magenta", "red",
    ]
    .map(|key| format!("{}██{RESET} {muted}{}{RESET}", t.bold_fg(key), &key[..3]));
    card.line(&format!(
        "  {}",
        swatches.join(if w >= 58 { "  " } else { " " })
    ));
    card.divider();
    language_rows(app, &mut card);
    card.divider();
    let storage = app.tr("Local Storage:", "Stockage local :", "Armazenamento local:");
    card.line(&format!("{accent}{storage}{RESET}"));
    let (files, size) = cache_stats(app);
    let cache = app.tr("HD Cache :", "Cache HD :", "Cache HD :");
    let files = count(files, app.tr("file", "fichier", "arquivo"));
    card.line(&format!(
        "  {}{} {cache}{RESET} {txt}{files} ({}){RESET}",
        t.bold_fg("cyan"),
        t.icons.image,
        library::bytes(size)
    ));
    let watch = count(
        load(&app.config.join("watch_history.json")).list().len(),
        app.tr("video", "vidéo", "vídeo"),
    );
    let searches = load(&app.config.join("search_history.json")).list().len();
    let word = if searches == 1 {
        app.tr("search", "recherche", "busca")
    } else {
        app.tr("searches", "recherches", "buscas")
    };
    let downloads = count(
        media::files(app).unwrap_or_default().len(),
        app.tr("download", "téléchargement", "download"),
    );
    let history = app.tr("History  :", "Historique :", "Histórico :");
    let label = format!("  {yellow}{} {history}{RESET} ", t.icons.history);
    let summary = clip(
        &format!("{watch} • {searches} {word} • {downloads}"),
        w.saturating_sub(visible_len(&label)),
    );
    card.line(&format!("{label}{txt}{summary}{RESET}"));
    if !feedback.is_empty() {
        card.divider();
        card.line(&format!(
            " {green}✓{RESET} {fg}{}{RESET}",
            clip(feedback, w.saturating_sub(4))
        ));
    }
    card.divider();
    let keys = [
        (
            "yellow",
            "[f]",
            app.tr(
                "Fix VA-API/403",
                "Corriger VA-API/403",
                "Corrigir VA-API/403",
            ),
        ),
        (
            "yellow",
            "[c]",
            app.tr("Clear Cache", "Vider le cache", "Limpar cache"),
        ),
        (
            "yellow",
            "[h]",
            app.tr("Clear Searches", "Effacer les recherches", "Limpar buscas"),
        ),
        (
            "red",
            app.tr("[q/Esc]", "[q/Échap]", "[q/Esc]"),
            app.tr("Back", "Retour", "Voltar"),
        ),
    ];
    let actions = shortcuts(t, &keys, "  ");
    if visible_len(&actions) < w {
        card.line(&format!(" {actions}"));
    } else {
        for pair in keys.chunks(2) {
            card.line(&format!(" {}", shortcuts(t, pair, "  ")));
        }
    }
    card.finish()
}

pub(super) fn run(app: &mut App, screen: &mut Screen) -> io::Result<()> {
    let mut feedback = String::new();
    loop {
        let key = modal(screen, |(cols, _)| render(app, cols, &feedback))?.to_ascii_lowercase();
        feedback = match key.as_str() {
            "q" | "\x03" | "\x1b" | "\r" | "\n" => return Ok(()),
            "i" => {
                app.toggle_icons()?;
                String::new()
            }
            "f" => {
                app.fix()?;
                app.tr(
                    "Anti-403 and VA-API optimizations applied to yt-dlp and mpv!",
                    "Optimisations Anti-403 et VA-API appliquées à yt-dlp et mpv !",
                    "Otimizações Anti-403 e VA-API aplicadas ao yt-dlp e ao mpv!",
                )
                .into()
            }
            "c" => {
                let (before, _) = cache_stats(app);
                app.clear_cache()?;
                let removed = before.saturating_sub(cache_stats(app).0);
                app.tr(
                    &format!("Cache cleared: {removed} thumbnail files removed."),
                    &format!("Cache vidé : {removed} fichiers de vignettes supprimés."),
                    &format!("Cache limpo: {removed} arquivos de miniaturas removidos."),
                )
                .to_owned()
            }
            "h" => {
                save(
                    &app.config.join("search_history.json"),
                    &Value::Array(vec![]),
                )?;
                app.tr(
                    "Recent search history cleared.",
                    "Historique des recherches récentes effacé.",
                    "Histórico de buscas recentes limpo.",
                )
                .into()
            }
            "e" | "r" | "p" | "l" => {
                let lang = match key.as_str() {
                    "e" => "en",
                    "r" => "fr",
                    "p" => "pt",
                    _ => match app.lang {
                        "en" => "pt",
                        "pt" => "fr",
                        _ => "en",
                    },
                };
                app.set_language(lang)?;
                let label = language_name(app, lang);
                let env = app.lang;
                if app.lang_source == "env" {
                    app.tr(
                        &format!("{label} saved, but OMAYT_LANG={env} has priority."),
                        &format!("{label} enregistré, mais OMAYT_LANG={env} a la priorité."),
                        &format!("{label} salvo, mas OMAYT_LANG={env} tem prioridade."),
                    )
                    .to_owned()
                } else {
                    app.tr(
                        &format!("Language switched to {label}."),
                        &format!("Langue changée en {label}."),
                        &format!("Idioma alterado para {label}."),
                    )
                    .to_owned()
                }
            }
            _ => continue,
        };
    }
}
