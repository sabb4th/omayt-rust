use super::*;
use crate::oracle::Oracle;
use crate::terminal::RESET;
use std::fs;

#[test]
#[ignore = "requires Python omayt, see tests/oracle.py"]
fn main_menu_matches_python_frames() {
    for lang in ["pt", "fr", "en"] {
        let oracle = Oracle::new(lang);
        let app = &oracle.app;
        fs::write(
            app.config.join("search_history.json"),
            r#"["jazz","日本語","canção"]"#,
        )
        .unwrap();
        fs::write(app.config.join("watch_history.json"), "[{},{}]").unwrap();
        fs::write(app.cache.join("last_list.json"), "[{}]").unwrap();
        fs::write(
            app.cache.join("state.json"),
            r#"{"query":"música instrumental"}"#,
        )
        .unwrap();
        let intro = intro::Intro::new(&app.theme);
        let menu = home::Home::load(app);
        // Remove only the new Rust badge and restore the original centering.
        let badge = format!(
            "{} Rust v{}{RESET}  {}│{RESET}  ",
            app.theme.bold_fg("orange"),
            env!("CARGO_PKG_VERSION"),
            app.theme.fg("muted")
        );
        let mut frames = Vec::new();
        let steps = (0..16).map(|i| ((100, 28), i as f64 * FRAME_PERIOD.as_secs_f64()));
        let layouts = [((100, 32), 0.0), ((120, 36), 1.625), ((80, 24), 3.25)];
        for (dims, phase) in layouts.into_iter().chain(steps) {
            for selected in 0..8 {
                let mut lines = intro.render(phase, dims.0, dims.1);
                let mut body = menu.render(app, dims, selected);
                assert!(body[0].contains(&badge));
                body[0] = centered(&body[0].trim_start().replacen(&badge, "", 1), dims.0);
                lines.extend(body);
                frames.push(card::frame(&lines, dims));
            }
        }
        oracle.compare("menu", &frames);
    }
}
