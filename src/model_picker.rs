//! `ModelPicker`: the provider, its model, the effort and the account in one control. Closed it is
//! one button that says them; open, a search over everything offered, the providers by their marks
//! beside the models of the one looked at, and the effort at the foot.
//!
//! - A provider that cannot be used stays in sight, paler, and says why in place of its models
//!   ([`ModelProvider::lacks`]).
//! - A provider with two accounts or more says the one that applies at the right of its name; its
//!   list takes the place of the models. With one account nothing is said of it.
//! - Looking at a provider chooses nothing: only a model does. The effort one had stays when the new
//!   model has it, else the one that model proposes applies.
//! - Up and Down go from line to line, from the search field too, and Enter takes the one they are
//!   on; on the one already chosen, or on none, it closes the panel. So do Escape and a click
//!   outside.
//!
//! The kit knows no provider, no model and no mark: the application gives them all, and the words
//! ([`ModelWords`]).

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::base::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, ElementId, Entity, FocusHandle,
    Focusable as _, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels,
    RenderOnce, Role, ScrollHandle, SharedString, StatefulInteractiveElement, Styled,
    TestSupportExt, Window, canvas, div, px,
};

use crate::a11y::Says as _;
use crate::button::{Button, tipped};
use crate::color::mix;
use crate::dropdown::{Align, Handler, Width, list_overlay};
use crate::field::follow_theme;
use crate::icons::{Icon, icon};
use crate::interact::{fade, hoverable, selectable};
use crate::look::{Shaped as _, Surface, look};
use crate::model_choice::{Chosen, ModelEntry};
use crate::motion::{ENTER, HOVER, Motion};
use crate::reveal::changed;
use crate::scroll_area::ScrollArea;
use crate::search_field::SearchField;
use crate::segmented::Segmented;
use crate::select::SelectOption;
use crate::theme::{Palette, palette};
use crate::tokens::{Round, hover_over, paint, tokens};
use crate::typography::{FontRole, Type as _, room};

/// How wide the panel is, less in a narrow window.
const PANEL_WIDTH: f32 = 380.;
/// The space inside the panel, and between its parts.
const INSIDE: f32 = 4.;
const BETWEEN: f32 = 8.;
/// What the panel's own frame takes on each side: its padding and [`INSIDE`].
const FRAME: f32 = 4. + INSIDE;
/// The height of the providers and their models, and the least they keep in a short window.
const BODY: f32 = 268.;
const LEAST_BODY: f32 = 124.;
/// The height of the effort's part.
const FOOT: f32 = 76.;
/// The side of a provider in the column of their marks.
const SIDE: f32 = 40.;
/// The height of the line above the models.
const HEAD: f32 = 32.;
/// The space between two lines that can be touched.
const APART: f32 = 2.;
/// The least height of a line, and of one with a second line under its words.
const ROW: f32 = 36.;
const TALL_ROW: f32 = 46.;
/// How far a provider that cannot be used is faded.
const LOST: f32 = 0.42;
/// The height of the button inside a composer.
const TRIGGER: f32 = 28.;

/// A sentence with a hole: what fills it.
pub type Said = Rc<dyn Fn(&str) -> SharedString>;

/// What the picker says, in the application's words; the default is in English.
#[derive(Clone)]
pub struct ModelWords {
    /// While nothing is chosen.
    pub choose: SharedString,
    /// The search field.
    pub find: SharedString,
    pub none_found: SharedString,
    /// Beside the model that applies when none is named.
    pub recommended: SharedString,
    /// Above the efforts, with no model to name, and with its name.
    pub effort: SharedString,
    pub effort_of: Said,
    /// Beside it: the effort is the one its model proposes, or the one it proposes.
    pub as_recommended: SharedString,
    pub is_recommended: Said,
    /// In place of the efforts: the model has none, or it is chosen with the model.
    pub no_effort: SharedString,
    pub follows: SharedString,
    /// The account's word, to a pointer that rests on it, and above their list.
    pub account: SharedString,
    pub accounts_of: Said,
    /// The button under why a provider cannot be used.
    pub see: SharedString,
    /// Beside a model found by a search, whose mark is its maker's: the provider it is in.
    pub within: Said,
}

impl Default for ModelWords {
    fn default() -> Self {
        Self {
            choose: "Choose a model".into(),
            find: "Find a model".into(),
            none_found: "No model by that name.".into(),
            recommended: "recommended".into(),
            effort: "Effort".into(),
            effort_of: Rc::new(|model| format!("Effort of {model}").into()),
            as_recommended: "as recommended".into(),
            is_recommended: Rc::new(|effort| format!("{effort} is recommended").into()),
            no_effort: "None to choose".into(),
            follows: "It follows the model.".into(),
            account: "Its account".into(),
            accounts_of: Rc::new(|provider| format!("{provider} account").into()),
            see: "See why".into(),
            within: Rc::new(|provider| format!("in {provider}").into()),
        }
    }
}

/// An account of a provider: its key, how it is shown, and what is left of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelAccount {
    key: SharedString,
    title: SharedString,
    line: SharedString,
    mark: Option<SharedString>,
    off: bool,
    full: Option<SharedString>,
}

impl ModelAccount {
    pub fn new(
        key: impl Into<SharedString>,
        title: impl Into<SharedString>,
        line: impl Into<SharedString>,
    ) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            line: line.into(),
            mark: None,
            off: false,
            full: None,
        }
    }

    /// The one that applies when none is named, with the mark that says so: choosing it reports
    /// none.
    pub fn applies(mut self, mark: impl Into<SharedString>) -> Self {
        self.mark = Some(mark.into());
        self
    }

    /// It cannot be chosen, its line saying why.
    pub fn off(mut self) -> Self {
        self.off = true;
        self
    }

    /// Nothing is left of it for now: it can be chosen, and `said` (`Work, at its limit`) is what
    /// stands beside its provider's name then.
    pub fn full(mut self, said: impl Into<SharedString>) -> Self {
        self.full = Some(said.into());
        self
    }
}

/// A provider of models: its mark, the application's own file, and its accounts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelProvider {
    key: SharedString,
    title: SharedString,
    mark: Option<Icon>,
    lacks: Option<(SharedString, SharedString)>,
    accounts: Vec<ModelAccount>,
}

impl ModelProvider {
    pub fn new(key: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            mark: None,
            lacks: None,
            accounts: Vec::new(),
        }
    }

    pub fn mark(mut self, mark: Icon) -> Self {
        self.mark = Some(mark);
        self
    }

    /// It cannot be used: `state` with its name on its mark (`Claude, off`), `why` in place of its
    /// models.
    pub fn lacks(mut self, state: impl Into<SharedString>, why: impl Into<SharedString>) -> Self {
        self.lacks = Some((state.into(), why.into()));
        self
    }

    /// Its accounts: said and chosen here once there are two, by [`ModelPicker::on_account`].
    pub fn accounts(mut self, accounts: impl IntoIterator<Item = ModelAccount>) -> Self {
        self.accounts = accounts.into_iter().collect();
        self
    }
}

type OnChoose = Rc<dyn Fn(Chosen, Option<SharedString>, &mut Window, &mut App)>;
type OnAccount = Rc<dyn Fn(SharedString, Option<SharedString>, &mut Window, &mut App)>;

/// How the closed button is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    /// Words alone, in a composer.
    Quiet,
    /// A field as wide as its words, at most its column.
    Field,
    /// A field as wide as its words, at most this.
    Fit(Pixels),
}

#[derive(IntoElement)]
pub struct ModelPicker {
    /// The ids of the parts start with it; the button's is `trigger`.
    id: SharedString,
    trigger: ElementId,
    shape: Shape,
    chosen: Chosen,
    effort: Option<SharedString>,
    account: Option<SharedString>,
    /// An effort its model does not offer is shown as it is.
    keeps_effort: bool,
    follows: bool,
    before: Vec<(Chosen, SelectOption)>,
    models: Vec<ModelEntry>,
    providers: Vec<ModelProvider>,
    words: ModelWords,
    disabled: bool,
    on_choose: Option<OnChoose>,
    on_account: Option<OnAccount>,
    on_see: Option<Handler>,
}

impl ModelPicker {
    /// The picker `id`: its panel `<id>-menu`, its search field `<id>-search`, each provider
    /// `<id>-provider-<key>`, each model `<id>-model-<provider>-<model>`, each effort
    /// `<id>-effort-<level>`, the account's word `<id>-account` and each account
    /// `<id>-account-<key>`.
    pub fn new(id: impl Into<SharedString>, chosen: Chosen) -> Self {
        let id = id.into();
        Self {
            trigger: ElementId::Name(id.clone()),
            id,
            shape: Shape::Quiet,
            chosen,
            effort: None,
            account: None,
            keeps_effort: false,
            follows: false,
            before: Vec::new(),
            models: Vec::new(),
            providers: Vec::new(),
            words: ModelWords::default(),
            disabled: false,
            on_choose: None,
            on_account: None,
            on_see: None,
        }
    }

    /// The button of a [`ModelChoice`](crate::ModelChoice), `<id>-model`: a field.
    pub(crate) fn in_choice(mut self, widest: Option<Pixels>) -> Self {
        self.trigger = ElementId::Name(self.part("model"));
        self.shape = widest.map_or(Shape::Field, Shape::Fit);
        self.keeps_effort = true;
        self
    }

    pub(crate) fn follows(mut self, follows: bool) -> Self {
        self.follows = follows;
        self
    }

    /// What can be chosen that is no model, before them all.
    pub(crate) fn before(mut self, before: Vec<(Chosen, SelectOption)>) -> Self {
        self.before = before;
        self
    }

    /// The models, in the order they are offered.
    pub fn models(mut self, models: impl IntoIterator<Item = ModelEntry>) -> Self {
        self.models = models.into_iter().collect();
        self
    }

    /// The providers, in the order of their marks, those that cannot be used included. Without
    /// them they are the models' own, with no mark and no account.
    pub fn providers(mut self, providers: impl IntoIterator<Item = ModelProvider>) -> Self {
        self.providers = providers.into_iter().collect();
        self
    }

    pub fn words(mut self, words: ModelWords) -> Self {
        self.words = words;
        self
    }

    /// The effort chosen with the model, `None` for the one it proposes.
    pub fn effort(mut self, effort: Option<SharedString>) -> Self {
        self.effort = effort;
        self
    }

    /// The account chosen of the chosen model's provider, by its key; `None` for the one that
    /// applies.
    pub fn account(mut self, account: Option<SharedString>) -> Self {
        self.account = account;
        self
    }

    /// Faded, and it does not open. While it is open (what was chosen is being saved), its panel
    /// stays as it is and takes nothing.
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

    /// The account is chosen here too: called with the provider and one of its accounts, `None`
    /// for the one that applies. One chosen for a provider whose models are only looked at is said
    /// once one of them is chosen, after it.
    pub fn on_account(
        mut self,
        f: impl Fn(SharedString, Option<SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_account = Some(Rc::new(f));
        self
    }

    /// Under why a provider cannot be used, a button that leads where it is set up; the panel
    /// closes.
    pub fn on_see(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_see = Some(Rc::new(f));
        self
    }

    pub(crate) fn take_on_choose(mut self, f: Option<OnChoose>) -> Self {
        self.on_choose = f;
        self
    }

    fn part(&self, name: &str) -> SharedString {
        format!("{}-{name}", self.id).into()
    }
}

/// What the picker remembers between frames.
struct Panel {
    open: bool,
    fade: Motion,
    button: Rc<Cell<Bounds<Pixels>>>,
    /// The button's focus, and the panel's.
    outside: FocusHandle,
    inside: FocusHandle,
    /// What had the keyboard as it opened.
    before: Option<FocusHandle>,
    search: Entity<InputState>,
    query: SharedString,
    scroll: ScrollHandle,
    /// The list has just opened and is to be scrolled to the chosen model.
    reveal: bool,
    /// The provider looked at, when it is not the chosen model's.
    at: Option<SharedString>,
    /// Its accounts are in the place of its models.
    accounts: bool,
    /// The accounts chosen for providers whose models are only looked at.
    waiting: HashMap<SharedString, SharedString>,
    /// The line the keys are on.
    active: Option<usize>,
}

impl Panel {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            open: false,
            fade: Motion::settled(0.0),
            button: Rc::default(),
            outside: cx.focus_handle(),
            inside: cx.focus_handle(),
            before: None,
            search: cx.new(|cx| {
                let mut input = InputState::new(window, cx);
                follow_theme(&mut input, cx);
                input
            }),
            query: SharedString::default(),
            scroll: ScrollHandle::new(),
            reveal: false,
            at: None,
            accounts: false,
            waiting: HashMap::new(),
            active: None,
        }
    }

    fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = true;
        self.before = window.focused(cx);
        self.scroll = ScrollHandle::new();
        self.reveal = true;
        self.at = None;
        self.accounts = false;
        self.waiting.clear();
        self.active = None;
        self.query = SharedString::default();
        self.search.update(cx, |input, cx| input.clean(window, cx));
        window.focus(&self.search.focus_handle(cx), cx);
        cx.notify();
    }

    /// Closed: the keyboard goes back where it was, unless something took it meanwhile.
    fn hide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open = false;
        let before = self.before.take();
        if self.inside.contains_focused(window, cx) {
            window.focus(before.as_ref().unwrap_or(&self.outside), cx);
        }
        cx.notify();
    }

    /// Another list in the place of this one: it starts at its top, no line active.
    fn turn(&mut self, at: Option<SharedString>, accounts: bool, cx: &mut Context<Self>) {
        self.at = at;
        self.accounts = accounts;
        self.active = None;
        self.scroll = ScrollHandle::new();
        self.reveal = true;
        cx.notify();
    }
}

fn named(id: SharedString) -> ElementId {
    ElementId::Name(id)
}

/// A press on `element` leaves the keyboard where it is: the caret in the search field, or what had
/// the focus before the panel opened.
fn keeps_focus<E: InteractiveElement>(element: E) -> E {
    element.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
}

/// `value` as a part of an id.
pub(crate) fn key(value: &str) -> String {
    value.replace(['/', ' '], "-")
}

/// A mark on a square of `side` px, which it keeps when there is none, so that the words beside
/// it line up with the others'.
fn mark(mark: Option<Icon>, side: f32, ink: gpui_kit::Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(side))
        .children(mark.map(|mark| icon(mark).size(px(side)).text_color(ink)))
        .into_any_element()
}

/// One line of the panel's lists.
struct Line {
    id: SharedString,
    title: SharedString,
    /// Beside the title, in small.
    note: Option<(SharedString, bool)>,
    /// Under it, and whether it warns.
    under: Option<(SharedString, bool)>,
    /// At the end of the line.
    end: Option<SharedString>,
    /// Why it cannot be taken, past it.
    taken: Option<SharedString>,
    mark: Option<Option<Icon>>,
    chosen: bool,
    off: bool,
    pick: Handler,
}

impl Line {
    fn new(id: SharedString, title: SharedString, chosen: bool, pick: Handler) -> Self {
        Self {
            id,
            title,
            note: None,
            under: None,
            end: None,
            taken: None,
            mark: None,
            chosen,
            off: false,
            pick,
        }
    }

    fn draw(self, active: bool, p: Palette, window: &mut Window, cx: &mut App) -> AnyElement {
        let id = named(self.id.clone());
        let on_it = fade(
            named(format!("{}-active", self.id).into()),
            active,
            HOVER,
            window,
            cx,
        );
        let described: Vec<&str> = [
            self.note.as_ref().map(|(note, _)| note.as_ref()),
            self.under.as_ref().map(|(under, _)| under.as_ref()),
            self.end.as_deref(),
            self.taken.as_deref(),
        ]
        .into_iter()
        .flatten()
        .collect();
        let least = if self.under.is_some() { TALL_ROW } else { ROW };
        let item = div()
            .id(id)
            .named(Role::ListBoxOption, self.title.clone())
            .aria_selected(self.chosen || active)
            .toggled(self.chosen)
            .when(!described.is_empty(), |d| {
                d.aria_description(described.join(", "))
            })
            .flex_none()
            .w_full()
            .min_h(px(least))
            .px(px(10.))
            .py(px(5.))
            .flex()
            .items_center()
            .gap(px(10.));
        let item = match self.off {
            true => item.idle(true).opacity(0.6),
            false => {
                let pick = self.pick.clone();
                item.cursor_pointer()
                    .clicked(window, move |_, window, cx| pick(window, cx))
            }
        };
        let (hover_id, mark_id) = (
            named(format!("{}-hover", self.id).into()),
            named(format!("{}-mark", self.id).into()),
        );
        let over = hover_over(&p);
        // It reads on the fill of a line that is chosen, or that the pointer is on.
        let quiet = p.faint_over(1.);
        let off = self.off;
        // The line's description says them to a screen reader.
        let row = self.id.clone();
        let said = |name: &str, text: &SharedString| {
            div()
                .id(named(format!("{row}-{name}").into()))
                .says_again(text.clone())
        };
        let aside = |name: &str, text: SharedString| {
            said(name, &text)
                .flex_none()
                .text_lines(FontRole::Ui, 11.5, 17.)
                .text_color(quiet)
                .child(text)
                .test_support()
        };
        let end = self.end.map(|end| aside("end", end));
        let taken = self.taken.map(|taken| aside("taken", taken));
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_lines(FontRole::Ui, 13., 20.)
                            .text_color(p.text)
                            .child(self.title),
                    )
                    .children(self.note.map(|(note, chip)| {
                        said("note", &note)
                            .flex_none()
                            .text_lines(FontRole::Ui, 11.5, 16.)
                            .map(|d| match chip {
                                true => d
                                    .px(px(8.))
                                    .surface(Surface::full().fill(p.acc.opacity(0.24)))
                                    .text_color(p.text),
                                false => d.text_color(quiet),
                            })
                            .child(note)
                            .test_support()
                    })),
            )
            .children(self.under.map(|(under, warns)| {
                said("line", &under)
                    .text_lines(FontRole::Ui, 11.5, 17.)
                    .text_color(if warns { p.wait_ink() } else { quiet })
                    .child(under)
                    .test_support()
            }))
            .into_any_element();
        let glyph = self.mark;
        selectable(item, self.chosen, move |d, hover, on| {
            let hover = if off { 0. } else { hover.max(on_it) };
            crate::seen::note(&hover_id, hover);
            crate::seen::note(&mark_id, on);
            let fill = mix(over.opacity(hover), p.sel, on);
            d.surface(Surface::new(Round::Control.or(px(6.))).fill(fill))
                .children(glyph.map(|glyph| mark(glyph, 16., p.mute)))
                .child(words)
                .children(end)
                .children(taken)
                .when(on > 0., |d| {
                    // Its room comes and goes with it: what ends the other lines is at their edge.
                    let tick = icon(Icon::Check).size(px(14.)).text_color(p.text);
                    d.child(
                        div()
                            .flex_none()
                            .w(px(14. * on))
                            .ml(px(-10. * (1. - on)))
                            .overflow_hidden()
                            .opacity(on)
                            .child(tick),
                    )
                })
        })
        .into_any_element()
    }
}

/// Everything the panel is drawn from.
struct Seen {
    /// The model that applies, of `models`.
    shown: Option<usize>,
    /// Which model chosen back clears the choice.
    cleared: Option<usize>,
    /// The efforts it offers, and the one that applies.
    levels: Vec<(SharedString, SharedString)>,
    level: Option<usize>,
}

impl ModelPicker {
    /// The model `at` is what applies, with the efforts it offers.
    fn seen(&mut self) -> Seen {
        // A model chosen that is not offered (written by hand, or of a provider not ready) is
        // still shown.
        if let Chosen::Model(provider, model) = &self.chosen
            && !self.models.iter().any(|m| m.is(provider, model.as_deref()))
        {
            let title = self
                .models
                .iter()
                .find(|m| m.provider == *provider)
                .map(|m| m.provider_title.clone())
                .or_else(|| {
                    let mut known = self.providers.iter();
                    Some(known.find(|known| known.key == *provider)?.title.clone())
                })
                .unwrap_or_else(|| provider.clone());
            let name = model
                .clone()
                .unwrap_or_else(|| "The provider's model".into());
            let own = ModelEntry::new(provider.clone(), title, model.clone(), name);
            self.models.push(own.own());
        }
        if self.providers.is_empty() {
            for m in &self.models {
                if !self.providers.iter().any(|known| known.key == m.provider) {
                    let provider = ModelProvider::new(m.provider.clone(), m.provider_title.clone());
                    self.providers.push(provider);
                }
            }
        }
        // Where nothing is chosen, the first recommended model applies.
        let applying = self.models.iter().position(|m| m.recommended).unwrap_or(0);
        let applying = (applying < self.models.len()).then_some(applying);
        let shown = match &self.chosen {
            Chosen::First if self.follows => applying,
            Chosen::Model(provider, model) => self
                .models
                .iter()
                .position(|m| m.is(provider, model.as_deref())),
            _ => None,
        };
        let model = shown.and_then(|at| self.models.get(at));
        let mut levels = model.map(ModelEntry::levels).unwrap_or_default();
        let proposes = model.and_then(|m| m.proposes.clone());
        if self.keeps_effort
            && !levels.is_empty()
            && let Some(own) = &self.effort
            && !levels.iter().any(|(level, _)| level == own)
        {
            levels.push((own.clone(), own.clone()));
        }
        let position = |level: &SharedString| levels.iter().position(|(known, _)| known == level);
        let level = self
            .effort
            .as_ref()
            .and_then(position)
            .or_else(|| proposes.as_ref().and_then(position))
            // Where the choice is written on a line of settings, one is always shown.
            .or((self.keeps_effort && !levels.is_empty()).then_some(0));
        Seen {
            shown,
            cleared: applying.filter(|_| self.follows),
            levels,
            level,
        }
    }

    fn provider(&self, key: &SharedString) -> Option<&ModelProvider> {
        self.providers.iter().find(|known| known.key == *key)
    }

    /// The provider whose models are shown when none is looked at: the chosen model's.
    fn own_provider(&self, seen: &Seen) -> Option<SharedString> {
        seen.shown
            .and_then(|at| self.models.get(at))
            .map(|m| m.provider.clone())
    }

    /// The account that applies, of `provider`: the one named, else the one that applies by
    /// itself.
    fn account_of<'a>(
        &self,
        provider: &'a ModelProvider,
        named: Option<&SharedString>,
    ) -> Option<&'a ModelAccount> {
        let accounts = &provider.accounts;
        if self.on_account.is_none() || accounts.len() < 2 {
            return None;
        }
        named
            .and_then(|named| accounts.iter().find(|one| one.key == *named))
            .or_else(|| accounts.iter().find(|one| one.mark.is_some()))
            .or_else(|| accounts.first())
    }

    /// What taking the model `at` does.
    fn takes(&self, at: usize, seen: &Seen, panel: &Entity<Panel>) -> Handler {
        let m = &self.models[at];
        let effort = self
            .effort
            .clone()
            .filter(|level| m.efforts.contains(level) && m.proposes.as_ref() != Some(level));
        let chosen = match effort {
            // The model that applies with the effort it proposes is no choice at all.
            None if seen.cleared == Some(at) => Chosen::First,
            _ => m.chosen(),
        };
        let taken = seen.shown == Some(at);
        let provider = m.provider.clone();
        let (on_choose, on_account) = (self.on_choose.clone(), self.on_account.clone());
        let panel = panel.clone();
        Rc::new(move |window, cx| {
            let Some(on_choose) = on_choose.as_ref().filter(|_| !taken) else {
                return;
            };
            on_choose(chosen.clone(), effort.clone(), window, cx);
            let account = panel.update(cx, |panel, _| panel.waiting.remove(&provider));
            if let (Some(on_account), Some(account)) = (&on_account, account) {
                on_account(provider.clone(), Some(account), window, cx);
            }
        })
    }

    /// The lines of the accounts of `provider`.
    fn account_lines(
        &self,
        provider: &ModelProvider,
        named: Option<&SharedString>,
        own: bool,
        panel: &Entity<Panel>,
    ) -> Vec<Line> {
        let applies = self
            .account_of(provider, named)
            .map(|account| account.key.clone());
        let (names, disabled) = (named.is_some(), self.disabled);
        let draw = |account: &ModelAccount| {
            let chosen = applies.as_ref() == Some(&account.key);
            // The one that applies, named: taking it back names none.
            let stays = disabled || chosen && !(account.mark.is_some() && names);
            let named = account.mark.is_none().then(|| account.key.clone());
            let (key_of, on_account) = (provider.key.clone(), self.on_account.clone());
            let panel = panel.clone();
            let pick: Handler = Rc::new(move |window, cx| {
                if own {
                    if let Some(on_account) = on_account.as_ref().filter(|_| !stays) {
                        on_account(key_of.clone(), named.clone(), window, cx);
                    }
                } else {
                    panel.update(cx, |panel, _| match &named {
                        Some(named) => _ = panel.waiting.insert(key_of.clone(), named.clone()),
                        None => _ = panel.waiting.remove(&key_of),
                    });
                }
                panel.update(cx, |panel, cx| {
                    let at = panel.at.clone();
                    panel.turn(at, false, cx)
                });
            });
            let id = self.part(&format!("account-{}", key(&account.key)));
            let mut line = Line::new(id, account.title.clone(), chosen, pick);
            line.note = account.mark.clone().map(|mark| (mark, true));
            let warns = account.off || account.full.is_some();
            line.under = Some((account.line.clone(), warns));
            line.off = account.off;
            line
        };
        provider.accounts.iter().map(draw).collect()
    }

    /// The line of the model `at`: with its maker's mark, or its provider's when it was found among
    /// all of them.
    fn model_line(&self, at: usize, seen: &Seen, far: bool, panel: &Entity<Panel>) -> Line {
        let m = &self.models[at];
        let model = m.model.as_deref().unwrap_or("recommended");
        let own = if m.unlisted { "-own" } else { "" };
        let id = self.part(&format!("model-{}-{}{own}", key(&m.provider), key(model)));
        let mut line = Line::new(
            id,
            m.name.clone(),
            seen.shown == Some(at),
            self.takes(at, seen, panel),
        );
        let recommended = || m.mark.clone().unwrap_or(self.words.recommended.clone());
        line.note = m.recommended.then(|| (recommended(), false));
        line.mark = match (&m.maker, far) {
            (Some((_, mark)), _) => Some(*mark),
            (None, true) => Some(self.provider(&m.provider).and_then(|known| known.mark)),
            (None, false) => None,
        };
        line.end = match (&m.maker, far) {
            (Some(_), true) => Some((self.words.within)(&m.provider_title)),
            (Some((maker, _)), false) => Some(maker.clone()),
            (None, _) => None,
        };
        line.off = m.taken.is_some();
        line.taken = m.taken.clone();
        line
    }

    /// The effort at the foot.
    fn foot(
        &self,
        seen: &Seen,
        width: Pixels,
        p: Palette,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let model = seen.shown.and_then(|at| self.models.get(at));
        let title = match model {
            Some(m) => (self.words.effort_of)(&m.name),
            None => self.words.effort.clone(),
        };
        let proposed = model.and_then(|m| {
            let at = seen
                .levels
                .iter()
                .position(|(level, _)| m.proposes.as_ref() == Some(level))?;
            Some(match seen.level == Some(at) {
                true => self.words.as_recommended.clone(),
                false => (self.words.is_recommended)(&seen.levels[at].1),
            })
        });
        let title_id = named(self.part("effort-title"));
        let note_id = named(self.part("effort-note"));
        let note = proposed.clone().unwrap_or_default();
        let (title_in, note_in) = (
            changed(&title_id, &title, window, cx),
            changed(&note_id, &note, window, cx),
        );
        let control = if seen.levels.is_empty() {
            let said = match model {
                Some(_) => self.words.no_effort.clone(),
                None => self.words.follows.clone(),
            };
            div()
                .id(named(self.part("no-effort")))
                .says(said.clone())
                .h(look().sizes.segmented)
                .flex()
                .items_center()
                .justify_center()
                .surface(Surface::new(Round::Control.or(px(8.))).fill(p.field))
                .text_in(FontRole::Ui, 12.5)
                .text_color(p.mute)
                .child(said)
                .test_support()
                .into_any_element()
        } else {
            let on_choose = self.on_choose.clone();
            let levels: Vec<SharedString> = seen.levels.iter().map(|(l, _)| l.clone()).collect();
            let proposes = model.and_then(|m| m.proposes.clone());
            // The model that applies with the effort it proposes is no choice at all.
            let clears = seen.cleared.is_some() && seen.cleared == seen.shown;
            let chosen = model.map_or_else(|| self.chosen.clone(), ModelEntry::chosen);
            Segmented::optional(
                named(self.part("effort")),
                title.clone(),
                seen.levels.clone(),
                seen.level,
            )
            .stretched(width)
            .on_choose(move |index, window, cx| {
                let Some(on_choose) = &on_choose else {
                    return;
                };
                let level = levels[index].clone();
                let effort = (proposes.as_ref() != Some(&level)).then_some(level);
                let chosen = match (&effort, clears) {
                    (None, true) => Chosen::First,
                    _ => chosen.clone(),
                };
                on_choose(chosen, effort, window, cx);
            })
            .into_any_element()
        };
        div()
            .id(named(self.part("efforts")))
            .flex_none()
            .h(px(FOOT))
            .flex()
            .flex_col()
            .gap(px(BETWEEN))
            .child(div().flex_none().h(look().border).mb(px(2.)).bg(p.line))
            .child(
                div()
                    .px(px(8.))
                    .flex()
                    .justify_between()
                    .gap(px(12.))
                    .text_lines(FontRole::Ui, 13., 18.)
                    .child(
                        div()
                            .id(title_id)
                            .says(title.clone())
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .opacity(title_in)
                            .child(title)
                            .test_support(),
                    )
                    .children(proposed.map(|note| {
                        div()
                            .id(note_id)
                            .says(note.clone())
                            .flex_none()
                            .text_lines(FontRole::Ui, 11.5, 18.)
                            .text_color(p.faint)
                            .opacity(note_in)
                            .child(note)
                            .test_support()
                    })),
            )
            .child(control)
            .test_support()
            .into_any_element()
    }

    /// The column of the providers' marks, the one looked at filled.
    fn side(
        &self,
        at: Option<&SharedString>,
        panel: &Entity<Panel>,
        p: Palette,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let mut marks = Vec::new();
        for provider in &self.providers {
            let id = self.part(&format!("provider-{}", key(&provider.key)));
            let on = at == Some(&provider.key);
            let said: SharedString = match &provider.lacks {
                Some((state, _)) => state.clone(),
                None => provider.title.clone(),
            };
            let (panel, looked) = (panel.clone(), provider.key.clone());
            let lost = fade(
                named(format!("{id}-lost").into()),
                provider.lacks.is_some(),
                HOVER,
                window,
                cx,
            );
            let button = div()
                .id(named(id.clone()))
                .named(Role::Tab, said.clone())
                .aria_selected(on)
                .size(px(SIDE))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .opacity(1. - (1. - LOST) * lost)
                .clicked(window, move |_, window, cx| {
                    let looked = looked.clone();
                    panel.update(cx, |panel, cx| {
                        panel.search.update(cx, |input, cx| input.clean(window, cx));
                        panel.turn(Some(looked), false, cx);
                    });
                });
            let (hover_id, mark_id) = (
                named(format!("{id}-hover").into()),
                named(format!("{id}-mark").into()),
            );
            let (glyph, title) = (provider.mark, provider.title.clone());
            let button = selectable(button, on, move |d, hover, on| {
                crate::seen::note(&hover_id, hover);
                crate::seen::note(&mark_id, on);
                let ink = mix(p.mute, p.text, hover.max(on));
                d.surface(Surface::new(Round::Control.or(px(8.))).fill(p.sel.opacity(on)))
                    .map(|d| match glyph {
                        Some(_) => d.child(mark(glyph, 20., ink)),
                        // A provider with no mark has its name, as much of it as there is room for.
                        None => d.child(
                            div()
                                .max_w_full()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_in(FontRole::Ui, 11.5)
                                .text_color(ink)
                                .child(title),
                        ),
                    })
            });
            let tip = div()
                .id(named(format!("{id}-about").into()))
                .size(px(SIDE))
                .child(button);
            marks.push(tipped(tip, said, SIDE, window, cx).into_any_element());
        }
        keeps_focus(div())
            .id(named(self.part("providers")))
            .role(Role::TabList)
            .flex_none()
            .h_full()
            .flex()
            .gap(px(BETWEEN))
            .child(div().flex().flex_col().gap(px(4.)).children(marks))
            .child(div().w(look().border).h_full().bg(p.line))
            .test_support()
            .into_any_element()
    }

    /// The line above the models: the provider's name, and the account that applies.
    #[allow(clippy::too_many_arguments)]
    fn head(
        &self,
        provider: &ModelProvider,
        account: Option<&SharedString>,
        accounts: bool,
        panel: &Entity<Panel>,
        p: Palette,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let line = || {
            div()
                .flex_none()
                .h(px(HEAD))
                .pl(px(10.))
                .pr(px(4.))
                .flex()
                .items_center()
                .text_in(FontRole::Ui, 12.5)
        };
        let turn = |accounts: bool| {
            let panel = panel.clone();
            move |_: &gpui_kit::ClickEvent, _: &mut Window, cx: &mut App| {
                panel.update(cx, |panel, cx| {
                    let at = panel.at.clone();
                    panel.turn(at, accounts, cx)
                })
            }
        };
        if accounts {
            let title = (self.words.accounts_of)(&provider.title);
            let back = line()
                .id(named(self.part("account-back")))
                .named(Role::Button, title.clone())
                .gap(px(8.))
                .cursor_pointer()
                .clicked(window, turn(false));
            return hoverable(back, move |d, hover| {
                let ink = mix(p.mute, p.text, hover);
                d.surface(
                    Surface::new(Round::Control.or(px(6.))).fill(hover_over(&p).opacity(hover)),
                )
                .text_color(ink)
                .child(icon(Icon::Previous).size(px(14.)).text_color(ink))
                .child(title)
            })
            .into_any_element();
        }
        let word = self.account_of(provider, account).map(|account| {
            let id = named(self.part("account"));
            let said = account.full.clone().unwrap_or(account.title.clone());
            let shown = changed(&id, &said, window, cx);
            let rest = match account.full {
                Some(_) => p.wait_ink(),
                None => p.mute,
            };
            let button = div()
                .id(id)
                .named(Role::Button, said.clone())
                .aria_description(self.words.account.clone())
                .h(px(24.))
                .px(px(7.))
                .flex()
                .items_center()
                .gap(px(4.))
                .cursor_pointer()
                .clicked(window, turn(true));
            let button = hoverable(button, move |d, hover| {
                let ink = mix(rest, p.text, hover);
                d.surface(
                    Surface::new(Round::Control.or(px(6.))).fill(hover_over(&p).opacity(hover)),
                )
                .text_color(ink)
                .child(div().opacity(shown).child(said))
                .child(icon(Icon::Chevron).size(px(10.)).text_color(ink))
            });
            let tip = div()
                .id(named(self.part("account-about")))
                .flex_none()
                .child(button);
            tipped(tip, self.words.account.clone(), 24., window, cx).into_any_element()
        });
        line()
            .justify_between()
            .text_color(p.mute)
            .child(
                div()
                    .id(named(self.part("models-label")))
                    .says(provider.title.clone())
                    .child(provider.title.clone())
                    .test_support(),
            )
            .children(word)
            .into_any_element()
    }

    /// Why a provider cannot be used, in the place of its models.
    fn lacking(&self, why: &SharedString, panel: &Entity<Panel>, p: Palette) -> AnyElement {
        let see = self.on_see.clone().map(|see| {
            let panel = panel.clone();
            let button = Button::secondary(named(self.part("see")), self.words.see.clone());
            button.on_click(move |_, window, cx| {
                panel.update(cx, |panel, cx| panel.hide(window, cx));
                see(window, cx);
            })
        });
        div()
            .size_full()
            .px(px(20.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .text_center()
            .text_lines(FontRole::Ui, 13., 20.)
            .text_color(p.mute)
            .child(
                div()
                    .id(named(self.part("lacks")))
                    .says(why.clone())
                    .child(why.clone())
                    .test_support(),
            )
            .children(see)
            .into_any_element()
    }

    /// The closed button.
    #[allow(clippy::too_many_arguments)]
    fn button(
        &self,
        seen: &Seen,
        panel: &Entity<Panel>,
        open: bool,
        enabled: f32,
        p: Palette,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let model = seen.shown.and_then(|at| self.models.get(at));
        let other = self
            .before
            .iter()
            .find(|(chosen, _)| model.is_none() && *chosen == self.chosen)
            .map(|(_, option)| option.title.clone());
        let level = seen.level.map(|at| seen.levels[at].1.clone());
        let account = model
            .and_then(|m| self.provider(&m.provider))
            .and_then(|provider| {
                let named = self.account.as_ref()?;
                let account = self.account_of(provider, Some(named))?;
                account.mark.is_none().then(|| account.title.clone())
            });
        let name = match model {
            Some(m) => m.name.clone(),
            None => other.unwrap_or_else(|| self.words.choose.clone()),
        };
        let provider = model.map(|m| m.provider_title.clone());
        let label: SharedString = [provider, Some(name.clone()), level.clone(), account.clone()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ")
            .into();
        let label_id = named(format!("{}-label", self.trigger).into());
        let shown = changed(&label_id, &label, window, cx);
        crate::seen::note(&label_id, shown);
        let glyph = model.map(|m| self.provider(&m.provider).and_then(|known| known.mark));
        // A provider with no mark is named in words.
        let provider = model
            .filter(|_| glyph.flatten().is_none())
            .map(|m| m.provider_title.clone());
        let quiet = self.shape == Shape::Quiet;
        let look = look();
        let height = match quiet {
            true => room(look.snap(px(TRIGGER)), FontRole::Control, 12.5),
            false => self.field_height(),
        };
        let size = if quiet { 12.5 } else { 13. };
        let bounds = panel.read(cx).button.clone();
        let measure = canvas(move |at, _, _| bounds.set(at), |_, _, _, _| {})
            .absolute()
            .size_full();
        let aside = |words: SharedString| {
            div()
                .flex_none()
                .whitespace_nowrap()
                .text_color(p.mute)
                .child(words)
        };
        let words = div()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .opacity(shown)
            .children(glyph.flatten().map(|glyph| mark(Some(glyph), 16., p.mute)))
            .children(provider.map(aside))
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(name),
            )
            .children(level.map(aside))
            .children(account.map(|account| {
                aside(account)
                    .child(
                        // The account is a mark apart from the effort.
                        div().absolute().left(px(-6.)).top_0().child("·"),
                    )
                    .relative()
                    .ml(px(4.))
            }));
        let content: Vec<AnyElement> = [
            Some(measure.into_any_element()),
            Some(words.into_any_element()),
            Some(
                icon(Icon::Choose)
                    .size(px(if quiet { 10. } else { 12. }))
                    .flex_none()
                    .text_color(p.faint)
                    .into_any_element(),
            ),
        ]
        .into_iter()
        .flatten()
        .collect();
        let role = if quiet { Role::Button } else { Role::ComboBox };
        let button = div()
            .id(self.trigger.clone())
            .named(role, label)
            .aria_expanded(open)
            .relative()
            .h(height)
            .min_w_0()
            .px(match quiet {
                true => look.snap(px(9.)),
                false => look.sizes.field_padding,
            })
            .flex()
            .items_center()
            .gap(px(6.))
            .control_face()
            .text_in(FontRole::Control, size)
            .map(|d| match self.shape {
                Shape::Quiet => d,
                Shape::Field => d.max_w_full(),
                Shape::Fit(widest) => d.max_w(widest),
            })
            .when(enabled < 1.0, |d| d.opacity(0.35 + 0.65 * enabled));
        let button = match self.disabled {
            true => button.idle(true),
            false => {
                let panel = panel.clone();
                keeps_focus(button)
                    .cursor_pointer()
                    .unfolds(window, open, move |window, cx| {
                        panel.update(cx, |panel, cx| match panel.open {
                            true => panel.hide(window, cx),
                            false => panel.show(window, cx),
                        })
                    })
            }
        };
        let over = hover_over(&p);
        let field_over = paint(&p, |paints| paints.field_over);
        hoverable(button, move |d, hover| {
            let on = if open { 1.0 } else { hover * enabled };
            let radius = Round::Control.or(px(if quiet { 7. } else { 8. }));
            let surface = match (quiet, field_over) {
                (true, _) => Surface::new(radius).fill(over.opacity(on)),
                (false, Some(over)) => Surface::new(radius)
                    .fill(mix(p.field, over, on))
                    .line(p.field_line),
                (false, None) => {
                    Surface::new(radius)
                        .fill(p.field)
                        .line(mix(p.field_line, p.focus_line, on))
                }
            };
            d.surface(surface)
                .text_color(match quiet {
                    true => mix(p.mute, p.text, on),
                    false => p.text,
                })
                .children(content)
        })
        .into_any_element()
    }

    /// The height of a select, which the button of a field has.
    fn field_height(&self) -> Pixels {
        match tokens().height().select {
            Some(height) => room(height, FontRole::Control, 13.),
            None => look().sizes.field,
        }
    }
}

impl RenderOnce for ModelPicker {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let seen = self.seen();
        let panel = window.use_keyed_state(named(self.part("panel")), cx, Panel::new);
        let root_id = named(format!("{}-root", self.trigger).into());
        let enabled = fade(
            named(format!("{}-enabled", self.trigger).into()),
            !self.disabled,
            HOVER,
            window,
            cx,
        );
        crate::seen::note(&root_id, enabled);
        if self.disabled {
            self.on_choose = None;
        }
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        let (open, motion, outside) = panel.update(cx, |panel, _| {
            let (target, lasts) = if panel.open {
                (1.0, ENTER)
            } else {
                (0.0, HOVER)
            };
            if panel.fade.target() != target {
                panel.fade.animate(target, lasts, now, reduce);
            }
            panel.fade.settle(now);
            (panel.open, panel.fade, panel.outside.clone())
        });
        if motion.is_running(now) {
            window.request_animation_frame();
        }
        let button = self.button(&seen, &panel, open, enabled, p, window, cx);
        let opens = panel.clone();
        let root = div()
            .id(root_id)
            .role(Role::Group)
            .relative()
            .min_w_0()
            .max_w_full()
            .when(!self.disabled, |d| {
                d.track_focus(&outside)
                    .on_key_down(move |event, window, cx| {
                        let opening = ["down", "up", "enter", "space"];
                        let key = event.keystroke.key.as_str();
                        let closed = !opens.read(cx).open;
                        if closed && opening.contains(&key) {
                            cx.stop_propagation();
                            opens.update(cx, |panel, cx| panel.show(window, cx));
                        }
                    })
            })
            .child(button);
        let t = motion.value(now);
        if t == 0.0 && !open {
            return root.test_support();
        }
        let content = self.panel(&seen, &panel, p, window, cx);
        let dismiss: Option<Handler> = open.then(|| {
            let panel = panel.clone();
            Rc::new(move |window: &mut Window, cx: &mut App| {
                panel.update(cx, |panel, cx| panel.hide(window, cx))
            }) as Handler
        });
        let viewport = window.viewport_size().width;
        let at = panel.read(cx).button.get();
        // On the side of the window its button is on.
        let align = match at.center().x < viewport / 2. {
            true => Align::Start,
            false => Align::End,
        };
        let height = match self.shape {
            Shape::Quiet => room(look().snap(px(TRIGGER)), FontRole::Control, 12.5),
            _ => self.field_height(),
        };
        root.child(list_overlay(
            &self.trigger,
            f32::from(height),
            align,
            Width::Fixed(panel_width(window)),
            vec![content],
            None,
            dismiss,
            open,
            t,
            window,
            cx,
        ))
        .test_support()
    }
}

fn panel_width(window: &Window) -> Pixels {
    px(PANEL_WIDTH).min(window.viewport_size().width - px(16.))
}

impl ModelPicker {
    /// What the open panel holds.
    fn panel(
        &self,
        seen: &Seen,
        panel: &Entity<Panel>,
        p: Palette,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let search = panel.read(cx).search.clone();
        let query = search.read(cx).value();
        let wanted = query.trim().to_lowercase();
        let searching = !wanted.is_empty();
        let own = self.own_provider(seen);
        let (looked, accounts) = {
            let state = panel.read(cx);
            let first = || self.providers.first().map(|first| first.key.clone());
            let looked = state.at.clone().or(own.clone()).or_else(first);
            (looked, state.accounts && !searching)
        };
        let provider = looked.as_ref().and_then(|at| self.provider(at)).cloned();
        let lacks = provider
            .as_ref()
            .and_then(|provider| provider.lacks.clone())
            .filter(|_| !searching);
        // The account chosen for the provider looked at.
        let account = match looked == own {
            true => self.account.clone(),
            false => looked
                .as_ref()
                .and_then(|at| panel.read(cx).waiting.get(at).cloned()),
        };

        // The lines the keys go through: what is no model, then the list.
        let mut before: Vec<Line> = Vec::new();
        for (chosen, option) in &self.before {
            let is_chosen = seen.shown.is_none() && *chosen == self.chosen;
            let (on_choose, chosen) = (self.on_choose.clone(), chosen.clone());
            let pick: Handler = Rc::new(move |window, cx| {
                if let Some(on_choose) = on_choose.as_ref().filter(|_| !is_chosen) {
                    on_choose(chosen.clone(), None, window, cx);
                }
            });
            let id = self.part(&format!("model-{}", option.key()));
            let mut line = Line::new(id, option.title.clone(), is_chosen, pick);
            line.under = option.line.clone().map(|under| (under, false));
            before.push(line);
        }
        let lines: Vec<Line> = if searching {
            // Each word typed is somewhere in its name, its provider's or its maker's.
            let found = |m: &ModelEntry| {
                let maker = m.maker.as_ref().map(|(maker, _)| maker.as_ref());
                let id = m.model.as_deref();
                let said = [
                    m.name.as_ref(),
                    m.provider_title.as_ref(),
                    maker.unwrap_or_default(),
                    id.unwrap_or_default(),
                ]
                .join(" ")
                .to_lowercase();
                wanted.split_whitespace().all(|word| said.contains(word))
            };
            let usable = |m: &ModelEntry| {
                self.provider(&m.provider)
                    .is_none_or(|known| known.lacks.is_none())
            };
            (0..self.models.len())
                .filter(|at| found(&self.models[*at]) && usable(&self.models[*at]))
                .map(|at| self.model_line(at, seen, true, panel))
                .collect()
        } else {
            match &provider {
                _ if lacks.is_some() => Vec::new(),
                Some(provider) if accounts => {
                    self.account_lines(provider, account.as_ref(), looked == own, panel)
                }
                _ => (0..self.models.len())
                    .filter(|at| Some(&self.models[*at].provider) == looked.as_ref())
                    .map(|at| self.model_line(at, seen, false, panel))
                    .collect(),
            }
        };
        let first = before.len();
        let chosen_line = before
            .iter()
            .chain(&lines)
            .position(|line| line.chosen && !line.off);
        let acts: Rc<Vec<Option<(Handler, bool)>>> = Rc::new(
            before
                .iter()
                .chain(&lines)
                .map(|line| (!line.off).then(|| (line.pick.clone(), line.chosen)))
                .collect(),
        );
        let (active, scroll) = panel.update(cx, |state, _| {
            // Another text: the keys start from its first match.
            if state.query != query {
                state.query = query.clone();
                state.accounts = false;
                let takes = || (first..acts.len()).find(|line| acts[*line].is_some());
                state.active = searching.then(takes).flatten();
                state.scroll = ScrollHandle::new();
                state.reveal = !searching;
            }
            state.active = state.active.filter(|active| *active < acts.len());
            // A list laid out for the first time has no scroll yet, and GPUI drops the request
            // then: it is asked again until the list has been laid out once.
            if state.open && state.reveal {
                match chosen_line.and_then(|line| line.checked_sub(first)) {
                    Some(row) => {
                        state.scroll.scroll_to_item(row);
                        state.reveal = state.scroll.bounds().size.height == px(0.);
                        if state.reveal {
                            window.request_animation_frame();
                        }
                    }
                    None => state.reveal = false,
                }
            }
            (state.active, state.scroll.clone())
        });

        // What is listed fades in as it is another list.
        let models_id = named(self.part("models"));
        let listed: SharedString = match searching {
            true => format!("?{wanted}").into(),
            false => format!("{}{accounts}", looked.clone().unwrap_or_default()).into(),
        };
        let shown = changed(&models_id, &listed, window, cx);
        crate::seen::note(&named(self.part("models-fade")), shown);

        let extra: f32 = before
            .iter()
            .map(|line| APART + if line.under.is_some() { TALL_ROW } else { ROW })
            .sum::<f32>()
            + if first > 0 { BETWEEN - APART } else { 0. };
        let sizes = look().sizes;
        let border = look().border;
        // The panel stays whole in a short window: the list gives way.
        let around = f32::from(sizes.field) + FOOT + 2. * BETWEEN + extra + 2. * FRAME + 24.;
        let body = (f32::from(window.viewport_size().height) - around).clamp(LEAST_BODY, BODY);
        let inner = panel_width(window) - px(2. * FRAME) - border * 2.;

        let mut drawn = Vec::new();
        for (index, line) in before.into_iter().chain(lines).enumerate() {
            drawn.push(line.draw(active == Some(index), p, window, cx));
        }
        let rows = drawn.split_off(first);
        let none = (searching && rows.is_empty()).then(|| {
            div()
                .id(named(self.part("no-match")))
                .says(self.words.none_found.clone())
                .px(px(10.))
                .py(px(8.))
                .text_in(FontRole::Ui, 12.5)
                .text_color(p.faint)
                .child(self.words.none_found.clone())
                .test_support()
        });
        let head = provider
            .as_ref()
            .filter(|_| !searching && lacks.is_none())
            .map(|provider| self.head(provider, account.as_ref(), accounts, panel, p, window, cx));
        let list = match &lacks {
            Some((_, why)) => self.lacking(why, panel, p),
            None => div()
                .size_full()
                .flex()
                .flex_col()
                .children(head)
                .children(none)
                .child(
                    div().flex_1().min_h_0().child(
                        ScrollArea::new(named(self.part("list")), &scroll, None)
                            .role(Role::ListBox)
                            .children(rows.into_iter().map(|row| {
                                div()
                                    .flex_none()
                                    .pb(px(APART))
                                    .child(row)
                                    .into_any_element()
                            })),
                    ),
                )
                .into_any_element(),
        };
        let side = (self.providers.len() > 1).then(|| {
            let at = looked.as_ref().filter(|_| !searching);
            self.side(at, panel, p, window, cx)
        });
        let body = div()
            .flex_none()
            .h(px(body))
            .flex()
            .gap(px(BETWEEN))
            .children(side)
            .child(
                keeps_focus(div())
                    .id(models_id)
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .opacity(shown)
                    .child(list)
                    .test_support(),
            );
        let before = (first > 0).then(|| {
            keeps_focus(div())
                .flex()
                .flex_col()
                .gap(px(APART))
                .children(drawn)
        });
        let foot = self.foot(seen, inner, p, window, cx);
        let (keys, inside) = (panel.clone(), panel.read(cx).inside.clone());
        div()
            .id(named(self.part("content")))
            .p(px(INSIDE))
            .flex()
            .flex_col()
            .gap(px(BETWEEN))
            .on_key_down(move |event, window, cx| {
                let key = event.keystroke.key.as_str();
                let typing = keys.read(cx).search.focus_handle(cx).is_focused(window);
                match key {
                    "escape" => keys.update(cx, |panel, cx| panel.hide(window, cx)),
                    "down" | "up" if !acts.is_empty() => {
                        let at = active.or(chosen_line);
                        let count = acts.len();
                        // Round the ends, past what cannot be taken.
                        let next = (1..=count)
                            .map(|step| match (at, key) {
                                (Some(at), "down") => (at + step) % count,
                                (Some(at), _) => (at + count - step) % count,
                                (None, "down") => step - 1,
                                (None, _) => count - step,
                            })
                            .find(|next| acts[*next].is_some());
                        keys.update(cx, |panel, cx| {
                            panel.active = next;
                            if let Some(row) = next.and_then(|next| next.checked_sub(first)) {
                                panel.scroll.scroll_to_item(row);
                            }
                            cx.notify();
                        });
                    }
                    "enter" if typing => match active.and_then(|at| acts.get(at)) {
                        Some(Some((pick, false))) => pick(window, cx),
                        // What is chosen already, or nothing: the choice is made.
                        _ => keys.update(cx, |panel, cx| panel.hide(window, cx)),
                    },
                    _ => return,
                }
                cx.stop_propagation();
            })
            .child(
                SearchField::new(named(self.part("search")), &search, self.words.find.clone())
                    .placeholder(self.words.find.clone()),
            )
            .children(before)
            .child(body)
            .child(foot)
            .focus_trap(named(self.part("content")), &inside)
            .into_any_element()
    }
}
