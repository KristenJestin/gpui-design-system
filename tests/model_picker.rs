//! `ModelPicker`, one control for the provider, its model, its effort and its account, on GPUI's
//! test platform: closed it says them in one label; open, a search, the providers by their marks
//! beside the models of the one looked at, and the effort at the foot.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{ENTER, HOVER, PANEL};
use gpui_design_system::seen::seen;
use gpui_design_system::{Chosen, Icon, ModelAccount, ModelEntry, ModelPicker, ModelProvider};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt};
use gpui_kit::{
    Context, Entity, FocusHandle, InteractiveElement as _, IntoElement, ParentElement, Render,
    SharedString, Styled, TestAppContext, VisualTestContext, Window, div, px, size,
};

/// What the picker reported: what was chosen, and its effort.
type Seen = Rc<RefCell<Vec<(Chosen, Option<SharedString>)>>>;

struct Host {
    /// In the bottom right corner of the window, as a composer's dock has it.
    corner: bool,
    chosen: Chosen,
    effort: Option<SharedString>,
    account: Option<SharedString>,
    models: Vec<ModelEntry>,
    providers: Vec<ModelProvider>,
    seen: Seen,
    /// Each account said, with its provider.
    accounts: Vec<(SharedString, Option<SharedString>)>,
    /// How many times it was led to where a provider is set up.
    led: usize,
    elsewhere: FocusHandle,
}

fn models() -> Vec<ModelEntry> {
    vec![
        ModelEntry::new("aster", "Aster", Some("lumen-2".into()), "Lumen 2")
            .efforts(["low", "high"])
            .efforts_titled(|level| match level {
                "low" => "Low".into(),
                other => other.to_owned().into(),
            })
            .proposes("high")
            .recommended(),
        ModelEntry::new("aster", "Aster", Some("spark".into()), "Spark"),
        ModelEntry::new("borealis", "Borealis", Some("gamma".into()), "Gamma")
            .efforts(["low", "medium", "high"])
            .proposes("medium"),
        ModelEntry::new("borealis", "Borealis", Some("delta".into()), "Delta"),
        ModelEntry::new("cinder", "Cinder", Some("north/ember".into()), "Ember")
            .maker("North", Some(Icon::Bell)),
        ModelEntry::new("cinder", "Cinder", Some("south/ash".into()), "Ash").maker("South", None),
    ]
}

fn providers() -> Vec<ModelProvider> {
    vec![
        ModelProvider::new("aster", "Aster")
            .mark(Icon::Repository)
            .accounts([
                ModelAccount::new("home", "Home", "Week, 20% used").applies("Default"),
                ModelAccount::new("work", "Work", "5 hours, 8% used"),
                ModelAccount::new("spare", "Spare", "Not signed in").off(),
            ]),
        ModelProvider::new("borealis", "Borealis")
            .mark(Icon::Folder)
            .accounts([
                ModelAccount::new("home", "Home", "Week, 91% used").applies("Default"),
                ModelAccount::new("team", "Team", "At its limit until Monday")
                    .full("Team, at its limit"),
            ]),
        ModelProvider::new("cinder", "Cinder")
            .mark(Icon::Bell)
            .accounts([ModelAccount::new("home", "Home", "Signed in").applies("Default")]),
        ModelProvider::new("dune", "Dune").lacks("Dune, off", "Dune is turned off."),
    ]
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (this, seen) = (cx.entity().downgrade(), self.seen.clone());
        let (accounts, led) = (this.clone(), this.clone());
        let picker = ModelPicker::new("picker", self.chosen.clone())
            .models(self.models.clone())
            .providers(self.providers.clone())
            .effort(self.effort.clone())
            .account(self.account.clone())
            .on_choose(move |chosen, effort, _, cx| {
                seen.borrow_mut().push((chosen.clone(), effort.clone()));
                this.update(cx, |this, cx| {
                    this.chosen = chosen;
                    this.effort = effort;
                    this.account = None;
                    cx.notify();
                })
                .ok();
            })
            .on_account(move |provider, account, _, cx| {
                accounts
                    .update(cx, |this, cx| {
                        this.account = account.clone();
                        this.accounts.push((provider, account));
                        cx.notify();
                    })
                    .ok();
            })
            .on_see(move |_, cx| {
                led.update(cx, |this, _| this.led += 1).ok();
            });
        let elsewhere = div().size(px(20.)).track_focus(&self.elsewhere);
        let page = div().size_full().p(px(16.)).flex().flex_col();
        match self.corner {
            true => page
                .justify_end()
                .items_end()
                .child(elsewhere)
                .child(picker),
            false => page.items_start().child(picker).child(elsewhere),
        }
    }
}

fn host(cx: &mut TestAppContext, chosen: Chosen) -> (Entity<Host>, &mut VisualTestContext, Seen) {
    placed(cx, chosen, false, models(), providers())
}

fn placed(
    cx: &mut TestAppContext,
    chosen: Chosen,
    corner: bool,
    models: Vec<ModelEntry>,
    providers: Vec<ModelProvider>,
) -> (Entity<Host>, &mut VisualTestContext, Seen) {
    init(cx);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let given = seen.clone();
    let (view, cx) = cx.add_window_view(move |_, cx| Host {
        corner,
        chosen,
        effort: None,
        account: None,
        models,
        providers,
        seen: given,
        accounts: Vec::new(),
        led: 0,
        elsewhere: cx.focus_handle(),
    });
    cx.simulate_resize(size(px(900.), px(700.)));
    cx.update(|window, cx| window.render_frame(cx));
    (view, cx, seen)
}

fn aster() -> Chosen {
    Chosen::Model("aster".into(), None)
}

fn model(provider: &'static str, model: &'static str) -> Chosen {
    Chosen::Model(provider.into(), Some(model.into()))
}

fn shown(id: &str, cx: &mut VisualTestContext) -> bool {
    let id = id.to_owned();
    cx.update(|window, cx| {
        window.render_frame(cx);
        window.try_find(id).is_some_and(|found| found.visible())
    })
}

fn label(id: &str, cx: &mut VisualTestContext) -> Option<String> {
    let id = id.to_owned();
    cx.update(|window, _| {
        window
            .try_find(id)
            .and_then(|found| found.label().map(str::to_owned))
    })
}

fn selected(id: &str, cx: &mut VisualTestContext) -> Option<bool> {
    let id = id.to_owned();
    cx.update(|window, _| window.try_find(id).and_then(|found| found.selected()))
}

fn bounds(id: &str, cx: &mut VisualTestContext) -> gpui_kit::Bounds<gpui_kit::Pixels> {
    let id = id.to_owned();
    cx.update(|window, _| window.find(id).bounds())
}

fn open(cx: &mut VisualTestContext) {
    click("picker", cx);
}

fn click(id: &str, cx: &mut VisualTestContext) {
    let id = id.to_owned();
    cx.update(|window, cx| window.click(id, cx));
    advance(cx, PANEL * 2);
}

fn press(keys: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(keys);
    advance(cx, PANEL * 2);
}

fn write(text: &str, cx: &mut VisualTestContext) {
    cx.simulate_input(text);
    advance(cx, PANEL * 2);
}

#[gpui_kit::test]
fn the_closed_button_says_the_provider_the_model_and_the_effort(cx: &mut TestAppContext) {
    let (_, cx, _) = host(cx, aster());
    assert_eq!(
        label("picker", cx).as_deref(),
        Some("Aster · Lumen 2 · high"),
        "the effort that applies is said when none is chosen"
    );
    assert!(!shown("picker-menu", cx), "closed: no panel");
}

#[gpui_kit::test]
fn it_opens_on_the_chosen_model_its_provider_and_its_effort(cx: &mut TestAppContext) {
    let (_, cx, _) = host(cx, aster());
    open(cx);
    assert_eq!(selected("picker-provider-aster", cx), Some(true));
    assert_eq!(selected("picker-provider-borealis", cx), Some(false));
    assert_eq!(label("picker-models-label", cx).as_deref(), Some("Aster"));
    // The models of the provider looked at only.
    assert_eq!(selected("picker-model-aster-lumen-2", cx), Some(true));
    assert_eq!(selected("picker-model-aster-spark", cx), Some(false));
    assert!(label("picker-model-borealis-gamma", cx).is_none());
    // The efforts, by the names given, the one that applies chosen.
    assert_eq!(
        label("picker-effort-title", cx).as_deref(),
        Some("Effort of Lumen 2")
    );
    assert_eq!(label("picker-effort-low", cx).as_deref(), Some("Low"));
    assert_eq!(selected("picker-effort-high", cx), Some(true));
    assert_eq!(
        label("picker-effort-note", cx).as_deref(),
        Some("as recommended")
    );
    cx.update(|window, _| assert!(window.try_find_by_label("Default").is_none()));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn looking_at_a_provider_chooses_nothing(cx: &mut TestAppContext) {
    let (_, cx, seen) = host(cx, aster());
    open(cx);
    click("picker-provider-borealis", cx);
    assert!(seen.borrow().is_empty(), "nothing is chosen for the user");
    assert_eq!(
        label("picker", cx).as_deref(),
        Some("Aster · Lumen 2 · high")
    );
    assert_eq!(selected("picker-model-borealis-gamma", cx), Some(false));
    click("picker-model-borealis-gamma", cx);
    assert_eq!(
        seen.borrow().as_slice(),
        [(model("borealis", "gamma"), None)]
    );
    assert_eq!(
        label("picker", cx).as_deref(),
        Some("Borealis · Gamma · medium")
    );
    assert!(shown("picker-menu", cx), "its effort can be chosen next");
}

#[gpui_kit::test]
fn a_model_without_effort_has_none_to_choose(cx: &mut TestAppContext) {
    let (_, cx, seen) = host(cx, aster());
    open(cx);
    click("picker-model-aster-spark", cx);
    assert_eq!(seen.borrow().last(), Some(&(model("aster", "spark"), None)));
    assert_eq!(label("picker", cx).as_deref(), Some("Aster · Spark"));
    assert_eq!(
        label("picker-no-effort", cx).as_deref(),
        Some("None to choose")
    );
    assert!(!shown("picker-effort-high", cx));
}

#[gpui_kit::test]
fn the_effort_one_had_stays_when_the_new_model_has_it(cx: &mut TestAppContext) {
    let (_, cx, seen) = host(cx, aster());
    open(cx);
    click("picker-effort-low", cx);
    assert_eq!(seen.borrow().last(), Some(&(aster(), Some("low".into()))));
    assert_eq!(
        label("picker-effort-note", cx).as_deref(),
        Some("high is recommended")
    );
    assert!(shown("picker-menu", cx));
    click("picker-provider-borealis", cx);
    click("picker-model-borealis-gamma", cx);
    assert_eq!(
        seen.borrow().last(),
        Some(&(model("borealis", "gamma"), Some("low".into())))
    );
    // One that has none, then back: the effort its model proposes.
    click("picker-model-borealis-delta", cx);
    click("picker-model-borealis-gamma", cx);
    assert_eq!(
        seen.borrow().last(),
        Some(&(model("borealis", "gamma"), None))
    );
}

#[gpui_kit::test]
fn a_provider_that_cannot_be_used_stays_in_sight_with_its_reason(cx: &mut TestAppContext) {
    let (view, cx, seen) = host(cx, aster());
    open(cx);
    assert_eq!(
        label("picker-provider-dune", cx).as_deref(),
        Some("Dune, off")
    );
    click("picker-provider-dune", cx);
    assert_eq!(
        label("picker-lacks", cx).as_deref(),
        Some("Dune is turned off.")
    );
    assert!(label("picker-model-aster-spark", cx).is_none());
    assert!(seen.borrow().is_empty());
    click("picker-see", cx);
    assert_eq!(view.read_with(cx, |host, _| host.led), 1);
    assert!(!shown("picker-menu", cx), "it closed behind");
}

#[gpui_kit::test]
fn with_one_account_nothing_is_said_of_it(cx: &mut TestAppContext) {
    let (_, cx, _) = host(cx, model("cinder", "north/ember"));
    open(cx);
    assert!(!shown("picker-account", cx));
    click("picker-provider-aster", cx);
    assert!(shown("picker-account", cx));
}

#[gpui_kit::test]
fn the_accounts_take_the_place_of_the_models(cx: &mut TestAppContext) {
    let (view, cx, seen) = host(cx, aster());
    open(cx);
    assert_eq!(label("picker-account", cx).as_deref(), Some("Home"));
    let panel = bounds("picker-menu", cx);
    click("picker-account", cx);
    assert!(label("picker-model-aster-spark", cx).is_none());
    assert_eq!(
        label("picker-account-back", cx).as_deref(),
        Some("Aster account")
    );
    assert_eq!(selected("picker-account-home", cx), Some(true));
    assert_eq!(bounds("picker-menu", cx), panel, "no more room is taken");
    // One that is not signed in is there, and is not taken.
    click("picker-account-spare", cx);
    assert!(view.read_with(cx, |host, _| host.accounts.is_empty()));
    click("picker-account-work", cx);
    let work = ("aster".into(), Some("work".into()));
    assert_eq!(view.read_with(cx, |host, _| host.accounts.clone()), [work]);
    assert!(seen.borrow().is_empty(), "the model stays");
    assert_eq!(
        label("picker", cx).as_deref(),
        Some("Aster · Lumen 2 · high · Work")
    );
    assert!(shown("picker-model-aster-spark", cx), "back on the models");
    // The one that applies by itself is no account named.
    click("picker-account", cx);
    click("picker-account-home", cx);
    assert_eq!(
        view.read_with(cx, |host, _| host.accounts.last().cloned()),
        Some(("aster".into(), None))
    );
    assert_eq!(
        label("picker", cx).as_deref(),
        Some("Aster · Lumen 2 · high")
    );
}

#[gpui_kit::test]
fn an_account_of_a_provider_looked_at_is_said_with_its_model(cx: &mut TestAppContext) {
    let (view, cx, seen) = host(cx, aster());
    open(cx);
    click("picker-provider-borealis", cx);
    click("picker-account", cx);
    click("picker-account-team", cx);
    assert_eq!(
        label("picker-account", cx).as_deref(),
        Some("Team, at its limit"),
        "it says that nothing is left of it"
    );
    assert!(view.read_with(cx, |host, _| host.accounts.is_empty()));
    click("picker-model-borealis-gamma", cx);
    assert_eq!(seen.borrow().len(), 1);
    assert_eq!(
        view.read_with(cx, |host, _| host.accounts.clone()),
        [("borealis".into(), Some("team".into()))]
    );
    assert_eq!(
        label("picker", cx).as_deref(),
        Some("Borealis · Gamma · medium · Team")
    );
}

#[gpui_kit::test]
fn a_search_goes_through_every_provider_that_can_be_used(cx: &mut TestAppContext) {
    let mut all = models();
    all.push(ModelEntry::new("dune", "Dune", Some("m".into()), "Mirage"));
    let (_, cx, seen) = placed(cx, aster(), false, all, providers());
    open(cx);
    write("m", cx);
    assert!(shown("picker-model-aster-lumen-2", cx));
    assert!(shown("picker-model-borealis-gamma", cx));
    assert!(shown("picker-model-cinder-north-ember", cx));
    assert!(!shown("picker-model-dune-m", cx), "it cannot be used");
    // By the maker's name, and by two words in any order.
    press("backspace", cx);
    write("ember north", cx);
    assert!(!shown("picker-model-aster-lumen-2", cx));
    press("enter", cx);
    assert_eq!(
        seen.borrow().last(),
        Some(&(model("cinder", "north/ember"), None)),
        "the first one found is the one Enter takes"
    );
    press("escape", cx);
    assert!(shown("picker-menu", cx), "Escape clears the search first");
    write("nothing like it", cx);
    assert_eq!(
        label("picker-no-match", cx).as_deref(),
        Some("No model by that name.")
    );
    press("escape", cx);
    press("escape", cx);
    assert!(!shown("picker-menu", cx));
}

#[gpui_kit::test]
fn a_hundred_models_of_one_provider_by_search_and_by_keyboard(cx: &mut TestAppContext) {
    let hundred: Vec<ModelEntry> = (1..=100)
        .map(|n| {
            let id = format!("wave-{n:03}");
            ModelEntry::new("aster", "Aster", Some(id.into()), format!("Wave {n:03}"))
        })
        .collect();
    let one = vec![ModelProvider::new("aster", "Aster").mark(Icon::Repository)];
    let (_, cx, seen) = placed(cx, model("aster", "wave-060"), false, hundred, one);
    open(cx);
    assert!(!shown("picker-providers", cx), "one provider: no column");
    let list = bounds("picker-list", cx);
    let inside = |id: &str, cx: &mut VisualTestContext| {
        let row = bounds(id, cx);
        row.top() >= list.top() - px(1.) && row.bottom() <= list.bottom() + px(1.)
    };
    assert!(
        inside("picker-model-aster-wave-060", cx),
        "it opens on the chosen one"
    );
    // Down far past the edge: the line the keys are on is kept in sight.
    for _ in 0..12 {
        cx.simulate_keystrokes("down");
    }
    advance(cx, PANEL * 2);
    assert!(inside("picker-model-aster-wave-072", cx));
    press("enter", cx);
    assert_eq!(
        seen.borrow().last(),
        Some(&(model("aster", "wave-072"), None))
    );
    press("enter", cx);
    assert!(!shown("picker-menu", cx), "Enter on the chosen one closes");
    // By its name.
    open(cx);
    write("097", cx);
    assert!(!shown("picker-model-aster-wave-072", cx));
    press("enter", cx);
    assert_eq!(
        seen.borrow().last(),
        Some(&(model("aster", "wave-097"), None))
    );
    press("escape", cx);
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn a_model_says_who_makes_it(cx: &mut TestAppContext) {
    let (_, cx, _) = host(cx, model("cinder", "north/ember"));
    open(cx);
    // A maker with no mark has its name alone, its model in line with the others.
    let (with, without) = (
        bounds("picker-model-cinder-north-ember", cx),
        bounds("picker-model-cinder-south-ash", cx),
    );
    assert_eq!(with.left(), without.left());
    assert_eq!(with.size, without.size);
    assert_eq!(
        label("picker-model-cinder-south-ash-end", cx).as_deref(),
        Some("South")
    );
    // Two lines that can be touched never touch each other.
    assert_eq!(without.top() - with.bottom(), px(2.));
}

#[gpui_kit::test]
fn a_model_that_is_taken_is_greyed_with_a_word_and_is_not_chosen(cx: &mut TestAppContext) {
    let mut models = models();
    models[1] = models[1].clone().taken("In the list");
    let (_, cx, seen) = placed(cx, aster(), false, models, providers());
    open(cx);
    let spark = "picker-model-aster-spark";
    assert_eq!(
        label(&format!("{spark}-taken"), cx).as_deref(),
        Some("In the list")
    );
    click(spark, cx);
    assert!(seen.borrow().is_empty());
    // The keys pass over it, in a search too.
    press("down", cx);
    assert_eq!(selected(spark, cx), Some(false));
    write("spark", cx);
    assert!(shown(spark, cx), "it is found all the same");
    press("enter", cx);
    assert!(seen.borrow().is_empty());
}

#[gpui_kit::test]
fn the_keyboard_goes_back_where_it_was(cx: &mut TestAppContext) {
    let (view, cx, _) = host(cx, aster());
    let elsewhere = view.read_with(cx, |host, _| host.elsewhere.clone());
    cx.update(|window, cx| window.focus(&elsewhere, cx));
    open(cx);
    cx.update(|window, _| assert!(!elsewhere.is_focused(window), "it is in the search"));
    press("escape", cx);
    cx.update(|window, _| assert!(elsewhere.is_focused(window)));
}

#[gpui_kit::test]
fn with_nothing_chosen_the_button_asks_for_a_model(cx: &mut TestAppContext) {
    let (_, cx, _) = host(cx, Chosen::First);
    assert_eq!(label("picker", cx).as_deref(), Some("Choose a model"));
    open(cx);
    assert_eq!(selected("picker-model-aster-lumen-2", cx), Some(false));
}

#[gpui_kit::test]
fn the_label_that_changes_fades_over_hover(cx: &mut TestAppContext) {
    let (_, cx, _) = host(cx, aster());
    assert_eq!(seen("picker-label"), Some(1.0), "a first label is there");
    open(cx);
    cx.update(|window, cx| window.click("picker-model-aster-spark", cx));
    advance(cx, HOVER / 3);
    let midway = seen("picker-label").unwrap();
    assert!(midway < 1.0, "the new label is fading in: {midway}");
    advance(cx, HOVER * 2);
    assert_eq!(seen("picker-label"), Some(1.0));
}

#[gpui_kit::test]
fn a_line_and_a_mark_fade_their_hover_in_over_hover(cx: &mut TestAppContext) {
    let (_, cx, _) = host(cx, aster());
    open(cx);
    for id in ["picker-provider-borealis", "picker-model-aster-spark"] {
        let hover = format!("{id}-hover");
        assert_eq!(seen(hover.clone()), Some(0.0));
        cx.update(|window, cx| window.hover(id, cx));
        advance(cx, HOVER / 3);
        let midway = seen(hover.clone()).unwrap();
        assert!(0.0 < midway && midway < 1.0, "{id}: {midway}");
        advance(cx, HOVER * 2);
        assert_eq!(seen(hover), Some(1.0));
    }
}

#[gpui_kit::test]
fn the_chosen_mark_moves_over_panel(cx: &mut TestAppContext) {
    let (_, cx, _) = host(cx, aster());
    open(cx);
    cx.update(|window, cx| window.click("picker-model-aster-spark", cx));
    advance(cx, PANEL / 3);
    for id in [
        "picker-model-aster-lumen-2-mark",
        "picker-model-aster-spark-mark",
    ] {
        let midway = seen(id).unwrap();
        assert!(0.0 < midway && midway < 1.0, "{id}: {midway}");
    }
    advance(cx, PANEL * 2);
    assert_eq!(seen("picker-model-aster-lumen-2-mark"), Some(0.0));
    assert_eq!(seen("picker-model-aster-spark-mark"), Some(1.0));
}

#[gpui_kit::test]
fn the_models_fade_in_when_another_provider_is_looked_at(cx: &mut TestAppContext) {
    let (_, cx, _) = host(cx, aster());
    open(cx);
    assert_eq!(seen("picker-models-fade"), Some(1.0));
    cx.update(|window, cx| window.click("picker-provider-borealis", cx));
    advance(cx, HOVER / 3);
    let midway = seen("picker-models-fade").unwrap();
    assert!(midway < 1.0, "{midway}");
    advance(cx, HOVER * 2);
    assert_eq!(seen("picker-models-fade"), Some(1.0));
}

#[gpui_kit::test]
fn the_panel_opens_and_closes_by_fading(cx: &mut TestAppContext) {
    let (_, cx, _) = host(cx, aster());
    cx.update(|window, cx| window.click("picker", cx));
    advance(cx, ENTER / 3);
    assert!(shown("picker-menu", cx), "it fades in, not at once");
    advance(cx, ENTER * 2);
    cx.update(|window, cx| window.click("picker", cx));
    advance(cx, HOVER / 3);
    assert!(shown("picker-menu", cx), "it fades out, not at once");
    advance(cx, HOVER * 2);
    assert!(!shown("picker-menu", cx));
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn the_panel_never_leaves_the_window(cx: &mut TestAppContext) {
    // In the corner of the window, as a composer's dock has it: it opens upward, on the button's
    // right edge.
    let (_, cx, _) = placed(cx, aster(), true, models(), providers());
    open(cx);
    let (menu, button) = (bounds("picker-menu", cx), bounds("picker", cx));
    assert!(menu.left() >= px(0.) && menu.top() >= px(0.), "{menu:?}");
    assert!(menu.bottom() <= button.top(), "upward: {menu:?} {button:?}");
    assert_eq!(menu.right(), button.right());
}

#[gpui_kit::test]
fn a_small_window_keeps_the_panel_whole(cx: &mut TestAppContext) {
    let (_, cx, _) = host(cx, aster());
    cx.simulate_resize(size(px(360.), px(420.)));
    cx.update(|window, cx| window.render_frame(cx));
    open(cx);
    let (menu, foot) = (bounds("picker-menu", cx), bounds("picker-efforts", cx));
    assert!(
        menu.left() >= px(0.) && menu.right() <= px(360.),
        "{menu:?}"
    );
    assert!(
        menu.top() >= px(0.) && menu.bottom() <= px(420.),
        "{menu:?}"
    );
    assert!(foot.bottom() <= menu.bottom(), "{foot:?} in {menu:?}");
}
