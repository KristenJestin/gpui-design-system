//! `ModelChoice`, the one way to choose a model (`docs/reference/gpui.md`, rule 15), on GPUI's
//! test platform: it opens on the recommended model selected, never a row named "default", no
//! "none" entry, the effort at the foot of its panel. What the panel does is `model_picker.rs`'s.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{advance, init, pending_frames};
use gpui_design_system::motion::{ENTER, PANEL};
use gpui_design_system::{Chosen, ModelChoice, ModelEntry};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt};
use gpui_kit::{
    Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled, TestAppContext,
    VisualTestContext, Window, div, px, size,
};

/// What a choice reported: what was chosen, and its effort.
type Seen = Rc<RefCell<Vec<(Chosen, Option<SharedString>)>>>;

/// A window holding one choice, which keeps what was chosen.
struct Host {
    chosen: Chosen,
    effort: Option<SharedString>,
    picked: bool,
    models: Vec<ModelEntry>,
    seen: Seen,
}

fn models() -> Vec<ModelEntry> {
    vec![
        ModelEntry::new("claude", "Claude", Some("opus".into()), "Opus")
            .efforts(["low", "high"])
            .recommended()
            .proposes("high"),
        ModelEntry::new("claude", "Claude", Some("haiku".into()), "Haiku"),
        ModelEntry::new("codex", "Codex", Some("gpt-5".into()), "GPT-5")
            .efforts(["low", "medium"])
            .proposes("medium"),
    ]
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (this, seen) = (cx.entity().downgrade(), self.seen.clone());
        let choice = ModelChoice::new("judge", "Model", self.chosen.clone())
            .follows()
            .models(self.models.clone())
            .effort(self.effort.clone())
            .picked(self.picked)
            .cost("Each decision is a turn of this model, on your own quota.")
            .on_choose(move |chosen, effort, _, cx| {
                seen.borrow_mut().push((chosen.clone(), effort.clone()));
                this.update(cx, |this, cx| {
                    this.chosen = chosen;
                    this.effort = effort;
                    cx.notify();
                })
                .ok();
            });
        div().size_full().p(px(16.)).child(choice)
    }
}

fn host(cx: &mut TestAppContext, chosen: Chosen) -> (Entity<Host>, &mut VisualTestContext, Seen) {
    host_with(cx, chosen, models())
}

fn host_with(
    cx: &mut TestAppContext,
    chosen: Chosen,
    models: Vec<ModelEntry>,
) -> (Entity<Host>, &mut VisualTestContext, Seen) {
    init(cx);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let given = seen.clone();
    let (view, cx) = cx.add_window_view(move |_, _| Host {
        chosen,
        effort: None,
        picked: false,
        models,
        seen: given,
    });
    cx.simulate_resize(size(px(900.), px(700.)));
    cx.update(|window, cx| window.render_frame(cx));
    (view, cx, seen)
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

fn open(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.click("judge-model", cx));
    advance(cx, ENTER * 2);
}

/// Looks at the models of `provider`, in the open panel.
fn look_at(provider: &str, cx: &mut VisualTestContext) {
    let id = format!("judge-provider-{provider}");
    cx.update(|window, cx| window.click(id, cx));
    advance(cx, PANEL * 2);
}

#[gpui_kit::test]
fn a_model_choice_opens_on_the_recommended_model_selected(cx: &mut TestAppContext) {
    let (_, cx, seen) = host(cx, Chosen::First);
    assert_eq!(
        label("judge-model", cx).as_deref(),
        Some("Claude · Opus · high"),
        "nothing chosen: the recommended model is the one that applies"
    );
    assert_eq!(
        label("judge-cost", cx).as_deref(),
        Some("Each decision is a turn of this model, on your own quota.")
    );
    open(cx);
    // The recommended one is chosen and marked; no row is the rule.
    cx.update(|window, _| {
        assert_eq!(
            window.find("judge-model-claude-opus").selected(),
            Some(true)
        );
        assert!(window.try_find("judge-model-first").is_none());
    });
    look_at("codex", cx);
    cx.update(|window, cx| window.click("judge-model-codex-gpt-5", cx));
    assert_eq!(
        seen.borrow().last(),
        Some(&(Chosen::Model("codex".into(), Some("gpt-5".into())), None))
    );
    advance(cx, PANEL * 2);
    assert_eq!(
        label("judge-model", cx).as_deref(),
        Some("Codex · GPT-5 · medium")
    );
    assert_eq!(pending_frames(cx), 0);
}

#[gpui_kit::test]
fn choosing_the_recommended_model_back_clears_the_choice(cx: &mut TestAppContext) {
    let (_, cx, seen) = host(cx, Chosen::Model("claude".into(), Some("haiku".into())));
    open(cx);
    cx.update(|window, cx| window.click("judge-model-claude-opus", cx));
    assert_eq!(
        seen.borrow().last(),
        Some(&(Chosen::First, None)),
        "the recommended one is no choice: it keeps following the provider"
    );
    advance(cx, PANEL * 2);
    assert_eq!(
        label("judge-model", cx).as_deref(),
        Some("Claude · Opus · high")
    );
}

#[gpui_kit::test]
fn a_model_choice_has_no_none_entry(cx: &mut TestAppContext) {
    let (_, cx, _) = host(cx, Chosen::Model("claude".into(), Some("haiku".into())));
    open(cx);
    let options: Vec<String> = cx.update(|window, _| {
        ["claude-opus", "claude-haiku"]
            .iter()
            .map(|key| {
                window
                    .find(format!("judge-model-{key}"))
                    .label()
                    .unwrap()
                    .to_owned()
            })
            .collect()
    });
    for option in &options {
        assert!(
            !option.to_lowercase().contains("none") && !option.starts_with("No "),
            "{option}"
        );
    }
    cx.update(|window, _| {
        assert!(window.try_find("judge-model-none").is_none());
        assert!(window.try_find_by_label("None").is_none());
    });
}

#[gpui_kit::test]
fn the_picked_mark_fades_away_once_seen(cx: &mut TestAppContext) {
    let (view, cx, _) = host(cx, Chosen::Model("claude".into(), Some("haiku".into())));
    view.update(cx, |host, cx| {
        host.picked = true;
        cx.notify();
    });
    advance(cx, PANEL * 2);
    assert_eq!(label("judge-picked-mark", cx).as_deref(), Some("picked"));
    view.update(cx, |host, cx| {
        host.picked = false;
        cx.notify();
    });
    advance(cx, PANEL / 3);
    assert!(shown("judge-picked", cx), "it fades, not vanishes");
    advance(cx, PANEL);
    assert!(!shown("judge-picked", cx));
    assert_eq!(pending_frames(cx), 0);
}

/// A compact choice on a line a switch already names: no words of its own, still named.
struct Bare;

impl Render for Bare {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(700.)).p(px(16.)).flex().child(
            ModelChoice::new("judge", "Model", Chosen::First)
                .inherited("Opus for Claude")
                .models(models())
                .hint("Which model")
                .compact()
                .unlabelled("Bugs model"),
        )
    }
}

#[gpui_kit::test]
fn a_compact_model_choice_without_label_keeps_its_accessible_name(cx: &mut TestAppContext) {
    init(cx);
    let (_, cx) = cx.add_window_view(|_, _| Bare);
    cx.update(|window, cx| window.render_frame(cx));
    cx.update(|window, _| {
        assert_eq!(window.find("judge").label(), Some("Bugs model"));
        assert!(window.try_find("judge-label").is_none(), "no label drawn");
        assert!(window.try_find("judge-hint").is_none(), "nor its hint");
        // Its select is at the left edge of the line: no empty element grew before it.
        assert_eq!(
            window.find("judge-model").bounds().origin.x,
            window.find("judge").bounds().origin.x
        );
    });
}

/// Chooses `level` at the foot of the panel, which it opens and closes.
fn choose_effort(level: &str, cx: &mut VisualTestContext) {
    open(cx);
    let key = format!("judge-effort-{level}");
    cx.update(|window, cx| window.click(key, cx));
    advance(cx, PANEL * 2);
    cx.simulate_keystrokes("escape");
    advance(cx, PANEL * 2);
}

#[gpui_kit::test]
fn choosing_the_recommended_effort_back_clears_the_choice(cx: &mut TestAppContext) {
    let (_, cx, seen) = host(cx, Chosen::First);
    choose_effort("low", cx);
    assert_eq!(
        seen.borrow().last(),
        Some(&(Chosen::Model("claude".into(), None), Some("low".into())))
    );
    // The model that applies, with the effort it proposes: nothing is chosen any more.
    choose_effort("high", cx);
    assert_eq!(seen.borrow().last(), Some(&(Chosen::First, None)));
    assert_eq!(
        label("judge-model", cx).as_deref(),
        Some("Claude · Opus · high")
    );
}

#[gpui_kit::test]
fn the_model_that_applies_named_with_its_effort_back_clears(cx: &mut TestAppContext) {
    let (_, cx, seen) = host(cx, Chosen::Model("claude".into(), Some("opus".into())));
    choose_effort("low", cx);
    choose_effort("high", cx);
    assert_eq!(seen.borrow().last(), Some(&(Chosen::First, None)));
}

#[gpui_kit::test]
fn the_recommended_effort_of_another_model_keeps_its_model(cx: &mut TestAppContext) {
    let (_, cx, seen) = host(cx, Chosen::Model("codex".into(), Some("gpt-5".into())));
    choose_effort("low", cx);
    choose_effort("medium", cx);
    assert_eq!(
        seen.borrow().last(),
        Some(&(Chosen::Model("codex".into(), Some("gpt-5".into())), None)),
        "a model that does not apply stays chosen with the effort it proposes"
    );
}

#[gpui_kit::test]
fn with_no_recommended_entry_the_first_model_applies(cx: &mut TestAppContext) {
    let models = vec![
        ModelEntry::new("claude", "Claude", Some("opus".into()), "Opus")
            .efforts(["low", "high"])
            .proposes("high"),
        ModelEntry::new("codex", "Codex", Some("gpt-5".into()), "GPT-5"),
    ];
    let (_, cx, seen) = host_with(cx, Chosen::First, models);
    assert_eq!(
        label("judge-model", cx).as_deref(),
        Some("Claude · Opus · high"),
        "the first one applies when the screen marks nothing"
    );
    choose_effort("low", cx);
    assert_eq!(
        seen.borrow().last(),
        Some(&(
            Chosen::Model("claude".into(), Some("opus".into())),
            Some("low".into())
        ))
    );
    choose_effort("high", cx);
    assert_eq!(seen.borrow().last(), Some(&(Chosen::First, None)));
}

#[gpui_kit::test]
fn the_recommended_entry_given_first_is_the_one_selected(cx: &mut TestAppContext) {
    // The provider that applies, its models not known yet, before another provider's
    // recommended model: the select opens on it, never on the other provider's.
    let models = vec![
        ModelEntry::new("claude", "Claude", None, "Models not known yet").recommended(),
        ModelEntry::new("codex", "Codex", Some("gpt-5".into()), "GPT-5").recommended(),
    ];
    let (_, cx, seen) = host_with(cx, Chosen::First, models);
    assert_eq!(
        label("judge-model", cx).as_deref(),
        Some("Claude · Models not known yet")
    );
    open(cx);
    look_at("codex", cx);
    cx.update(|window, cx| window.click("judge-model-codex-gpt-5", cx));
    assert_eq!(
        seen.borrow().last(),
        Some(&(Chosen::Model("codex".into(), None), None))
    );
}

#[gpui_kit::test]
fn a_recommended_entry_may_say_for_what(cx: &mut TestAppContext) {
    let models = vec![
        ModelEntry::new("claude", "Claude", Some("opus".into()), "Opus")
            .recommended_as("recommended for Claude"),
        ModelEntry::new("codex", "Codex", Some("gpt-5".into()), "GPT-5")
            .recommended_as("recommended for Codex"),
    ];
    let (_, cx, seen) = host_with(cx, Chosen::First, models);
    open(cx);
    assert_eq!(
        label("judge-model-claude-opus-note", cx).as_deref(),
        Some("recommended for Claude")
    );
    look_at("codex", cx);
    // It is recommended all the same: chosen, it reports its provider with no model.
    cx.update(|window, cx| window.click("judge-model-codex-gpt-5", cx));
    assert_eq!(
        seen.borrow().last(),
        Some(&(Chosen::Model("codex".into(), None), None))
    );
}

#[gpui_kit::test]
fn a_choice_that_is_no_model_comes_before_them(cx: &mut TestAppContext) {
    struct Inherits(Chosen);
    impl Render for Inherits {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let this = cx.entity().downgrade();
            div().size_full().p(px(16.)).child(
                ModelChoice::new("judge", "Model", self.0.clone())
                    .inherited("Opus for Claude")
                    .choice("own", "Each its own", "Nothing is shared.")
                    .models(models())
                    .on_choose(move |chosen, _, _, cx| {
                        this.update(cx, |this, cx| {
                            this.0 = chosen;
                            cx.notify();
                        })
                        .ok();
                    }),
            )
        }
    }
    init(cx);
    let (view, cx) = cx.add_window_view(|_, _| Inherits(Chosen::First));
    cx.simulate_resize(size(px(900.), px(700.)));
    cx.update(|window, cx| window.render_frame(cx));
    assert_eq!(label("judge-model", cx).as_deref(), Some("As in Settings"));
    open(cx);
    assert_eq!(
        label("judge-no-effort", cx).as_deref(),
        Some("It follows the model.")
    );
    // The keys go through them as through the models.
    cx.simulate_keystrokes("down enter");
    advance(cx, PANEL * 2);
    assert_eq!(
        view.read_with(cx, |this, _| this.0.clone()),
        Chosen::Choice("own".into())
    );
    assert_eq!(label("judge-model", cx).as_deref(), Some("Each its own"));
    cx.simulate_keystrokes("down enter");
    advance(cx, PANEL * 2);
    assert_eq!(
        view.read_with(cx, |this, _| this.0.clone()),
        Chosen::Model("claude".into(), None)
    );
    cx.update(|window, cx| window.click("judge-model-first", cx));
    assert_eq!(view.read_with(cx, |this, _| this.0.clone()), Chosen::First);
}
