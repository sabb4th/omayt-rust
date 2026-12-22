use super::*;
use crate::oracle::Oracle;
use std::fs;

#[test]
#[ignore = "requires Python omayt, see tests/oracle.py"]
fn logo_and_shared_choices_match_python() {
    for lang in ["pt", "fr", "en"] {
        let oracle = Oracle::new(lang);
        let app = &oracle.app;
        fs::write(
            app.config.join("search_history.json"),
            r#"["jazz","日本語","canção"]"#,
        )
        .unwrap();
        fs::write(
            app.config.join("watch_history.json"),
            r#"[{"id":"12345678901"},{"id":"22222222222"}]"#,
        )
        .unwrap();
        fs::write(
            app.cache.join("last_list.json"),
            r#"[{"id":"12345678901"}]"#,
        )
        .unwrap();
        fs::write(
            app.cache.join("state.json"),
            r#"{"query":"música instrumental"}"#,
        )
        .unwrap();
        let intro = intro::Intro::new(&app.theme);
        let menu = home::Home::load(app);
        let mut frames = Vec::new();
        let steps = (0..16).map(|i| ((100, 28), i as f64 * FRAME_PERIOD.as_secs_f64()));
        let layouts = [((100, 32), 0.0), ((120, 36), 1.625), ((80, 24), 3.25)];
        for (dims, phase) in layouts.into_iter().chain(steps) {
            for selected in 0..8 {
                let mut lines = intro.render(phase, dims.0, dims.1);
                lines.extend(menu.render(app, dims, selected));
                frames.push(card::frame(&lines, dims));
            }
        }
        oracle.compare("menu", &frames);
    }
}
