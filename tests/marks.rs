//! The marks of others: found by their id, in one colour, served whichever set of icons the
//! application chose, and a maker nobody drew has its name alone.

mod common;

use common::init;
use gpui_design_system::{Icons, IconsTwoTones, Mark, MarkKind, mark, mark_or_name};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AssetSource, Context, IntoElement, ParentElement, Render, TestAppContext, Window, div, hsla, px,
};

fn markup(source: &dyn AssetSource, path: &str) -> String {
    let bytes = source
        .load(path)
        .unwrap()
        .unwrap_or_else(|| panic!("{path} is not served"));
    String::from_utf8(bytes.into_owned()).unwrap()
}

struct Host;

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .child(mark_or_name(
                "github",
                "GitHub",
                px(16.),
                hsla(0., 0., 1., 1.),
            ))
            .child(mark_or_name(
                "nobody",
                "Nobody",
                px(16.),
                hsla(0., 0., 1., 1.),
            ))
    }
}

#[test]
fn a_mark_is_found_by_its_id() {
    for mark in Mark::ALL {
        assert_eq!(Mark::find(mark.id), Some(mark));
        assert_eq!(mark.path(), format!("marks/{}.svg", mark.id));
        assert!(!mark.name.is_empty());
    }
    let mut ids: Vec<_> = Mark::ALL.iter().map(|mark| mark.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), Mark::ALL.len(), "an id is told once");
    assert_eq!(Mark::find("github").unwrap().name, "GitHub");
    assert_eq!(Mark::find("github").unwrap().kind, MarkKind::Service);
    assert_eq!(Mark::find("mistral").unwrap().kind, MarkKind::Maker);
    assert!(mark("github", px(16.)).is_some());
}

#[test]
fn an_unknown_maker_has_no_mark() {
    assert_eq!(Mark::find("nobody"), None);
    assert!(mark("nobody", px(16.)).is_none());
    // The case of an id is not guessed.
    assert_eq!(Mark::find("GitHub"), None);
}

#[gpui_kit::test]
fn an_unknown_maker_is_drawn_as_its_name_alone(cx: &mut TestAppContext) {
    init(cx);
    let (_, cx) = cx.add_window_view(|_, _| Host);
    cx.update(|window, cx| window.render_frame(cx));
    let found = |id: &str, cx: &mut gpui_kit::VisualTestContext| {
        let id = id.to_owned();
        cx.update(|window, _| window.try_find(id).is_some())
    };
    assert!(found("mark:github", cx), "a known maker has its mark");
    assert!(!found("mark-name:github", cx), "and not its name");
    assert!(found("mark-name:nobody", cx), "an unknown one has its name");
    assert!(!found("mark:nobody", cx), "and no mark");
}

#[test]
fn a_mark_is_one_colour() {
    for mark in Mark::ALL {
        let svg = markup(&Icons, &mark.path());
        assert!(
            svg.contains("viewBox=\"0 0 24 24\""),
            "{}: the grid",
            mark.id
        );
        assert!(svg.contains("fill=\"currentColor\""), "{}", mark.id);
        for other in ["#", "opacity", "Gradient", "stroke=", "<style", "<image"] {
            assert!(!svg.contains(other), "{} holds {other}", mark.id);
        }
    }
}

#[test]
fn the_marks_are_served_whichever_set_of_icons_is_chosen() {
    for mark in Mark::ALL {
        let lines = markup(&Icons, &mark.path());
        assert_eq!(lines, markup(&IconsTwoTones, &mark.path()), "{}", mark.id);
        for source in [
            &Icons as &dyn AssetSource,
            &IconsTwoTones as &dyn AssetSource,
        ] {
            assert!(source.list("marks/").unwrap().contains(&mark.path()));
        }
    }
}
