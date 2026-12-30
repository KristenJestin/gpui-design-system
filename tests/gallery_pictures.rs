//! The pictures of the examples that the CI takes (`tools/gallery-pictures.sh`). What is held
//! here is which pictures are asked, what draws none and that a failure to start is one. That a
//! picture is whole and that a gesture opened something is checked by the script as it takes it,
//! in a compositor that only the CI has. Nothing here opens a window: the compositor and the
//! examples of the last test are stand-ins.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

struct Shot {
    name: String,
    example: String,
    height: u32,
    arguments: Vec<String>,
    gestures: Vec<String>,
    held: String,
}

fn shots() -> Vec<Shot> {
    let output = Command::new(root().join("tools/gallery-pictures.sh"))
        .arg("--list")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let words = |field: &str| field.split_whitespace().map(str::to_owned).collect();
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| {
            let fields: Vec<&str> = line.split('|').collect();
            let [name, example, screen, arguments, gestures, held] = fields[..] else {
                panic!("a shot has six fields: {line}");
            };
            Shot {
                name: name.to_owned(),
                example: example.to_owned(),
                height: screen.split_once('x').unwrap().1.parse().unwrap(),
                arguments: words(arguments),
                gestures: words(gestures),
                held: held.to_owned(),
            }
        })
        .collect()
}

#[test]
fn the_gallery_is_drawn_whole_in_both_themes() {
    let shots = shots();
    for (name, light) in [
        ("gallery-dark", false),
        ("gallery-light", true),
        ("components-dark", false),
        ("components-light", true),
    ] {
        let shot = shots.iter().find(|shot| shot.name == name).expect(name);
        assert_eq!(shot.arguments.contains(&"--light".into()), light, "{name}");
        assert!(shot.held.starts_with("whole:"), "{name}: {}", shot.held);
        // Taller than the windows the examples ask for.
        assert!(shot.height > 1000, "{name}");
    }
}

#[test]
fn what_opens_by_a_gesture_is_drawn_open() {
    let shots = shots();
    let opened = [
        "gallery-drawer",
        "gallery-popover",
        "gallery-chip-menu",
        "gallery-select",
        "gallery-pointed-list",
        "gallery-asked-name",
        "gallery-split-popover",
        "gallery-split-menu",
        "gallery-custom-colour",
        "gallery-colour-row",
        "gallery-short-list",
        "components-dialog",
        "components-confirm",
        "components-question",
        "components-question-1",
        "components-question-2",
        "components-question-5",
        "components-question-20",
        "components-drawer",
        "components-menu",
        "components-subpage",
        "components-toasts-off-a-bar",
        "list-parts-open",
        "code-editor-focused",
        "code-editor-given",
        "code-editor-gone-to",
    ];
    for theme in ["dark", "light"] {
        for opened in opened {
            // The theme comes after the example's name.
            let example = ["gallery", "components", "list-parts", "code-editor"]
                .into_iter()
                .find(|example| opened.starts_with(example))
                .unwrap();
            let name = format!("{example}-{theme}{}", &opened[example.len()..]);
            let shot = shots.iter().find(|shot| shot.name == name).expect(&name);
            assert_eq!(shot.held, format!("opens:{example}-{theme}"), "{name}");
            let closed = shots.iter().find(|s| s.name == shot.held[6..]).unwrap();
            assert_eq!(closed.height, shot.height, "{name}: compared as they are");
            assert!(
                !shot.gestures.is_empty() || shot.arguments.iter().any(|a| a != "--light"),
                "{name}: nothing asks for it to open"
            );
            // Each gesture names an element the example or the kit still has.
            let source = fs::read_to_string(root().join(format!("examples/{}.rs", shot.example)));
            let source = source.unwrap();
            for gesture in &shot.gestures {
                let id = gesture.split_once(':').expect("<gesture>:<id>").1;
                let base = id.match_indices('-').map(|(at, _)| &id[..at]).chain([id]);
                assert!(
                    base.into_iter()
                        .any(|base| source.contains(&format!("\"{base}\""))),
                    "{name}: no element {id}"
                );
            }
        }
    }
}

/// Whether `tools/drawn.sh` sees a change of what is drawn once `file` is written.
fn drawn(file: &str) -> String {
    let repo = tempfile::tempdir().unwrap();
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .current_dir(repo.path())
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test")
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}: {output:?}");
    };
    git(&["init", "--quiet"]);
    git(&["commit", "--quiet", "--allow-empty", "-m", "base"]);
    let path = repo.path().join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "changed").unwrap();
    git(&["add", "--all"]);
    git(&["commit", "--quiet", "-m", "change"]);
    let output = Command::new(root().join("tools/drawn.sh"))
        .current_dir(repo.path())
        .args(["HEAD^", "HEAD"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

#[test]
fn a_change_of_documents_draws_nothing() {
    for document in ["README.md", "docs/releases.md", "LICENSE", "tests/menus.rs"] {
        assert_eq!(drawn(document), "drawn=false", "{document}");
    }
    for source in ["src/menu.rs", "examples/gallery.rs", "Cargo.lock"] {
        assert_eq!(drawn(source), "drawn=true", "{source}");
    }
}

fn stand_in(folder: &Path, name: &str, body: &str) -> PathBuf {
    let path = folder.join(name);
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[test]
fn an_example_that_does_not_start_fails_the_run() {
    let folder = tempfile::tempdir().unwrap();
    let bin = folder.path();
    stand_in(
        bin,
        "sway",
        r#"touch "$XDG_RUNTIME_DIR/wayland-1" "$XDG_RUNTIME_DIR/sway-ipc.1.sock"; exec sleep 30"#,
    );
    stand_in(bin, "swaymsg", "exit 0");
    stand_in(
        bin,
        "grim",
        r#"for last; do :; done; printf 'P6\n1 1\n255\n000' > "$last""#,
    );
    stand_in(bin, "gallery", "echo 'no display' >&2; exit 1");
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let output = Command::new(root().join("tools/gallery-pictures.sh"))
        .args([bin, &bin.join("pictures")])
        .env("PATH", path)
        .env("CI", "true")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(said.contains("ended before its picture"), "{said}");
    assert!(said.contains("no display"), "what it said is told: {said}");
}

#[test]
fn the_sheet_of_the_icons_and_the_marks_is_drawn_whole_in_both_shades() {
    let shots = shots();
    for (name, light) in [("icons-dark", false), ("icons-light", true)] {
        let shot = shots.iter().find(|shot| shot.name == name).expect(name);
        assert_eq!(shot.example, "icons", "{name}");
        assert_eq!(shot.arguments.contains(&"--light".into()), light, "{name}");
        assert!(shot.held.starts_with("whole:"), "{name}: {}", shot.held);
    }
}
