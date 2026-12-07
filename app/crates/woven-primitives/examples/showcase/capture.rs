use std::path::{Path, PathBuf};

use woven_primitives::foundation::probe;
use woven_primitives::foundation::theme::ThemeMode;

use crate::story::Story;

#[derive(Clone, Debug, Default)]
pub struct Args {
    pub list_stories: Option<PathBuf>,
    pub story: Option<String>,
    pub theme: Option<ThemeMode>,
    pub capture: Option<PathBuf>,
}

impl Args {
    pub fn parse(mut args: impl Iterator<Item = String>) -> Self {
        let mut parsed = Args::default();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--list-stories" => parsed.list_stories = args.next().map(PathBuf::from),
                "--story" => parsed.story = args.next(),
                "--theme" => {
                    parsed.theme = match args.next().as_deref() {
                        Some("dark") => Some(ThemeMode::Dark),
                        Some("light") => Some(ThemeMode::Light),
                        _ => None,
                    }
                }
                "--capture" => parsed.capture = args.next().map(PathBuf::from),
                _ => {}
            }
        }
        parsed
    }
}

pub fn list_stories(stories: &[Story], out: &Path) -> std::io::Result<()> {
    let ids: Vec<&str> = stories.iter().map(|story| story.id).collect();
    std::fs::write(out, ids.join("\n") + "\n")
}

pub fn theme_name(mode: ThemeMode) -> &'static str {
    match mode {
        ThemeMode::Light => "light",
        ThemeMode::Dark => "dark",
    }
}

pub fn write_marks(dir: &Path, story: &str, mode: ThemeMode) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut tsv = String::from("id\tlabel\tx\ty\tw\th\n");
    for mark in probe::marks() {
        let b = mark.bounds;
        let (x, y, w, h): (f32, f32, f32, f32) = (
            b.origin.x.into(),
            b.origin.y.into(),
            b.size.width.into(),
            b.size.height.into(),
        );
        tsv += &[
            mark.id.to_string(),
            mark.label.to_string(),
            x.to_string(),
            y.to_string(),
            w.to_string(),
            h.to_string(),
        ]
        .join("\t");
        tsv.push('\n');
    }
    let name = [story, theme_name(mode), "marks", "tsv"].join(".");
    std::fs::write(dir.join(name), tsv)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages;

    fn args(list: &[&str]) -> Args {
        Args::parse(list.iter().map(|arg| arg.to_string()))
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join(["woven-showcase", name, &std::process::id().to_string()].join("-"));
        std::fs::create_dir_all(&dir).ok();
        dir
    }

    #[test]
    fn capture_arguments_parse_story_theme_and_directory() {
        let parsed = args(&[
            "--story",
            "dialog",
            "--theme",
            "dark",
            "--capture",
            "/tmp/shots",
        ]);
        assert_eq!(parsed.story.as_deref(), Some("dialog"));
        assert_eq!(parsed.theme, Some(ThemeMode::Dark));
        assert_eq!(parsed.capture, Some(PathBuf::from("/tmp/shots")));
        assert_eq!(parsed.list_stories, None);
    }

    #[test]
    fn unknown_flags_and_themes_are_ignored() {
        let parsed = args(&["--verbose", "--theme", "sepia", "--list-stories", "ids.txt"]);
        assert_eq!(parsed.theme, None);
        assert_eq!(parsed.list_stories, Some(PathBuf::from("ids.txt")));
        assert_eq!(args(&["--theme", "light"]).theme, Some(ThemeMode::Light));
    }

    #[test]
    fn list_stories_writes_every_id_on_its_own_line() {
        let stories = pages::all();
        let out = scratch("list").join("ids.txt");
        list_stories(&stories, &out).expect("the list was written");
        let written = std::fs::read_to_string(&out).expect("the list reads back");
        let ids: Vec<&str> = written.lines().collect();
        assert_eq!(ids.len(), stories.len());
        assert!(ids.contains(&"focus-lab"));
        assert!(written.ends_with('\n'));
        let unique: std::collections::BTreeSet<&str> = ids.iter().copied().collect();
        assert_eq!(unique.len(), ids.len(), "story ids are unique");
    }

    #[test]
    fn marks_land_in_a_story_and_theme_named_tsv() {
        let dir = scratch("marks");
        write_marks(&dir, "dialog", ThemeMode::Dark).expect("marks were written");
        let tsv = std::fs::read_to_string(dir.join("dialog.dark.marks.tsv")).expect("tsv exists");
        assert!(tsv.starts_with("id\tlabel\tx\ty\tw\th\n"));
    }
}
