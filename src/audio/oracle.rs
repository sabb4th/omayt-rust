use super::*;
use crate::oracle::Oracle;
use std::f64::consts::TAU;

#[test]
#[ignore = "requires Python omayt, see tests/oracle.py"]
fn spectrum_motion_and_frames_match_python() {
    for lang in ["pt", "fr", "en"] {
        compare_playback(lang);
    }
}

fn compare_playback(lang: &'static str) {
    let oracle = Oracle::new(lang);
    let app = &oracle.app;
    let item = obj!("title" => "Teste", "channel" => "Canal", "duration" => "02:45");
    let track = Track::new(app, &item, Some((2, 3)));
    let layout = Layout::new(app, &track, (180, 32));
    let samples = std::array::from_fn(|i| {
        [
            (TAU * 12.0 * i as f64 / 512.0).sin() * 0.95,
            (TAU * 102.0 * i as f64 / 512.0).sin() * 0.5,
        ]
    });
    let mut visualizer = Visualizer::new();
    let mut state = State {
        time: 57.25,
        duration: 165.,
        volume: 100,
        ..State::default()
    };
    let mut frames = Vec::new();
    for step in 0..12 {
        let style = [Style::Classic, Style::Stereo, Style::Center][step % 3];
        let now = 42.125 + step as f64 * 0.025;
        let input = (step < 6).then_some(&samples);
        state.paused = step >= 9;
        let bars = visualizer.update(layout.count, input, &state, now, Duration::from_millis(25));
        frames.push(layout.render(app, &track, &state, style, bars));
    }
    oracle.compare("music", &frames);
}
