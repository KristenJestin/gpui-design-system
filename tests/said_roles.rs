//! A label reaches an accessibility client only on an element that has a role: GPUI makes no node
//! for one that has none, and drops the label with it. No test sees a label that is dropped, so a
//! scan holds it: an `.aria_label(` is on an element whose own chain sets its role. In the kit
//! the two are set together, by `named` or `says`.

use std::fs;
use std::path::{Path, PathBuf};

/// The lines that label an element with no role, numbered from 1.
///
/// An element's chain is the calls at the nesting its label is at, back to where the expression
/// starts and on to where it ends: a role given to a child or a parent is not the element's.
fn labels_without_a_role(source: &str) -> Vec<usize> {
    let code: String = source
        .lines()
        .map(|line| match line.trim_start().starts_with("//") {
            true => "\n".to_owned(),
            false => format!("{line}\n"),
        })
        .collect();
    code.match_indices(".aria_label(")
        .filter(|(at, _)| !chain(&code, *at).contains(".role("))
        .map(|(at, _)| code[..at].lines().count().max(1))
        .collect()
}

/// The calls of the chain around `at`, what is between their parentheses left out.
fn chain(code: &str, at: usize) -> String {
    let ends = |c: char, depth: i32| depth == 0 && matches!(c, ';' | ',' | '{' | '}' | '=');
    let mut before = Vec::new();
    let mut depth = 0;
    for c in code[..at].chars().rev() {
        match c {
            ')' | ']' => depth += 1,
            '(' | '[' if depth == 0 => break,
            '(' | '[' => depth -= 1,
            c if ends(c, depth) => break,
            _ => {}
        }
        if depth == 0 {
            before.push(c);
        }
    }
    let mut calls: String = before.into_iter().rev().collect();
    let mut depth = 0;
    for c in code[at..].chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' if depth == 0 => break,
            ')' | ']' => depth -= 1,
            c if ends(c, depth) => break,
            _ => {}
        }
        if depth == 0 || (depth == 1 && c == '(') {
            calls.push(c);
        }
    }
    calls
}

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn a_label_on_an_element_that_has_no_role_is_found() {
    let bare = "div()\n    .id(\"a\")\n    .aria_label(name)\n    .child(x)";
    assert_eq!(labels_without_a_role(bare), [3]);
    let child = "div().aria_label(name).child(div().role(Role::Button))";
    assert_eq!(labels_without_a_role(child), [1], "the role is the child's");
    let parent = "div().role(Role::Group).child(div().aria_label(name))";
    assert_eq!(
        labels_without_a_role(parent),
        [1],
        "the role is the parent's"
    );
}

#[test]
fn a_label_beside_a_role_is_not() {
    for said in [
        "div().role(Role::Button).aria_label(name)",
        "div().aria_label(name(a, b)).flex().role(Role::Button)",
        "// `.aria_label(` alone",
    ] {
        assert!(labels_without_a_role(said).is_empty(), "{said}");
    }
}

#[test]
fn no_component_labels_an_element_that_has_no_role() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    sources(&root.join("src"), &mut files);
    assert!(files.len() > 20, "the sources were found: {}", files.len());
    let mut offenders = Vec::new();
    for file in files {
        let source = fs::read_to_string(&file).unwrap();
        for at in labels_without_a_role(&source) {
            offenders.push(format!("{}:{at}", file.display()));
        }
    }
    assert!(
        offenders.is_empty(),
        "a label needs a role to be told: use `named` or `says`:\n{}",
        offenders.join("\n")
    );
}
