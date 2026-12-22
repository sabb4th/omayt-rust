//! Optional cross-language checks. Both renderers read the same isolated fixture.
use crate::{
    config::{unique, App},
    terminal::{clean, Theme},
};
use std::{env, fs, path::PathBuf, process::Command};

// The 1.8 UI deliberately differs in its headings, resume item and controls.
// Compare only the shared menu artwork and choices, and the spectrum glyphs
// (adjacent bars in Rust can now share one ANSI color sequence).
fn comparable(scenario: &str, frame: &str) -> String {
    if scenario == "music" {
        return frame
            .lines()
            .skip(7)
            .take(22)
            .map(|s| clean(s).trim_end().to_owned())
            .collect::<Vec<_>>()
            .join("\n");
    }
    frame
        .lines()
        .filter(|line| {
            let text = clean(line);
            text.contains(['╗', '║', '╝'])
                || (text.trim_start().starts_with('│')
                    && text.contains('[')
                    && !text.contains("[2]"))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub struct Oracle {
    home: PathBuf,
    pub app: App,
}

impl Oracle {
    pub fn new(lang: &'static str) -> Self {
        let home = env::temp_dir().join(format!("omayt-oracle-{}", unique()));
        fs::create_dir(&home).unwrap();
        let current = home.join(".local/state/omarchy/current");
        fs::create_dir_all(current.join("theme")).unwrap();
        fs::write(current.join("theme.name"), "eva01").unwrap();
        fs::write(
            current.join("theme/colors.toml"),
            r##"cyan = "#998bec"
blue = "#7979d8"
accent = "#7979d8"
magenta = "#b468b5"
red = "#da433c"
yellow = "#ff6a6b"
"##,
        )
        .unwrap();
        let mut app = App::new();
        app.theme = Theme::load(&current);
        app.lang = lang;
        app.config = home.join(".config/omayt");
        app.cache = home.join(".cache/omayt");
        app.downloads = home.join("Videos/omayt");
        app.init().unwrap();
        Self { home, app }
    }

    pub fn compare(&self, scenario: &str, frames: &[String]) {
        let script = env::var_os("OMAYT_PYTHON_ORACLE").unwrap_or_else(|| "../omayt/omayt".into());
        let output = Command::new("python3")
            .args(["-B", "tests/oracle.py"])
            .arg(script)
            .arg(scenario)
            .env_clear()
            .env("PATH", env::var_os("PATH").unwrap())
            .env("HOME", &self.home)
            .env("OMAYT_LANG", self.app.lang)
            .env("LANG", "C.UTF-8")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        let reference: Vec<_> = stdout.split_terminator('\0').collect();
        assert_eq!(reference.len(), frames.len());
        for (n, (expected, actual)) in reference.iter().zip(frames).enumerate() {
            let expected = comparable(scenario, expected);
            let actual = comparable(scenario, actual);
            assert!(!expected.is_empty());
            if expected != actual {
                let line = expected
                    .lines()
                    .zip(actual.lines())
                    .take_while(|(l, r)| l == r)
                    .count();
                assert_eq!(
                    actual.lines().nth(line),
                    expected.lines().nth(line),
                    "{scenario} frame {n} line {line}"
                );
                panic!("{scenario} frame {n} differs in line endings");
            }
        }
    }
}

impl Drop for Oracle {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.home);
    }
}
