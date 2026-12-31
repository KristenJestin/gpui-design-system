//! `ModelChoice`: the one way to choose a model, with its label, its cost and its marks. It holds
//! a [`ModelPicker`], as wide as its words, on a line of a card too
//! ([`compact`](ModelChoice::compact)). There is never a row named "default": it opens on the value
//! that applies, selected as if chosen and marked `recommended`, and choosing it back clears the
//! choice. A choice that is not a model comes before the models. "No model" is never an entry: a
//! feature is turned off by its switch.
//!
//! The kit knows no provider: the screen gives the models the application knows ([`ModelEntry`]).

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, Styled, TestSupportExt, Window, div, px,
};

use crate::a11y::Says as _;
use crate::field::Field;
use crate::icons::Icon;
use crate::interact::fade;
use crate::look::{Shaped as _, Surface};
use crate::model_picker::{ModelPicker, ModelProvider, ModelWords};
use crate::motion::PANEL;
use crate::select::SelectOption;
use crate::space;
use crate::theme::palette;
use crate::tokens::Round;
use crate::typography::{FontRole, Type as _, widened};

/// The widest the picker grows on a line of a card.
const COMPACT: f32 = 360.;
/// The width of the `picked` mark.
const MARK: f32 = 52.;

/// A model the screen offers: its provider (its key and its name) and the model (`None` while the
/// provider's models are not known), with the efforts it takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelEntry {
    pub(crate) provider: SharedString,
    pub(crate) provider_title: SharedString,
    pub(crate) model: Option<SharedString>,
    pub(crate) name: SharedString,
    pub(crate) efforts: Vec<SharedString>,
    /// What each effort is called.
    effort_titles: Vec<SharedString>,
    pub(crate) recommended: bool,
    pub(crate) mark: Option<SharedString>,
    pub(crate) proposes: Option<SharedString>,
    pub(crate) maker: Option<(SharedString, Option<Icon>)>,
    /// Why it cannot be chosen here.
    pub(crate) taken: Option<SharedString>,
    /// It is not offered: only what is chosen says it.
    pub(crate) unlisted: bool,
}

impl ModelEntry {
    pub fn new(
        provider: impl Into<SharedString>,
        provider_title: impl Into<SharedString>,
        model: Option<SharedString>,
        name: impl Into<SharedString>,
    ) -> Self {
        Self {
            provider: provider.into(),
            provider_title: provider_title.into(),
            model,
            name: name.into(),
            efforts: Vec::new(),
            effort_titles: Vec::new(),
            recommended: false,
            mark: None,
            proposes: None,
            maker: None,
            taken: None,
            unlisted: false,
        }
    }

    /// The model the provider takes when none is named: it is marked `recommended`, and choosing
    /// it reports the provider with no model, so that the choice keeps following the provider.
    pub fn recommended(mut self) -> Self {
        self.recommended = true;
        self
    }

    /// Recommended, its mark in the screen's own words where `recommended` alone would not say
    /// for what (`recommended for <case>`).
    pub fn recommended_as(mut self, mark: impl Into<SharedString>) -> Self {
        self.recommended = true;
        self.mark = Some(mark.into());
        self
    }

    /// The effort this model runs with when none is chosen: marked `recommended` among its
    /// efforts, and choosing it reports no effort.
    pub fn proposes(mut self, effort: impl Into<SharedString>) -> Self {
        self.proposes = Some(effort.into());
        self
    }

    pub fn efforts(mut self, efforts: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.efforts = efforts.into_iter().map(Into::into).collect();
        self.effort_titles = self.efforts.clone();
        self
    }

    /// The efforts by the names `title` gives them (`High` for `high`), their keys unchanged. Said
    /// after [`efforts`](Self::efforts).
    pub fn efforts_titled(mut self, title: impl Fn(&str) -> SharedString) -> Self {
        self.effort_titles = self.efforts.iter().map(|level| title(level)).collect();
        self
    }

    /// Who makes it, where its provider offers those of several: the maker's name at the end of
    /// its line, and its mark before the model's name. A maker with no mark has its name alone.
    pub fn maker(mut self, name: impl Into<SharedString>, mark: Option<Icon>) -> Self {
        self.maker = Some((name.into(), mark));
        self
    }

    /// It is there and cannot be chosen, greyed, `word` saying why at the end of its line (`In the
    /// list`, where each line of a list chooses another model).
    pub fn taken(mut self, word: impl Into<SharedString>) -> Self {
        self.taken = Some(word.into());
        self
    }

    pub(crate) fn own(mut self) -> Self {
        self.unlisted = true;
        self
    }

    /// Its efforts, each with what it is called.
    pub(crate) fn levels(&self) -> Vec<(SharedString, SharedString)> {
        let titles = self.effort_titles.iter().cloned();
        self.efforts.iter().cloned().zip(titles).collect()
    }

    /// Whether it stands for `model` of `provider`: a recommended model stands for none named.
    pub(crate) fn is(&self, provider: &str, model: Option<&str>) -> bool {
        self.provider == provider
            && (self.model.as_deref() == model || (self.recommended && model.is_none()))
    }

    /// What choosing it reports.
    pub(crate) fn chosen(&self) -> Chosen {
        let model = self.model.clone().filter(|_| !self.recommended);
        Chosen::Model(self.provider.clone(), model)
    }
}

/// What is chosen: the first option (As in Settings), or, with `follows`, nothing (the first
/// recommended model applies), a choice that is not a model, by its key, or a provider's model
/// (`None` its recommended one).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Chosen {
    First,
    Choice(SharedString),
    Model(SharedString, Option<SharedString>),
}

type OnChoose = Rc<dyn Fn(Chosen, Option<SharedString>, &mut Window, &mut App) + 'static>;

/// The first option: the rule of a screen that inherits Settings' value, and what it gives today.
#[derive(Clone)]
struct First {
    title: SharedString,
    gives: SharedString,
}

#[derive(IntoElement)]
pub struct ModelChoice {
    id: ElementId,
    label: SharedString,
    effort: Option<SharedString>,
    first: Option<First>,
    follows: bool,
    choices: Vec<SelectOption>,
    models: Vec<ModelEntry>,
    /// The picker as the application set it, its models and its effort aside.
    picker: ModelPicker,
    picked: bool,
    compact: bool,
    name: Option<SharedString>,
    hint: Option<SharedString>,
    cost: Option<SharedString>,
    disabled: bool,
    on_choose: Option<OnChoose>,
}

impl ModelChoice {
    /// The choice `id`: its button `<id>-model`, the parts of its panel as a [`ModelPicker`]'s of
    /// that id (what is no model is `<id>-model-<key>`), the mark `<id>-picked`, the cost line
    /// `<id>-cost`.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        chosen: Chosen,
    ) -> Self {
        let id = id.into();
        Self {
            picker: ModelPicker::new(id.clone(), chosen),
            id: ElementId::Name(id),
            label: label.into(),
            effort: None,
            first: None,
            follows: false,
            choices: Vec::new(),
            models: Vec::new(),
            picked: false,
            compact: false,
            name: None,
            hint: None,
            cost: None,
            disabled: false,
            on_choose: None,
        }
    }

    /// Nothing chosen is a rule: the first recommended model applies (the first model when none
    /// is marked), selected and marked, and choosing it back, or its proposed effort back,
    /// reports `Chosen::First`, the choice cleared.
    pub fn follows(mut self) -> Self {
        self.follows = true;
        self
    }

    /// Where a value is inherited: the first option is `As in Settings`, its second line what it
    /// gives.
    pub fn inherited(mut self, gives: impl Into<SharedString>) -> Self {
        self.first = Some(First {
            title: "As in Settings".into(),
            gives: gives.into(),
        });
        self
    }

    /// A choice that is not a model (a summary written by the conversation itself), before the
    /// models.
    pub fn choice(
        mut self,
        key: impl Into<SharedString>,
        title: impl Into<SharedString>,
        line: impl Into<SharedString>,
    ) -> Self {
        self.choices
            .push(SelectOption::new(key, title).line(line.into()));
        self
    }

    pub fn models(mut self, models: impl IntoIterator<Item = ModelEntry>) -> Self {
        self.models = models.into_iter().collect();
        self
    }

    /// [`ModelPicker::providers`].
    pub fn providers(mut self, providers: impl IntoIterator<Item = ModelProvider>) -> Self {
        self.picker = self.picker.providers(providers);
        self
    }

    /// [`ModelPicker::words`].
    pub fn words(mut self, words: ModelWords) -> Self {
        self.picker = self.picker.words(words);
        self
    }

    /// [`ModelPicker::account`].
    pub fn account(mut self, account: Option<SharedString>) -> Self {
        self.picker = self.picker.account(account);
        self
    }

    /// [`ModelPicker::on_account`].
    pub fn on_account(
        mut self,
        f: impl Fn(SharedString, Option<SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.picker = self.picker.on_account(f);
        self
    }

    /// [`ModelPicker::on_see`].
    pub fn on_see(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.picker = self.picker.on_see(f);
        self
    }

    /// The effort chosen with the model, `None` for the one it proposes.
    pub fn effort(mut self, effort: Option<SharedString>) -> Self {
        self.effort = effort;
        self
    }

    /// The application picked the model chosen, and the user has not seen its notice yet.
    pub fn picked(mut self, picked: bool) -> Self {
        self.picked = picked;
        self
    }

    /// A line of a card: the label on the left, one line under it, the picker on the right, as wide
    /// as its words.
    pub fn compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// A compact choice on a line whose own words already name it (a switch's label): it draws
    /// neither its label nor its hint, only its picker, and `name` is the accessible name of
    /// `<id>`. Of no effect on a choice that is not compact.
    pub fn unlabelled(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// The line under the label of a compact choice, `<id>-hint`.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// What the model costs, one line under it.
    pub fn cost(mut self, cost: impl Into<SharedString>) -> Self {
        self.cost = Some(cost.into());
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with what is chosen and its effort, when it changes.
    pub fn on_choose(
        mut self,
        f: impl Fn(Chosen, Option<SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_choose = Some(Rc::new(f));
        self
    }
}

fn part(id: &ElementId, name: &str) -> SharedString {
    format!("{id}-{name}").into()
}

/// `content` beside its sibling, unfolding to `width` and fading in while `present`, folding
/// away and fading out when not: nothing at all once it is gone.
fn beside(
    id: SharedString,
    present: bool,
    width: f32,
    content: AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let t = fade(ElementId::Name(id.clone()), present, PANEL, window, cx);
    if t == 0.0 && !present {
        return div().hidden().into_any_element();
    }
    div()
        .id(ElementId::Name(id))
        .flex_none()
        .overflow_hidden()
        .w(px((width + f32::from(space::SM)) * t))
        .opacity(t)
        .child(
            div()
                .pl(space::step(space::SM))
                .w(px(width + f32::from(space::SM)))
                .child(content),
        )
        .test_support()
        .into_any_element()
}

impl RenderOnce for ModelChoice {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let id = self.id.clone();
        let mut before = Vec::new();
        if let Some(first) = self.first {
            let option = SelectOption::new("first", first.title).line(first.gives);
            before.push((Chosen::First, option));
        }
        before.extend(
            self.choices
                .into_iter()
                .map(|choice| (Chosen::Choice(choice.key()), choice)),
        );
        let model = self
            .picker
            .in_choice(self.compact.then_some(px(COMPACT)))
            .follows(self.follows)
            .before(before)
            .models(self.models)
            .effort(self.effort)
            .disabled(self.disabled)
            .take_on_choose(self.on_choose);
        let mark = div()
            .id(ElementId::Name(part(&id, "picked-mark")))
            .says("picked")
            .px(space::step(space::SM))
            .py(space::step(space::XS))
            .surface(Surface::new(Round::Small.or(px(6.))).fill(p.card2))
            .text_in(FontRole::Ui, 11.5)
            .text_color(p.mute)
            .child("picked")
            .test_support();
        let row = div()
            .flex()
            .items_center()
            .min_w_0()
            .when(!self.compact, |d| d.w_full())
            .child(div().min_w_0().child(model))
            .child(beside(
                part(&id, "picked"),
                self.picked,
                widened(MARK, FontRole::Ui, 11.5),
                mark.into_any_element(),
                window,
                cx,
            ));
        let cost = self.cost.clone().map(|cost| {
            div()
                .id(ElementId::Name(part(&id, "cost")))
                .says(cost.clone())
                .pt(space::step(space::SM))
                .text_in(FontRole::Ui, 12.)
                .text_color(p.faint)
                .child(cost)
                .test_support()
        });
        if self.compact
            && let Some(name) = self.name.clone()
        {
            return div()
                .id(id)
                .named(Role::Group, name)
                .flex()
                .flex_col()
                .child(div().flex().items_center().child(row))
                .children(cost)
                .test_support()
                .into_any_element();
        }
        if self.compact {
            let words = div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .id(ElementId::Name(part(&id, "label")))
                        .says(self.label.clone())
                        .text_in(FontRole::Ui, 13.)
                        .medium()
                        .text_color(p.text)
                        .child(self.label.clone())
                        .test_support(),
                )
                .children(self.hint.clone().map(|hint| {
                    div()
                        .id(ElementId::Name(part(&id, "hint")))
                        .says(hint.clone())
                        .text_in(FontRole::Ui, 12.)
                        .text_color(p.faint)
                        .child(hint)
                        .test_support()
                }));
            return div()
                .id(id)
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(space::step(space::MD))
                        .child(words)
                        .child(row),
                )
                .children(cost)
                .test_support()
                .into_any_element();
        }
        div()
            .id(id.clone())
            .flex()
            .flex_col()
            .child(Field::new(part(&id, "field"), self.label.clone(), row))
            .children(cost)
            .test_support()
            .into_any_element()
    }
}
