//! A licence for each file: every icon and every mark says where it comes from and under which
//! licence, in its first line, and the text of that licence is kept beside the files.

use std::fs;
use std::path::{Path, PathBuf};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// A source, its licence (SPDX), the file that holds the text and what that text starts with.
const SOURCES: [(&str, &str, &str, &str); 6] = [
    (
        "kit",
        "AGPL-3.0-only",
        "LICENSE",
        "GNU AFFERO GENERAL PUBLIC LICENSE",
    ),
    (
        "keyline-icons",
        "MIT",
        "assets/licenses/keyline-icons.txt",
        "MIT License",
    ),
    ("lucide", "ISC", "assets/licenses/lucide.txt", "ISC License"),
    (
        "lucide-extended",
        "ISC",
        "assets/licenses/lucide-extended.txt",
        "ISC License",
    ),
    (
        "lobe-icons",
        "MIT",
        "assets/licenses/lobe-icons.txt",
        "MIT License",
    ),
    (
        "simple-icons",
        "CC0-1.0",
        "assets/licenses/simple-icons.txt",
        "# CC0 1.0 Universal",
    ),
];

fn files(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "svg") {
            found.push(path);
        }
    }
}

fn pictures() -> Vec<PathBuf> {
    let mut found = Vec::new();
    for folder in ["assets/icons", "assets/marks"] {
        files(&root().join(folder), &mut found);
    }
    found
}

/// What the first line of \`svg\` says: its source and its licence.
fn origin(svg: &str) -> Option<(&str, &str)> {
    let line = svg.lines().next()?.strip_prefix("<!-- ")?;
    let (source, rest) = line.split_once(" · ")?;
    let licence = rest.split([',', ' ']).next()?;
    Some((source, licence))
}

#[test]
fn every_file_says_its_source_and_its_licence() {
    let pictures = pictures();
    assert!(
        pictures.len() > 60,
        "the files were found: {}",
        pictures.len()
    );
    for path in pictures {
        let svg = fs::read_to_string(&path).unwrap();
        let (source, licence) =
            origin(&svg).unwrap_or_else(|| panic!("{}: no line of origin", path.display()));
        let known = SOURCES.iter().find(|(name, ..)| *name == source);
        let (_, spdx, ..) = known.unwrap_or_else(|| panic!("{}: `{source}`", path.display()));
        assert_eq!(*spdx, licence, "{}", path.display());
    }
}

#[test]
fn the_text_of_each_licence_is_kept_beside_the_files() {
    for (source, _, text, start) in SOURCES {
        let text = fs::read_to_string(root().join(text))
            .unwrap_or_else(|error| panic!("{source}: {error}"));
        assert!(text.trim_start().starts_with(start), "{source}: {start}");
    }
}

#[test]
fn a_mark_comes_from_the_makers_or_the_services_collection() {
    let mut found = Vec::new();
    files(&root().join("assets/marks"), &mut found);
    assert!(!found.is_empty());
    for path in found {
        let svg = fs::read_to_string(&path).unwrap();
        let (source, _) = origin(&svg).unwrap();
        assert!(
            ["lobe-icons", "simple-icons"].contains(&source),
            "{}: {source}",
            path.display()
        );
    }
}

#[test]
fn the_marks_say_they_belong_to_their_owners() {
    let notice = fs::read_to_string(root().join("assets/marks/NOTICE.md")).unwrap();
    assert!(notice.contains("belongs to its owner"));
    assert!(notice.contains("trademark"));
}
