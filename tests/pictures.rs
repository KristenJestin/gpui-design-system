//! A picture of the application's before a name, in every choice and every menu of the kit: the
//! same on the closed control and in its list, 22 px, the names in line, and nothing drawn at rest.

mod common;

use std::rc::Rc;

use common::{advance, init, init_as, pending_frames};
use gpui_design_system::motion::{ENTER, HOVER, PANEL};
use gpui_design_system::theme::Shade;
use gpui_design_system::{
    Appearance, ChipOption, ChipPicker, ChoiceRow, Dropdown, Icon, Identity, ListPicker, Menu,
    MenuItem, PICTURE, Picture, RadioChoices, Segmented, Select, SelectOption, Source, Theme,
    appearance, follow_theme,
};
use gpui_kit::base::input::InputState;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyElement, AppContext as _, Bounds, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement, Pixels, Render, SharedString, Styled, TestAppContext, TestSupportExt as _,
    VisualTestContext, Window, div, px, size,
};

/// A picture of the application's: a square that says which one it is.
fn cover(name: &'static str) -> Picture {
    Picture::new(name, move |side, _, _| {
        div()
            .id(SharedString::from(format!("cover-{name}-{side}")))
            .size(side)
            .bg(gpui_kit::hsla(0.5, 0.5, 0.5, 1.))
            .test_support()
    })
}

/// One that is missing, or cannot be read.
fn lost() -> Picture {
    Picture::new("lost", |_, _, _| div())
}

/// What a test draws, with the choice it is at.
type Draw = Rc<dyn Fn(usize, &mut Window, &mut Context<Host>) -> AnyElement>;

struct Host {
    draw: Draw,
    chosen: usize,
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = (self.draw.clone())(self.chosen, window, cx);
        div().w(px(500.)).p(px(16.)).child(content)
    }
}

fn host(
    cx: &mut TestAppContext,
    draw: impl Fn(usize, &mut Window, &mut Context<Host>) -> AnyElement + 'static,
) -> (Entity<Host>, &mut VisualTestContext) {
    init(cx);
    shown(cx, draw)
}

fn shown(
    cx: &mut TestAppContext,
    draw: impl Fn(usize, &mut Window, &mut Context<Host>) -> AnyElement + 'static,
) -> (Entity<Host>, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(move |_, _| Host {
        draw: Rc::new(draw),
        chosen: 0,
    });
    cx.simulate_resize(size(px(1000.), px(900.)));
    settle(cx);
    (view, cx)
}

fn settle(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, PANEL * 2 + ENTER * 2);
}

fn click(id: &str, cx: &mut VisualTestContext) {
    let id = id.to_owned();
    cx.update(|window, cx| window.click(id, cx));
    settle(cx);
}

fn at(id: &str, cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    let id = id.to_owned();
    cx.update(|window, _| window.try_find(id).map(|found| found.bounds()))
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    at(id, cx).unwrap_or_else(|| panic!("{id} is not drawn"))
}

/// The left of each of `ids` is the same.
fn in_line(ids: &[&str], cx: &mut VisualTestContext) {
    let lefts: Vec<Pixels> = ids.iter().map(|id| bounds(id, cx).left()).collect();
    assert!(
        lefts.iter().all(|left| *left == lefts[0]),
        "{ids:?}: {lefts:?}"
    );
}

fn albums() -> [SelectOption; 4] {
    [
        SelectOption::new("sea", "The sea").picture(cover("sea")),
        SelectOption::new("hills", "Hills").line("Three days in the hills"),
        SelectOption::new("town", "A town").picture(lost()),
        SelectOption::new("new", "A new one").leading(Icon::Plus),
    ]
}

fn choose(cx: &mut Context<Host>) -> impl Fn(usize, &mut Window, &mut gpui_kit::App) + 'static {
    let this = cx.entity().downgrade();
    move |index, _, cx| {
        this.update(cx, |host, cx| {
            host.chosen = index;
            cx.notify();
        })
        .ok();
    }
}

const TITLES: [&str; 4] = [
    "album-sea-title",
    "album-hills-title",
    "album-town-title",
    "album-new-title",
];

#[gpui_kit::test]
fn a_picture_is_the_same_on_the_field_and_in_its_list_in_both_shades(cx: &mut TestAppContext) {
    let identity =
        Identity::new("Kit").themes([Theme::new("kit", "Kit", gpui_design_system::Palette::own)]);
    init_as(identity, cx);
    let (_, cx) = shown(cx, |chosen, _, cx| {
        Select::new("album", albums(), chosen)
            .on_choose(choose(cx))
            .into_any_element()
    });
    for shade in [Shade::Dark, Shade::Light] {
        let source = Source::Theme("kit".into());
        cx.update(|_, cx| appearance::appear(Appearance { source, shade }, cx));
        settle(cx);
        let field = bounds("album-leading", cx);
        assert_eq!(field.size, size(PICTURE, PICTURE), "{shade:?}");
        assert!(at("cover-sea-22px", cx).is_some());
        click("album", cx);
        let line = bounds("album-sea-leading", cx);
        assert_eq!(line.size, size(PICTURE, PICTURE), "{shade:?}");
        assert!(line.right() < bounds("album-sea-title", cx).left());
        click("album", cx);
    }
}

#[gpui_kit::test]
fn where_some_of_a_list_have_a_picture_every_name_starts_at_the_same_place(
    cx: &mut TestAppContext,
) {
    let (_, cx) = host(cx, |_, _, _| {
        Select::new("album", albums(), 0).into_any_element()
    });
    click("album", cx);
    in_line(&TITLES, cx);
    // The sentence under a name too.
    in_line(&["album-hills-title", "album-hills-line"], cx);
}

#[gpui_kit::test]
fn a_picture_that_is_missing_leaves_the_name_in_its_place(cx: &mut TestAppContext) {
    let (view, cx) = host(cx, |chosen, _, cx| {
        Select::new("album", albums(), chosen)
            .on_choose(choose(cx))
            .into_any_element()
    });
    let there = bounds("album-leading", cx);
    view.update(cx, |host, cx| {
        host.chosen = 2;
        cx.notify();
    });
    settle(cx);
    assert_eq!(bounds("album-leading", cx), there, "an empty place");
}

#[gpui_kit::test]
fn a_list_of_fifty_pictures_asks_for_no_frame_at_rest(cx: &mut TestAppContext) {
    let (_, cx) = host(cx, |_, _, _| {
        let options = (0..50).map(|n| {
            SelectOption::new(format!("{n}"), format!("Album {n}")).picture(cover("same"))
        });
        Select::new("album", options, 0)
            .searchable("Search albums")
            .into_any_element()
    });
    click("album", cx);
    assert!(at("album-7-leading", cx).is_some());
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn the_picture_of_a_closed_choice_fades_in_as_the_choice_changes(cx: &mut TestAppContext) {
    let (view, cx) = host(cx, |chosen, _, _| {
        let options =
            ["sea", "hills"].map(|name| SelectOption::new(name, name).picture(cover(name)));
        Select::new("album", options, chosen).into_any_element()
    });
    view.update(cx, |host, cx| {
        host.chosen = 1;
        cx.notify();
    });
    cx.update(|window, cx| window.render_frame(cx));
    advance(cx, HOVER / 3);
    let midway = gpui_design_system::seen::seen("album-leading").unwrap();
    assert!(midway < 1., "{midway}");
    settle(cx);
    assert!(at("cover-hills-22px", cx).is_some());
    assert!(at("cover-sea-22px", cx).is_none());
}

#[gpui_kit::test]
fn a_choice_of_several_shows_the_picture_of_each_one_it_names(cx: &mut TestAppContext) {
    let (_, cx) = host(cx, |_, _, _| {
        Select::several("albums", "Every album", albums(), [0, 1, 2]).into_any_element()
    });
    let first = bounds("albums-leading-sea", cx);
    assert_eq!(first.size, size(PICTURE, PICTURE));
    assert!(at("albums-leading-hills", cx).is_none(), "it has none");
    assert!(at("albums-leading-town", cx).is_none(), "two are named");
    cx.update(|window, _| {
        assert_eq!(window.find("albums").label(), Some("The sea, Hills +1"));
    });
    click("albums", cx);
    in_line(
        &[
            "albums-all-title",
            "albums-option-sea-title",
            "albums-option-hills-title",
            "albums-option-town-title",
        ],
        cx,
    );
}

#[gpui_kit::test]
fn a_compact_choice_has_a_picture_it_has_room_for(cx: &mut TestAppContext) {
    let (_, cx) = host(cx, |_, _, _| {
        Select::new("album", albums(), 0)
            .compact()
            .into_any_element()
    });
    let (pill, picture) = (bounds("album", cx), bounds("album-leading", cx));
    assert_eq!(picture.size, size(px(20.), px(20.)));
    assert!(pill.top() < picture.top() && picture.bottom() < pill.bottom());
}

#[gpui_kit::test]
fn the_entries_of_a_menu_start_at_the_same_place_past_a_picture(cx: &mut TestAppContext) {
    let kept: std::cell::RefCell<Option<Entity<Menu>>> = Default::default();
    let (_, cx) = host(cx, move |_, _, cx| {
        let menu = kept
            .borrow_mut()
            .get_or_insert_with(|| {
                cx.new(|cx| {
                    Menu::new("more", "More", cx)
                        .align(gpui_design_system::Align::Start)
                        .entry("sea", "To The sea", None, |_, _| {})
                        .picture(cover("sea"))
                        .entry("hills", "To Hills", None, |_, _| {})
                        .entry("rename", "Rename", Some(Icon::Text), |_, _| {})
                        .danger("remove", "Remove", |_, _| {})
                })
            })
            .clone();
        menu.into_any_element()
    });
    click("more", cx);
    assert_eq!(bounds("sea-leading", cx).size, size(PICTURE, PICTURE));
    in_line(
        &["sea-label", "hills-label", "rename-label", "remove-label"],
        cx,
    );
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_dropdown_has_the_picture_on_its_button_and_in_its_entries(cx: &mut TestAppContext) {
    let (_, cx) = host(cx, |_, _, _| {
        Dropdown::new("where", "The sea")
            .picture(cover("sea"))
            .open(true)
            .entries([
                MenuItem::new("where-sea", "The sea").picture(cover("sea")),
                MenuItem::new("where-hills", "Hills"),
                MenuItem::new("where-new", "A new one").leading(Icon::Plus),
            ])
            .into_any_element()
    });
    assert_eq!(bounds("where-leading", cx).size, size(PICTURE, PICTURE));
    assert_eq!(bounds("where-sea-leading", cx).size, size(PICTURE, PICTURE));
    in_line(
        &["where-sea-label", "where-hills-label", "where-new-label"],
        cx,
    );
}

#[gpui_kit::test]
fn a_segment_has_a_picture_before_its_words_and_makes_room_for_it(cx: &mut TestAppContext) {
    let (_, cx) = host(cx, |_, _, _| {
        let words = [("one", "Mine"), ("two", "Mine")];
        Segmented::new("whose", "Whose", words, 0)
            .picture(0, cover("sea"))
            .into_any_element()
    });
    let (with, without) = (bounds("whose-one", cx), bounds("whose-two", cx));
    let picture = bounds("whose-one-leading", cx);
    assert_eq!(
        with.size.width,
        without.size.width + picture.size.width + px(6.)
    );
    assert!(with.top() <= picture.top() && picture.bottom() <= with.bottom());
    assert!(with.left() < picture.left() && picture.right() < with.right());
}

#[gpui_kit::test]
fn the_kinds_of_a_form_start_at_the_same_place_past_a_picture(cx: &mut TestAppContext) {
    let (_, cx) = host(cx, |_, _, _| {
        div()
            .child(
                RadioChoices::new("kind", "Kind")
                    .choice("sea", "The sea", "Its own album")
                    .picture(cover("sea"))
                    .choice("none", "None", "On its own"),
            )
            .child(ChoiceRow::new("row-sea", "The sea").picture(cover("sea")))
            .child(ChoiceRow::new("row-none", "None").picture_slot())
            .into_any_element()
    });
    assert_eq!(bounds("kind-sea-leading", cx).size, size(PICTURE, PICTURE));
    in_line(&["kind-sea-title", "kind-none-title"], cx);
    assert_eq!(bounds("row-sea-leading", cx).size, size(PICTURE, PICTURE));
    in_line(&["row-sea-label", "row-none-label"], cx);
    assert_eq!(
        bounds("row-sea-leading", cx).center().y,
        bounds("row-sea-label", cx).center().y
    );
    assert_eq!(
        bounds("row-sea", cx).size.height,
        bounds("row-none", cx).size.height
    );
}

#[gpui_kit::test]
fn what_was_picked_keeps_its_picture_on_its_chip_and_on_its_line(cx: &mut TestAppContext) {
    let kept: std::cell::RefCell<Option<Entity<InputState>>> = Default::default();
    let (_, cx) = host(cx, move |_, window, cx| {
        let input = kept
            .borrow_mut()
            .get_or_insert_with(|| {
                cx.new(|cx| {
                    let mut input = InputState::new(window, cx);
                    follow_theme(&mut input, cx);
                    input
                })
            })
            .clone();
        let options = [
            ChipOption::new("sea", "The sea").picture(cover("sea")),
            ChipOption::new("hills", "Hills").picture(cover("hills")),
            ChipOption::new("town", "A town"),
        ];
        div()
            .child(
                ListPicker::new("list", "Albums", albums(), ["sea".into(), "hills".into()])
                    .adds("Add an album"),
            )
            .child(ChipPicker::new(
                "chips",
                "Albums",
                &input,
                options,
                ["sea".into()],
            ))
            .into_any_element()
    });
    let line = bounds("list-line-sea-leading", cx);
    assert_eq!(line.size, size(PICTURE, PICTURE));
    assert_eq!(
        bounds("chips-chip-sea-leading", cx).size,
        size(PICTURE, PICTURE)
    );
    click("chips-search", cx);
    in_line(&["chips-item-hills-label", "chips-item-town-label"], cx);
}
