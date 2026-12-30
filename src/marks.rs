//! The marks of others, in one colour: of those who make the models, and of the services an
//! application runs or reaches. They are listed by an id (`"github"`), drawn on a 24 grid with the
//! colour the element is given, and served by [`Icons`](crate::Icons) and
//! [`IconsTwoTones`](crate::IconsTwoTones) under `marks/<id>.svg`.
//!
//! The list is closed and short: a mark is added only once the publisher's own rules, read on its
//! page, allow it in one colour, and its file says its source and its licence
//! (`assets/marks`, `assets/licenses`). Each mark belongs to its owner. A maker that is not
//! listed has none: its name stands alone ([`mark_or_name`]).

use std::borrow::Cow;

use gpui_kit::{
    AnyElement, ElementId, Hsla, InteractiveElement as _, IntoElement as _, ParentElement as _,
    Pixels, SharedString, Styled as _, Svg, TestSupportExt as _, div, svg,
};

/// What a mark stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind {
    /// Who makes the models.
    Maker,
    /// What is run or reached.
    Service,
}

/// A mark of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    /// Its id, the name of its file: lower case, no space.
    pub id: &'static str,
    /// How its owner writes the name.
    pub name: &'static str,
    /// Whether it stands for a maker or a service.
    pub kind: MarkKind,
}

macro_rules! marks {
    ($(($id:literal, $name:literal, $kind:ident)),* $(,)?) => {
        impl Mark {
            /// Every mark, makers first.
            pub const ALL: [Mark; [$($id),*].len()] = [
                $(Mark { id: $id, name: $name, kind: MarkKind::$kind }),*
            ];
        }

        /// The files of the marks, by their path in the assets.
        const FILES: [(&str, &[u8]); [$($id),*].len()] = [
            $((
                concat!("marks/", $id, ".svg"),
                include_bytes!(concat!("../assets/marks/", $id, ".svg")),
            )),*
        ];
    };
}

marks![
    ("opencode", "OpenCode", Maker),
    ("mistral", "Mistral", Maker),
    ("github", "GitHub", Service),
    ("linear", "Linear", Service),
    ("python", "Python", Service),
    ("sentry", "Sentry", Service),
];

impl Mark {
    /// The mark of `id`; none when the id is not listed.
    pub fn find(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mark| mark.id == id)
    }

    /// The path of the mark's file in the assets.
    pub fn path(self) -> SharedString {
        format!("marks/{}.svg", self.id).into()
    }

    /// The id of the element that draws this mark in [`mark_or_name`], so a test finds it.
    pub fn element_id(id: &str) -> ElementId {
        ElementId::Name(format!("mark:{id}").into())
    }
}

/// The file at `path` when it is a mark's.
pub(crate) fn file(path: &str) -> Option<Cow<'static, [u8]>> {
    FILES
        .iter()
        .find(|(file, _)| *file == path)
        .map(|(_, bytes)| Cow::Borrowed(*bytes))
}

/// The paths of the marks that start with `prefix`.
pub(crate) fn listed(prefix: &str) -> impl Iterator<Item = SharedString> + '_ {
    FILES
        .iter()
        .filter(move |(file, _)| file.starts_with(prefix))
        .map(|(file, _)| SharedString::from(*file))
}

/// The mark of `id` at `size`; none when the id is not listed. An svg does not inherit the text
/// colour: give it one.
pub fn mark(id: &str, size: Pixels) -> Option<Svg> {
    Mark::find(id).map(|mark| svg().path(mark.path()).size(size).flex_none())
}

/// The mark of `id` in `colour`, or `name` alone when the id is not listed: a maker nobody drew
/// has no mark, and none is made up for it.
pub fn mark_or_name(
    id: &str,
    name: impl Into<SharedString>,
    size: Pixels,
    colour: Hsla,
) -> AnyElement {
    match mark(id, size) {
        Some(mark) => div()
            .id(Mark::element_id(id))
            .flex_none()
            .child(mark.text_color(colour))
            .test_support()
            .into_any_element(),
        None => div()
            .id(ElementId::Name(format!("mark-name:{id}").into()))
            .text_color(colour)
            .child(name.into())
            .test_support()
            .into_any_element(),
    }
}
