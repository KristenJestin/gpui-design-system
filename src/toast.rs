//! Toasts: what one would not see otherwise. The result of an action that shows nowhere on the
//! screen, one that can be undone, one that failed, something that goes on, a question asked from
//! elsewhere. What shows on the page itself needs none.
//!
//! They stand at the top of the window, in its middle, each as wide as what it says (460 px at
//! most) and each with a cross. The newest is in front and two more show behind it, never more: one
//! of a fourth comes back once there is room. The pointer or the keyboard on them unfolds them, one under the
//! other, and stops their time.
//!
//! A success leaves after four seconds, one that can be undone ([`Toast::undo`]) after six and a
//! half, the time left drawn around its icon; a failure and what goes on ([`Toast::running`]) stay.
//! What goes on ends as the same toast: one is said again under its key ([`Toast::keyed`]). A
//! notice ([`Toast::notice`]) is something told to the user, not a result: it stays eight seconds,
//! can carry several buttons and a click on its lines, and is taken away with [`withdraw`].
//!
//! No toast is over a text field or an open list, nor over what an application says is never covered
//! ([`uncovered`]): they go under it. An application with controls along the bottom or the right of
//! its window says how much they take with [`keep_off`]. Their buttons and their crosses are stops of
//! the Tab key, and Escape closes the one in front when nothing else is open.
//!
//! The shell owns the [`ToastStack`] and draws it last; any view says a result with [`toast`].
//! A result is never a line appended under a form (a scan of the window's sources refuses it); a
//! form's own validation stays under its field ([`Field`](crate::Field)).

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::accesskit::Live as Region;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, DispatchPhase, ElementId, Entity,
    FocusHandle, Global, InteractiveElement, IntoElement, MouseExitEvent, MouseMoveEvent,
    ParentElement, Pixels, Render, Role, SharedString, Size, Styled, Subscription, Task,
    TestSupportExt, WeakEntity, Window, WindowId, anchored, canvas, deferred, div, point, px,
};

use crate::a11y::{OVER_DIALOGS, Says as _};
use crate::button::{Button, ButtonKind};
use crate::color::mix;
use crate::cut::quoted;
use crate::icons::{Icon, icon};
use crate::ids::part;
use crate::interact::{focus_ring, hoverable, overlay_open};
use crate::layer;
use crate::look::{Shaped as _, Surface, look};
use crate::motion::{ENTER, HOVER, Motion, PANEL, SWAP_FROM, until_tick};
use crate::progress::Progress;
use crate::reveal::changing;
use crate::ring::{ProgressRing, left};
use crate::theme::palette;
use crate::tokens::{Afloat, Round, hover_over, lasting};
use crate::typography::{FontRole, Type, lowered};

pub use crate::uncovered::{Uncovered, uncovered};

/// How long a success stays.
pub const STAYS: Duration = Duration::from_secs(4);
/// How long what can be undone stays.
pub const UNDO_STAYS: Duration = Duration::from_millis(6500);
/// How long a notice stays: it says something to read and may ask for an answer.
pub const NOTICE_STAYS: Duration = Duration::from_secs(8);

/// The widest a toast gets, and what it leaves on each side in a narrow window.
const WIDTH: f32 = 460.;
const SIDE: f32 = 12.;
/// How far the first is from the top of the window.
const TOP: f32 = 14.;
/// Between two, once unfolded; and between one and what it never covers.
const GAP: f32 = 8.;
/// How many show.
const MOST: usize = 3;
/// How far one shows under the one before it, and how much smaller it is.
const PEEK: f32 = 9.;
const SMALLER: f32 = 0.05;
/// Around them, once unfolded: the pointer is still on them there.
const AROUND: f32 = 10.;
/// The least room the words keep beside the buttons, which go under them without it.
const WORDS: f32 = 170.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Failure,
    /// Something told to the user, not the result of what they did: a notification. It leaves
    /// by itself like a success, after [`NOTICE_STAYS`].
    Notice,
    /// Something that goes on: it stays until the same toast says how it ended.
    Running,
}

/// What a toast says: its kind, its line, an optional second line, its buttons and an optional
/// click on its lines.
#[derive(Clone)]
pub struct Toast {
    kind: ToastKind,
    title: SharedString,
    /// What the title says before the title it quotes: the quote takes one line, whatever
    /// its length.
    quoted: Option<SharedString>,
    detail: Option<SharedString>,
    actions: Vec<Action>,
    open: Option<Run>,
    key: Option<SharedString>,
    icon: Option<Icon>,
    leading: Option<Leading>,
    undone: bool,
    stays: bool,
    share: Option<f32>,
}

type Run = Rc<dyn Fn(&mut Window, &mut App)>;
type Leading = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// A button in a toast (`Open`): its click runs `run` and the toast leaves.
#[derive(Clone)]
struct Action {
    label: SharedString,
    kind: ButtonKind,
    run: Run,
}

impl std::fmt::Debug for Toast {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Toast")
            .field("kind", &self.kind)
            .field("title", &self.title)
            .field("detail", &self.detail)
            .field(
                "actions",
                &self.actions.iter().map(|a| &a.label).collect::<Vec<_>>(),
            )
            .field("open", &self.open.is_some())
            .finish()
    }
}

impl PartialEq for Toast {
    fn eq(&self, other: &Toast) -> bool {
        self.kind == other.kind
            && self.title == other.title
            && self.detail == other.detail
            && self.key == other.key
            && self.icon == other.icon
            && self.undone == other.undone
            && self.stays == other.stays
            && self.share == other.share
            && match (&self.leading, &other.leading) {
                (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
            && self.actions.len() == other.actions.len()
            && self
                .actions
                .iter()
                .zip(&other.actions)
                .all(|(a, b)| a.label == b.label && a.kind == b.kind && Rc::ptr_eq(&a.run, &b.run))
            && match (&self.open, &other.open) {
                (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
    }
}

impl Eq for Toast {}

impl Toast {
    /// Something done: "Task test saved".
    pub fn success(title: impl Into<SharedString>) -> Self {
        Self {
            kind: ToastKind::Success,
            title: title.into(),
            quoted: None,
            detail: None,
            actions: Vec::new(),
            open: None,
            key: None,
            icon: None,
            leading: None,
            undone: false,
            stays: false,
            share: None,
        }
    }

    /// Something the user is told, not the result of what they did (something waits for their answer): a
    /// bell where a success has its tick. It leaves after [`NOTICE_STAYS`], held while the
    /// pointer is on it; [`action`](Self::action) buttons and [`on_open`](Self::on_open) let it
    /// be answered from where it is.
    pub fn notice(title: impl Into<SharedString>) -> Self {
        Self {
            kind: ToastKind::Notice,
            ..Self::success(title)
        }
    }

    /// Something that could not be done: "The folder was not removed".
    pub fn failure(title: impl Into<SharedString>) -> Self {
        Self {
            kind: ToastKind::Failure,
            ..Self::success(title)
        }
    }

    /// Something that goes on ("Copying recipes"), with a ring that turns: it stays. Give it a
    /// [`key`](Self::keyed), and say its end under the same one: the toast becomes it.
    pub fn running(title: impl Into<SharedString>) -> Self {
        Self {
            kind: ToastKind::Running,
            ..Self::success(title)
        }
    }

    /// How much of it is done (0 to 1), as a bar under the lines.
    pub fn share(mut self, share: f32) -> Self {
        self.share = Some(share);
        self
    }

    /// It can be undone: the button `label` runs `run`, and the time left to press it goes
    /// around the icon, which is that of a removal unless [`icon`](Self::icon) gives another.
    pub fn undo(
        mut self,
        label: impl Into<SharedString>,
        run: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.undone = true;
        self.action(label, run)
    }

    /// Its icon, in place of its kind's.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// What is drawn in place of its icon: the picture of who speaks.
    pub fn leading(mut self, draw: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.leading = Some(Rc::new(draw));
        self
    }

    /// It stays until it is answered, dismissed or [withdrawn](withdraw).
    pub fn stays(mut self) -> Self {
        self.stays = true;
        self
    }

    /// The line quotes a title after what it says so far ("Detached from "): the title is drawn
    /// on the line's one line, in emphasis, cut with an ellipsis to the room the words leave, and
    /// the toast's [`title`](Self::title) says it whole.
    pub fn quoted_title(mut self, title: &str) -> Self {
        let title = title.lines().next().unwrap_or_default().trim();
        self.quoted = Some(self.title.clone());
        self.title = format!("{}{title}", self.title).into();
        self
    }

    /// The second line: what follows from it, or why it failed.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// A button beside the lines: its click runs `run`, then the toast leaves. Called again, it
    /// adds a button beside the first. The first is `toast-<n>-action`, the next
    /// `toast-<n>-action-2`, `toast-<n>-action-3`.
    pub fn action(
        self,
        label: impl Into<SharedString>,
        run: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.button(ButtonKind::Secondary, label, run)
    }

    /// As [`Toast::action`], a primary button: the one main answer of a notice (Allow).
    pub fn primary_action(
        self,
        label: impl Into<SharedString>,
        run: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.button(ButtonKind::Primary, label, run)
    }

    /// As [`Toast::action`], a quiet button: the refusal beside the main answer (Deny).
    pub fn quiet_action(
        self,
        label: impl Into<SharedString>,
        run: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.button(ButtonKind::Quiet, label, run)
    }

    fn button(
        mut self,
        kind: ButtonKind,
        label: impl Into<SharedString>,
        run: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.actions.push(Action {
            label: label.into(),
            kind,
            run: Rc::new(run),
        });
        self
    }

    /// The buttons of the toast, in order: their label and their kind.
    pub fn buttons(&self) -> impl Iterator<Item = (&str, ButtonKind)> {
        self.actions.iter().map(|a| (a.label.as_ref(), a.kind))
    }

    /// A click on the lines of the toast, `toast-<n>-open`, runs `run`, then the toast leaves.
    pub fn on_open(mut self, run: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.open = Some(Rc::new(run));
        self
    }

    /// Names what the toast says, so that it is said once: while a toast of the same key is on
    /// screen, pushing another replaces its lines (and its button), stays where it is and stays a
    /// while longer, instead of adding a second one. [`shown`] says whether one is.
    pub fn keyed(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
        self
    }

    pub fn kind(&self) -> ToastKind {
        self.kind
    }

    pub fn is_failure(&self) -> bool {
        self.kind == ToastKind::Failure
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn second_line(&self) -> Option<&str> {
        self.detail.as_deref()
    }

    /// Whether it can be undone.
    pub fn can_undo(&self) -> bool {
        self.undone
    }

    /// How long it stays: none for what stays until it is dismissed.
    fn time(&self) -> Option<Duration> {
        match self.kind {
            _ if self.stays => None,
            _ if self.undone => Some(UNDO_STAYS),
            ToastKind::Success => Some(STAYS),
            ToastKind::Notice => Some(NOTICE_STAYS),
            ToastKind::Failure | ToastKind::Running => None,
        }
    }
}

/// The stack the shell owns, reached by [`toast`].
struct Stack(WeakEntity<ToastStack>);

impl Global for Stack {}

/// Says `toast` in the window's stack. Without a stack (a view tested alone) it is dropped.
pub fn toast(toast: Toast, cx: &mut App) {
    let Some(stack) = cx.try_global::<Stack>().map(|s| s.0.clone()) else {
        return;
    };
    stack.update(cx, |stack, cx| stack.push(toast, cx)).ok();
}

/// Takes the toast with this key off the screen: it folds away with its gap. Nothing when none
/// is shown (it left already).
pub fn withdraw(key: &str, cx: &mut App) {
    let Some(stack) = cx.try_global::<Stack>().map(|s| s.0.clone()) else {
        return;
    };
    stack
        .update(cx, |stack, cx| {
            let number = stack
                .there()
                .find(|live| live.toast.key.as_deref() == Some(key))
                .map(|live| live.number);
            if let Some(number) = number {
                stack.dismiss(number, cx);
            }
        })
        .ok();
}

/// Says how much of the bottom and of the right of the window is taken (by a bar of controls, a
/// column of them): the toasts are in the middle of what is left at the right, never go down to
/// what is taken at the bottom, and move there when it changes. Each call says the
/// whole of it, zero where nothing is taken. A view can call it each time it is drawn: the same
/// value costs nothing. In a window too small, the toast stays inside and covers what is
/// taken.
pub fn keep_off(bottom: Pixels, right: Pixels, cx: &mut App) {
    // Later: a view says it while it is drawn, when a notification would be lost.
    cx.defer(move |cx| {
        let Some(stack) = cx.try_global::<Stack>().map(|s| s.0.clone()) else {
            return;
        };
        let taken = [bottom.max(px(0.)), right.max(px(0.))];
        stack
            .update(cx, |stack, cx| {
                if stack.taken != taken {
                    stack.taken = taken;
                    cx.notify();
                }
            })
            .ok();
    });
}

/// Whether a toast with this key is on screen.
pub fn shown(key: &str, cx: &App) -> bool {
    let Some(stack) = cx.try_global::<Stack>().and_then(|s| s.0.upgrade()) else {
        return false;
    };
    stack
        .read(cx)
        .there()
        .any(|live| live.toast.key.as_deref() == Some(key))
}

/// What is never covered moved: the toasts look for their place again.
pub(crate) fn look_again(cx: &mut App) {
    let Some(stack) = cx.try_global::<Stack>().map(|s| s.0.clone()) else {
        return;
    };
    // Later: it is said while the window is laid out, when a notification would be lost.
    cx.defer(move |cx| {
        stack
            .update(cx, |stack, cx| {
                if stack.there().next().is_some() {
                    cx.notify();
                }
            })
            .ok();
    });
}

/// The time a toast has left, and the ring that shows it: a view of its own, the only one drawn
/// again as it goes.
struct Time {
    id: ElementId,
    icon: Icon,
    total: Duration,
    left: Duration,
    since: Option<Instant>,
    ticks: Option<Task<()>>,
}

impl Time {
    fn left(&self, now: Instant) -> Duration {
        let gone = self
            .since
            .map(|since| now.saturating_duration_since(since))
            .unwrap_or_default();
        self.left.saturating_sub(gone)
    }

    /// Lets it go, and says what is left of it. `ring`: it is seen.
    fn run(&mut self, ring: bool, cx: &mut Context<Self>) -> Duration {
        let now = cx.background_executor().now();
        if self.since.is_none() {
            self.since = Some(now);
            self.ticks = (ring && !cx.reduce_motion()).then(|| {
                cx.spawn(async move |this, cx| {
                    loop {
                        let executor = cx.background_executor().clone();
                        executor.timer(until_tick(executor.now(), 1)).await;
                        if this.update(cx, |_, cx| cx.notify()).is_err() {
                            break;
                        }
                    }
                })
            });
        }
        self.left(now)
    }

    fn hold(&mut self, cx: &mut Context<Self>) {
        self.left = self.left(cx.background_executor().now());
        (self.since, self.ticks) = (None, None);
        cx.notify();
    }
}

impl Render for Time {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let share = match cx.reduce_motion() {
            true => 1.,
            false => {
                self.left(cx.background_executor().now()).as_secs_f32()
                    / self.total.as_secs_f32().max(f32::EPSILON)
            }
        };
        crate::seen::note(&self.id, share);
        div()
            .id(self.id.clone())
            .relative()
            .size(px(30.))
            .flex()
            .items_center()
            .justify_center()
            .child(left(share, p.text.opacity(0.12), p.text.opacity(0.75)))
            .child(icon(self.icon).size(px(16.)).text_color(p.text))
            .test_support()
    }
}

struct Live {
    number: usize,
    toast: Toast,
    time: Entity<Time>,
    /// Takes it away once its time is over.
    ends: Option<Task<()>>,
    /// Its own size, as last laid out.
    own: Rc<Cell<Size<Pixels>>>,
    /// Where it is, known once it was laid out.
    place: Option<Place>,
    /// How far its words are in: those of one behind another are not drawn.
    words: Motion,
    /// Since when it leaves.
    gone: Option<Instant>,
}

struct Place {
    y: Motion,
    width: Motion,
    height: Motion,
    shown: Motion,
}

impl Live {
    fn motions(&mut self) -> impl Iterator<Item = &mut Motion> {
        let place = self.place.iter_mut();
        std::iter::once(&mut self.words)
            .chain(place.flat_map(|p| [&mut p.y, &mut p.width, &mut p.height, &mut p.shown]))
    }
}

/// The toasts of a window, at its top, above everything else.
pub struct ToastStack {
    live: Vec<Live>,
    next: usize,
    /// What is taken at the bottom and at the right, as last said.
    taken: [Pixels; 2],
    /// The room at the right they are on their way off, and how far down the first is.
    right: Motion,
    top: Motion,
    /// The pointer is on them, the keyboard is.
    pointed: bool,
    keyboard: bool,
    /// It only knows what is in it.
    focus: FocusHandle,
    /// What had the focus before one of them did.
    before: Option<FocusHandle>,
    window: Option<WindowId>,
    follows: Vec<Subscription>,
    _escape: Subscription,
}

impl ToastStack {
    /// The window's stack: [`toast`] says results in it from now on. Its toasts are
    /// `toast-<n>`, numbered from 1, each with its button `toast-<n>-dismiss`; the ring of one that
    /// can be undone is `toast-<n>-left`, how much is left noted in `seen` under it.
    pub fn new(cx: &mut Context<Self>) -> Self {
        let this = cx.entity().downgrade();
        cx.set_global(Stack(this));
        // Told of a key nothing else took.
        let escape = cx.observe_keystrokes(|this, event, window, cx| {
            let key = &event.keystroke;
            if key.key != "escape"
                || key.modifiers.modified()
                || event.action.is_some()
                || this.window != Some(window.window_handle().window_id())
                || overlay_open(window, cx)
            {
                return;
            }
            if let Some(newest) = this.there().last().map(|live| live.number) {
                this.leave(newest, window, cx);
            }
        });
        Self {
            live: Vec::new(),
            next: 0,
            taken: [px(0.); 2],
            right: Motion::settled(0.),
            top: Motion::settled(TOP),
            pointed: false,
            keyboard: false,
            focus: cx.focus_handle(),
            before: None,
            window: None,
            follows: Vec::new(),
            _escape: escape,
        }
    }

    pub fn push(&mut self, toast: Toast, cx: &mut Context<Self>) {
        // A toast said again replaces the one on screen under its key.
        let said = toast.key.clone().and_then(|key| {
            let same = |live: &Live| live.gone.is_none() && live.toast.key.as_ref() == Some(&key);
            self.live.iter().position(same)
        });
        let at = match said {
            Some(at) => {
                let now = cx.background_executor().now();
                let reduce = cx.reduce_motion();
                let live = &mut self.live[at];
                if live.toast.kind != toast.kind {
                    let to = live.words.target();
                    live.words
                        .play(SWAP_FROM * to, to, Duration::ZERO, ENTER, now, reduce);
                }
                live.toast = toast;
                at
            }
            None => {
                self.next += 1;
                let id = ElementId::Name(format!("toast-{}-left", self.next).into());
                self.live.push(Live {
                    number: self.next,
                    toast,
                    time: cx.new(|_| Time {
                        id,
                        icon: Icon::Trash,
                        total: Duration::ZERO,
                        left: Duration::ZERO,
                        since: None,
                        ticks: None,
                    }),
                    ends: None,
                    own: Rc::default(),
                    place: None,
                    words: Motion::settled(1.),
                    gone: None,
                });
                self.live.len() - 1
            }
        };
        let live = &self.live[at];
        let total = live.toast.time().unwrap_or_default();
        let sign = live.toast.icon.unwrap_or(Icon::Trash);
        live.time.update(cx, |time, _| {
            (time.icon, time.total, time.left) = (sign, total, total);
            (time.since, time.ticks) = (None, None);
        });
        self.time(at, cx);
        cx.notify();
    }

    /// Those that are not leaving, the oldest first.
    fn there(&self) -> impl DoubleEndedIterator<Item = &Live> {
        self.live.iter().filter(|live| live.gone.is_none())
    }

    /// The toasts on screen, oldest first.
    pub fn toasts(&self) -> impl Iterator<Item = &Toast> {
        self.there().map(|live| &live.toast)
    }

    /// Whether the pointer or the keyboard is on them: they are unfolded, and their time stands
    /// still.
    fn held(&self) -> bool {
        self.pointed || self.keyboard
    }

    /// Lets the time of the toast at `at` go, or holds it.
    fn time(&mut self, at: usize, cx: &mut Context<Self>) {
        let held = self.held();
        let live = &mut self.live[at];
        live.ends = None;
        if live.gone.is_some() || live.toast.time().is_none() {
            return;
        }
        if held {
            live.time.update(cx, |time, cx| time.hold(cx));
            return;
        }
        let (number, ring) = (live.number, live.toast.undone);
        let left = live.time.update(cx, |time, cx| time.run(ring, cx));
        live.ends = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(left).await;
            this.update(cx, |this, cx| this.dismiss(number, cx)).ok();
        }));
    }

    fn hold(&mut self, pointed: bool, keyboard: bool, cx: &mut Context<Self>) {
        if (self.pointed, self.keyboard) == (pointed, keyboard) {
            return;
        }
        let held = self.held();
        (self.pointed, self.keyboard) = (pointed, keyboard);
        if self.held() != held {
            for at in 0..self.live.len() {
                self.time(at, cx);
            }
        }
        cx.notify();
    }

    pub fn dismiss(&mut self, number: usize, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        let going = |live: &&mut Live| live.number == number && live.gone.is_none();
        if let Some(live) = self.live.iter_mut().find(going) {
            (live.gone, live.ends) = (Some(now), None);
            live.time.update(cx, |time, cx| time.hold(cx));
            if let Some(place) = &mut live.place {
                let up = place.y.target() - TOP;
                place.y.animate(up, PANEL, now, reduce);
                place.shown.animate(0., PANEL, now, reduce);
            }
        }
        if self.there().next().is_none() {
            // Nothing tells that the pointer left what is no longer there.
            self.pointed = false;
        }
        cx.notify();
    }

    /// [`dismiss`](Self::dismiss), from the toast itself or by a key: the focus goes to the others,
    /// or back where it was.
    fn leave(&mut self, number: usize, window: &mut Window, cx: &mut Context<Self>) {
        let within = self.focus.contains_focused(window, cx);
        self.dismiss(number, cx);
        if !within {
            return;
        }
        if self.there().next().is_some() {
            window.focus(&self.focus, cx);
            return;
        }
        match self.before.take() {
            Some(before) => window.focus(&before, cx),
            None => window.blur(cx),
        }
    }

    /// Follows the keyboard onto the toasts and off them.
    fn follow_keyboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.window = Some(window.window_handle().window_id());
        if self.follows.is_empty() {
            let focus = self.focus.clone();
            self.follows = vec![
                cx.on_focus_in(&focus, window, |_, _, cx| cx.notify()),
                cx.on_focus_out(&focus, window, |_, _, _, cx| cx.notify()),
            ];
        }
        let within = self.focus.contains_focused(window, cx);
        if !within {
            self.before = window.focused(cx);
        }
        self.hold(self.pointed, within, cx);
    }

    /// How far down the pile, `size` around `centre`, is: under what it would cover, as long as it
    /// stays in the window and off what is taken at the bottom.
    fn free_top(&self, centre: Pixels, size: Size<Pixels>, window: &Window, cx: &App) -> f32 {
        let places = crate::uncovered::places(window, cx);
        let least = window.viewport_size().height - self.taken[0] - px(GAP);
        let mut top = px(TOP);
        loop {
            let pile = Bounds {
                origin: point(centre - size.width / 2., top),
                size,
            };
            let covered = places.iter().filter(|place| place.intersects(&pile));
            let Some(under) = covered.map(|place| place.bottom()).reduce(|a, b| a.max(b)) else {
                return f32::from(top);
            };
            top = under + px(GAP);
            if top + size.height > least {
                return TOP;
            }
        }
    }

    /// Gives each its place: the newest first, the others behind it or, unfolded, under it.
    /// Returns the room they take, from the top of the first.
    fn arrange(&mut self, now: Instant, reduce: bool) -> Size<Pixels> {
        let open = self.held();
        let mut room = [0_f32; 2];
        let mut under = 0.;
        let mut front = Size::<Pixels>::default();
        let there = self.live.iter_mut().rev().filter(|l| l.gone.is_none());
        for (at, live) in there.enumerate() {
            let own = live.own.get();
            if at == 0 {
                front = own;
            }
            // Laid out in this frame for the first time: it has its place in the next one.
            if own.height == px(0.) || front.height == px(0.) {
                continue;
            }
            let row = at.min(MOST - 1) as f32;
            let less = 1. - SMALLER * row;
            let (y, width, height) = match open {
                true => (under, f32::from(own.width), f32::from(own.height)),
                false => (
                    PEEK * row,
                    f32::from(front.width) * less,
                    f32::from(front.height) * less,
                ),
            };
            let seen = at < MOST;
            if seen {
                if open {
                    under += height + GAP;
                }
                room = [room[0].max(width), room[1].max(y + height)];
            }
            let shown = if seen { 1. } else { 0. };
            let words = if open || at == 0 { 1. } else { 0. };
            let to = |motion: &mut Motion, target: f32, over: Duration| {
                if (motion.target() - target).abs() > 0.01 {
                    motion.animate(target, over, now, reduce);
                }
            };
            match &mut live.place {
                Some(place) => {
                    to(&mut place.y, y, PANEL);
                    to(&mut place.width, width, PANEL);
                    to(&mut place.height, height, PANEL);
                    to(&mut place.shown, shown, PANEL);
                    to(&mut live.words, words, HOVER);
                }
                // It comes down from over the window.
                None => {
                    let mut place = Place {
                        y: Motion::settled(y),
                        width: Motion::settled(width),
                        height: Motion::settled(height),
                        shown: Motion::settled(0.),
                    };
                    let above = y - height * 1.3;
                    place.y.play(above, y, Duration::ZERO, PANEL, now, reduce);
                    place
                        .shown
                        .play(0., shown, Duration::ZERO, PANEL, now, reduce);
                    live.words = Motion::settled(words);
                    live.place = Some(place);
                }
            }
        }
        Size {
            width: px(room[0]),
            height: px(room[1]),
        }
    }

    /// The toast at `at`, at most `room` wide. `stops`: the Tab key reaches its buttons.
    fn card(
        &self,
        at: usize,
        room: Pixels,
        stops: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let now = cx.background_executor().now();
        let live = &self.live[at];
        let (number, toast) = (live.number, &live.toast);
        let name = |part: &str| ElementId::Name(format!("toast-{number}-{part}").into());
        let failed = toast.is_failure();
        let two = toast.detail.is_some() || toast.share.is_some();
        let edge = look().border;

        let (glyph, ink) = match toast.kind {
            ToastKind::Failure => (Icon::Warning, p.fail),
            ToastKind::Success | ToastKind::Running => (Icon::Check, p.ok),
            ToastKind::Notice => (Icon::Bell, p.text),
        };
        let lead = match &toast.leading {
            Some(draw) => draw(window, cx),
            None if toast.undone => div()
                .ml(px(-6.))
                .child(live.time.clone())
                .into_any_element(),
            None => {
                let mark = div()
                    .mt(px(lowered(FontRole::Ui, 13., 20.)))
                    .h(px(20.))
                    .flex()
                    .items_center();
                match toast.kind {
                    ToastKind::Running => mark.child(
                        ProgressRing::unknown(name("turning"))
                            .size(px(16.))
                            .ink(p.run),
                    ),
                    _ => mark.child(
                        icon(toast.icon.unwrap_or(glyph))
                            .size(px(17.))
                            .text_color(ink),
                    ),
                }
                .into_any_element()
            }
        };
        let title = match &toast.quoted {
            Some(before) => {
                let title = toast
                    .title
                    .strip_prefix(before.as_ref())
                    .unwrap_or_default();
                div()
                    .text_lines(FontRole::Ui, 13., 20.)
                    .child(quoted(
                        format!("toast-{number}-title"),
                        before,
                        title,
                        "",
                        window,
                        cx,
                    ))
                    .into_any_element()
            }
            None => {
                let id = name("title");
                changing(name("title-line"), toast.title.clone(), move |title| {
                    div()
                        .id(id)
                        .text_lines(FontRole::Ui, 13., 20.)
                        .medium()
                        .child(title)
                        .test_support()
                        .into_any_element()
                })
                .into_any_element()
            }
        };
        let detail = toast.detail.clone().map(|detail| {
            div()
                .id(name("detail"))
                .mt(px(1.))
                .text_lines(FontRole::Ui, 12.5, 19.)
                .text_color(p.mute)
                .child(detail)
                .test_support()
        });
        let bar = toast.share.map(|share| {
            div()
                .mt(px(8.))
                .mb(px(3.))
                .min_w(px(210.))
                .child(Progress::new(name("bar"), share).level(p.run))
        });
        let words = div()
            .flex_1()
            .min_w_0()
            .pr(px(6.))
            .child(title)
            .children(detail)
            .children(bar);
        // Beside buttons they keep some room, or what they take when that is less: a letter is about
        // this wide.
        let least = match toast.actions.is_empty() {
            true => 0.,
            false => (toast.title.chars().count() as f32 * 5. + 28.).min(WORDS),
        };
        let body = div()
            .id(name("open"))
            .flex_1()
            .min_w(px(least).min(room / 2.))
            .flex()
            .map(|d| {
                if two {
                    d.items_start()
                } else {
                    d.items_center()
                }
            })
            .gap(px(11.))
            .child(lead)
            .child(words);
        let body = match toast.open.clone() {
            Some(run) => {
                let this = cx.entity().downgrade();
                let body = body
                    .named(Role::Button, toast.title.clone())
                    .cursor_pointer()
                    .clicked(window, move |_, window, cx| {
                        run(window, cx);
                        this.update(cx, |this, cx| this.leave(number, window, cx))
                            .ok();
                    });
                hoverable(body, move |d, t| {
                    d.surface(
                        Surface::new(Round::Control.or(px(8.))).fill(p.hover.opacity(t * 0.5)),
                    )
                })
                .into_any_element()
            }
            None => body.into_any_element(),
        };
        let actions = toast.actions.iter().enumerate().map(|(at, action)| {
            let (this, run) = (cx.entity().downgrade(), action.run.clone());
            let id = match at {
                0 => name("action"),
                at => name(&format!("action-{}", at + 1)),
            };
            let button = match action.kind {
                ButtonKind::Primary => Button::primary(id, action.label.clone()),
                ButtonKind::Quiet => Button::quiet(id, action.label.clone()),
                _ => Button::secondary(id, action.label.clone()),
            }
            .pill();
            let button = match stops {
                true => button.own_stop(),
                false => button,
            };
            button.on_click(move |_, window, cx| {
                run(window, cx);
                this.update(cx, |this, cx| this.leave(number, window, cx))
                    .ok();
            })
        });
        let actions = (!toast.actions.is_empty()).then(|| {
            div()
                .max_w_full()
                .flex()
                .flex_wrap()
                .justify_end()
                .gap(px(4.))
                .children(actions)
        });
        let inside = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_end()
            .gap_x(px(8.))
            .gap_y(px(8.))
            .child(body)
            .children(actions);

        let own = live.own.clone();
        let measure = canvas(
            move |bounds: Bounds<Pixels>, window, _| {
                let seen = bounds.size.map(|side| side + edge * 2.);
                let was = own.replace(seen);
                if (was.width - seen.width).abs() > px(0.5)
                    || (was.height - seen.height).abs() > px(0.5)
                {
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        // Laid out free of the card, whose size is on its way.
        let whole = div()
            .relative()
            .flex_none()
            .max_w((room - edge * 2.).max(px(0.)))
            .min_h(px(44.) - edge * 2.)
            .flex()
            .items_center()
            .gap(px(4.))
            .pr(px(8.))
            .map(|d| match two {
                true => d.pl(px(14.)).py(px(11.)),
                false => d.pl(px(13.)).py(px(6.)),
            })
            .opacity(live.words.value(now))
            .child(inside)
            .child(self.cross(number, stops, window, cx))
            .child(measure);

        let label = match &toast.detail {
            Some(detail) => format!("{} {detail}", toast.title),
            None => toast.title.to_string(),
        };
        let shape = match two {
            true => Surface::new(Round::Dialog.or(px(20.))),
            false => Surface::full(),
        };
        let place = live.place.as_ref();
        div()
            .id(ElementId::Name(format!("toast-{number}").into()))
            .named(
                match failed {
                    true => Role::Alert,
                    false => Role::Status,
                },
                label,
            )
            // Read out as it comes: a failure at once, a result when the reader is done.
            .noting(move |node| {
                node.set_live(match failed {
                    true => Region::Assertive,
                    false => Region::Polite,
                })
            })
            .occlude()
            .flex_none()
            .flex()
            .items_start()
            .when_some(place, |d, place| {
                d.w(px(place.width.value(now)))
                    .h(px(place.height.value(now)))
                    .overflow_hidden()
            })
            .opacity(place.map_or(0., |place| place.shown.value(now)))
            .surface(shape.fill(p.card).line(p.line2))
            .afloat(Afloat::Toast, 1., &p)
            .ui_text()
            .text_color(p.text)
            .child(whole)
            .test_support()
            .into_any_element()
    }

    fn cross(
        &self,
        number: usize,
        stops: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let id = ElementId::Name(format!("toast-{number}-dismiss").into());
        let focus = window
            .use_keyed_state(part(&id, "focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone()
            .tab_stop(stops);
        let (ring, ring_ink) = focus_ring(&id, &focus, window, cx);
        let cross = div()
            .id(id)
            .named(Role::Button, "Dismiss")
            .flex_none()
            .size(px(28.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            // It only knows what is in it: a press on it gives it no focus.
            .on_any_mouse_down(|_, window, _| window.prevent_default())
            .clicked(
                window,
                cx.listener(move |this, _, window, cx| this.leave(number, window, cx)),
            );
        hoverable(cross, move |d, t| {
            let ink = mix(p.mute, p.text, t);
            d.surface(Surface::full().fill(hover_over(&p).opacity(t)))
                .child(icon(Icon::Close).size(px(14.)).text_color(ink))
                .children((ring > 0.).then(|| {
                    div()
                        .absolute()
                        .inset_0()
                        .surface(Surface::full().ring(ring_ink.opacity(ring)))
                }))
        })
        .track_focus(Some(focus))
        .into_any_element()
    }
}

impl Render for ToastStack {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow_keyboard(window, cx);
        let now = cx.background_executor().now();
        let reduce = cx.reduce_motion();
        self.live.retain(|live| {
            live.gone
                .is_none_or(|at| !reduce && now.saturating_duration_since(at) < lasting(PANEL))
        });
        // With no toast on screen there is nothing to move: the next one comes at its place.
        let still = reduce || self.live.iter().all(|live| live.place.is_none());
        let taken = f32::from(self.taken[1]);
        if self.right.target() != taken {
            self.right.animate(taken, PANEL, now, still);
        }
        let viewport = window.viewport_size();
        // What is taken gives way before a toast is too narrow to be read.
        let right = px(self.right.value(now))
            .min(viewport.width - px(WORDS * 2.))
            .max(px(0.));
        let centre = (viewport.width - right) / 2.;
        let room = (viewport.width - right - px(2. * SIDE))
            .min(px(WIDTH))
            .max(px(0.));
        let pile = self.arrange(now, reduce);
        // Not while it is held: it would leave from under the pointer.
        if pile.height > px(0.) && !self.held() {
            let top = self.free_top(centre, pile, window, cx);
            if self.top.target() != top {
                self.top.animate(top, PANEL, now, still);
            }
        }
        let mut running = false;
        let motions = self.live.iter_mut().flat_map(Live::motions);
        for motion in motions.chain([&mut self.right, &mut self.top]) {
            running |= motion.is_running(now);
            motion.settle(now);
        }
        if running || self.live.iter().any(|live| live.gone.is_some()) {
            window.request_animation_frame();
        }
        if self.live.is_empty() {
            return div().into_any_element();
        }

        let open = self.held();
        let around = px(if open { AROUND } else { 0. });
        let count = self.there().count();
        let mut behind = count;
        let mut cards = Vec::new();
        // The newest is drawn last, over the others.
        for at in 0..self.live.len() {
            let live = &self.live[at];
            if live.gone.is_none() {
                behind -= 1;
            }
            let place = live.place.as_ref();
            let (y, shown) = place.map_or((0., 0.), |place| {
                (
                    place.y.value(now),
                    place.shown.value(now).max(place.shown.target()),
                )
            });
            if place.is_some() && shown == 0. {
                continue;
            }
            let stops = live.gone.is_none() && (open || behind == 0);
            // Its place in the window, for a client: over an open dialog.
            let card = window.with_id(OVER_DIALOGS, |window| {
                self.card(at, room, stops, window, cx)
            });
            cards.push(
                div()
                    .absolute()
                    .top(around + px(y))
                    .left(around + (pile.width - room) / 2.)
                    .w(room)
                    .flex()
                    .justify_center()
                    .child(card),
            );
        }
        let this = cx.entity().downgrade();
        let watch = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let (moved, left) = (this.clone(), this.clone());
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        let on = bounds.contains(&event.position);
                        moved
                            .update(cx, |this, cx| this.hold(on, this.keyboard, cx))
                            .ok();
                    }
                });
                window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        left.update(cx, |this, cx| this.hold(false, this.keyboard, cx))
                            .ok();
                    }
                });
            },
        )
        .absolute()
        .inset_0();
        deferred(
            anchored().position(point(px(0.), px(0.))).child(
                div().w(viewport.width).h(viewport.height).child(
                    div()
                        .id(OVER_DIALOGS)
                        .track_focus(&self.focus)
                        // It only knows what is in it: a press on it gives it no focus.
                        .on_any_mouse_down(|_, window, _| window.prevent_default())
                        .absolute()
                        .top(px(self.top.value(now)) - around)
                        .left(centre - pile.width / 2. - around)
                        .w(pile.width + around * 2.)
                        .h(pile.height + around * 2.)
                        .children(cards)
                        .child(watch),
                ),
            ),
        )
        .priority(layer::TOAST)
        .into_any_element()
    }
}
