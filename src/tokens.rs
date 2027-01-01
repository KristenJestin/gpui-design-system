//! What an application gives of its design by name, beside its [`Look`](crate::Look): how round
//! each kind of surface is, the scale of its texts, its spacing steps, the soft shadow of what
//! floats, how long and along which curve things move, a few heights and the focus ring. Given at
//! [`init_with_tokens`](crate::init_with_tokens); everything is optional, and
//! [`Tokens::default`] is the kit's own design, drawn exactly as without it.
//!
//! It is a value beside `Look` for the reason [`Typeset`](crate::Typeset) is one: an application
//! writes a `Look` field by field, and a field more would break it. It is kept where the look is,
//! for the thread that runs the application.
//!
//! A component names what it draws (`Round::Card`, `Afloat::Menu`, a text of 13 px in the
//! interface face) with the value of the kit's own design, and what the application gave under
//! that name takes its place.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{BoxShadow, FontWeight, Hsla, Pixels, point, px};

use crate::look::{Look, Radius, Role};
use crate::motion::{self, Curve};
use crate::theme::{Palette, radius};
use crate::typography::FontRole;

/// How round a kind of surface is, by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Round {
    /// A tag, a box to tick, a picture in a line, a tooltip, a small button inside a control.
    Small,
    /// The controls and the lines of a list or of a menu.
    Control,
    /// Cards, menus.
    Card,
    /// Dialogs, a field as large as one, a toast of several lines.
    Dialog,
}

impl Round {
    /// This radius for a surface the kit's own design gives `own` px.
    pub(crate) fn or(self, own: Pixels) -> Radius {
        Radius::Named {
            round: self,
            own,
            grown: px(0.),
        }
    }
}

/// The named radii. What is round by nature (a pill, a dot) stays half its height, and a look
/// whose [`Corners`](crate::Corners) are square or notched has none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radii {
    pub small: Pixels,
    pub control: Pixels,
    pub card: Pixels,
    pub dialog: Pixels,
}

impl Default for Radii {
    /// The nearest names for the kit's own radii, which differ a little within one name.
    fn default() -> Self {
        Self {
            small: radius::PILL,
            control: radius::BUTTON,
            card: radius::CARD,
            dialog: px(14.),
        }
    }
}

impl Radii {
    fn of(&self, round: Round) -> Pixels {
        match round {
            Round::Small => self.small,
            Round::Control => self.control,
            Round::Card => self.card,
            Round::Dialog => self.dialog,
        }
    }
}

/// A step of the scale of the texts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextStep {
    /// The title of a page.
    Title,
    /// A title larger than a page's.
    Large,
    /// The title of a section, a card, a dialog.
    Heading,
    /// A text to be read at length.
    Reading,
    /// The words of the interface and of its controls.
    Interface,
    /// What is said under or beside them.
    Detail,
    /// Code and paths.
    Code,
    /// The smallest: a count, a tag, a caption.
    Small,
}

impl TextStep {
    const COUNT: usize = 8;

    /// The step a text of the kit is on, by its face and its size in the kit's own design.
    fn at(role: FontRole, size: f32) -> Self {
        match role {
            FontRole::Title if size > 18. => Self::Title,
            FontRole::Title => Self::Heading,
            FontRole::Mono if size >= 12. => Self::Code,
            FontRole::Mono => Self::Small,
            FontRole::Ui | FontRole::Control => match size {
                size if size > 20. => Self::Large,
                size if size > 16.5 => Self::Title,
                size if size > 14.5 => Self::Reading,
                size if size >= 13. => Self::Interface,
                size if size >= 12. => Self::Detail,
                _ => Self::Small,
            },
        }
    }

    /// The kit's own.
    fn own(self) -> TextStyle {
        let (size, line, weight) = match self {
            Self::Title => (22., 30., 600.),
            Self::Large => (24., 32., 600.),
            Self::Heading => (15., 22., 600.),
            Self::Reading => (15., 24.75, 400.),
            Self::Interface => (13.5, 20.25, 400.),
            Self::Detail => (12.5, 18., 400.),
            Self::Code => (12., 17., 400.),
            Self::Small => (11.5, 16., 400.),
        };
        TextStyle::new(size, line, weight)
    }
}

/// A text's size and its line in pixels, and its weight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    pub line: f32,
    pub weight: f32,
}

impl TextStyle {
    pub fn new(size: f32, line: f32, weight: f32) -> Self {
        Self { size, line, weight }
    }
}

/// What floats over the page, each kind with a soft shadow of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Afloat {
    /// None in the kit's own design.
    Tooltip,
    /// A menu, a select's list, a popover.
    Menu,
    /// A button that floats over the page.
    Action,
    Toast,
    Dialog,
    /// A drawer on the left.
    Drawer,
    /// A drawer on the right.
    DrawerRight,
    /// The drawer of a detail, on the right, over a page that stays in use.
    Detail,
    /// What a hand carries.
    Held,
}

impl Afloat {
    const COUNT: usize = 9;

    fn own(self) -> Option<SoftShadow> {
        let soft = |x: f32, y: f32, blur: f32, spread: f32, strength: f32| {
            Some(SoftShadow {
                x: px(x),
                y: px(y),
                blur: px(blur),
                spread: px(spread),
                strength,
            })
        };
        match self {
            Self::Tooltip => None,
            Self::Menu => soft(0., 12., 32., 0., 0.5),
            Self::Action => soft(0., 8., 24., 0., 0.5),
            Self::Toast => soft(0., 14., 36., 0., 0.55),
            Self::Dialog => soft(0., 24., 60., 0., 0.6),
            Self::Drawer => soft(20., 0., 40., -20., 0.8),
            Self::DrawerRight => soft(-20., 0., 40., -20., 0.8),
            Self::Detail => soft(-24., 0., 60., 0., 0.5),
            Self::Held => soft(0., 6., 16., 0., 0.5),
        }
    }
}

/// A soft shadow, in [`Palette::shadow`] at `strength` (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoftShadow {
    pub x: Pixels,
    pub y: Pixels,
    pub blur: Pixels,
    pub spread: Pixels,
    pub strength: f32,
}

impl SoftShadow {
    /// A shadow straight under what floats, in the palette's shadow colour as it is.
    pub fn new(y: Pixels, blur: Pixels) -> Self {
        Self {
            x: px(0.),
            y,
            blur,
            spread: px(0.),
            strength: 1.,
        }
    }

    fn drawn(self, shown: f32, palette: &Palette) -> BoxShadow {
        BoxShadow {
            color: palette.shadow.opacity(self.strength * shown),
            offset: point(self.x, self.y),
            blur_radius: self.blur,
            spread_radius: self.spread,
            inset: false,
        }
    }
}

/// How long things move. The kit's constants ([`motion`]) are the names: what is
/// moved over `motion::HOVER` lasts what is given here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Durations {
    pub hover: Duration,
    pub press: Duration,
    pub enter: Duration,
    pub panel: Duration,
    pub modal: Duration,
    pub cover: Duration,
}

impl Default for Durations {
    fn default() -> Self {
        Self {
            hover: motion::HOVER,
            press: motion::PRESS,
            enter: motion::ENTER,
            panel: motion::PANEL,
            modal: motion::MODAL,
            cover: motion::COVER,
        }
    }
}

/// Heights that [`Sizes`](crate::Sizes) does not hold. `None` is the kit's own.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heights {
    /// A select's field, when it is not as high as the other fields (`Sizes::field`).
    pub select: Option<Pixels>,
    /// The least height of a line of a list, of a tree or of a menu.
    pub row: Option<Pixels>,
    /// The least height of a line in a card: a setting.
    pub setting: Option<Pixels>,
    /// The least height of a page's title line.
    pub header: Option<Pixels>,
    /// A switch's track: 18 px. Its width and its knob follow.
    pub switch: Option<Pixels>,
}

/// Which role of the palette is drawn where an application may want another than the kit's.
/// `None` is the kit's own. A role and not a colour, so that it follows every theme.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Paints {
    /// The fill of a secondary button, which then has no border. None: a border and no fill.
    pub secondary: Option<Role>,
    /// The pointer's fill over a card, in a menu or a list that floats, and on a button with no
    /// fill of its own. None: [`Role::Hover`], as everywhere else.
    pub hover_over: Option<Role>,
    /// The fill of a select under the pointer or open. None: its border moves instead.
    pub field_over: Option<Role>,
    /// The highlight of a segmented control, whose word is then in the text's ink. None: the
    /// primary, and the ink on it.
    pub segment: Option<Role>,
    /// The words of a menu's entry at rest. Its icon is a step quieter: [`Role::Mute`], or the
    /// entry's own ink when it is destructive. None: [`Role::Mute`], the icon in [`Role::Faint`].
    pub entry: Option<Role>,
    /// The edge of a card: [`Role::Card`] draws none. None: [`Role::Line`].
    pub card_line: Option<Role>,
    /// The surface of a dialog. None: [`Role::Card`].
    pub dialog: Option<Role>,
}

/// How a dialog is framed. `None` is the kit's own.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dialogs {
    /// The step its title is on: [`TextStep::Heading`].
    pub title: Option<TextStep>,
    /// The space on each side of what it holds: 24 px.
    pub side: Option<Pixels>,
    /// The width of one that is not wide: [`space::DIALOG`](crate::space::DIALOG).
    pub width: Option<Pixels>,
    /// A line over its buttons.
    pub foot_line: bool,
}

/// What an application gives by name. `Tokens::default()` gives nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tokens {
    radii: Option<Radii>,
    /// By [`TextStep`], in its order.
    texts: [Option<TextStyle>; TextStep::COUNT],
    label: Option<f32>,
    steps: Vec<Pixels>,
    /// By [`Afloat`], in its order.
    shadows: [Option<SoftShadow>; Afloat::COUNT],
    durations: Durations,
    curve: Curve,
    small_curve: Curve,
    heights: Heights,
    ring: Option<Pixels>,
    icon: Option<Pixels>,
    apart: Pixels,
    plain_headings: bool,
    paints: Paints,
    dialogs: Dialogs,
}

impl Tokens {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn radii(mut self, radii: Radii) -> Self {
        self.radii = Some(radii);
        self
    }

    /// The size, the line and the weight of `step`: every text of the kit on that step takes
    /// them. The face stays the look's.
    pub fn text(mut self, step: TextStep, style: TextStyle) -> Self {
        self.texts[step as usize] = Some(style);
        self
    }

    /// The weight of the words of a button and of a label, between the text's and a title's: 500.
    pub fn label_weight(mut self, weight: f32) -> Self {
        self.label = Some(weight);
        self
    }

    /// The spacing steps, the smallest first: each step of the kit's own scale
    /// ([`space`](crate::space)) is drawn at the nearest, the larger when it is half way.
    pub fn steps(mut self, steps: impl IntoIterator<Item = Pixels>) -> Self {
        self.steps = steps.into_iter().collect();
        self
    }

    /// The soft shadow of what floats. A look with a hard [`Shadow`](crate::Shadow) draws that one.
    pub fn shadow(mut self, afloat: Afloat, shadow: SoftShadow) -> Self {
        self.shadows[afloat as usize] = Some(shadow);
        self
    }

    pub fn durations(mut self, durations: Durations) -> Self {
        self.durations = durations;
        self
    }

    /// The curve everything moves along.
    pub fn curve(mut self, curve: Curve) -> Self {
        self.curve = curve;
        self
    }

    /// The curve of small things alone (a switch's knob, a tick, a dot): it may go a little past
    /// its end and come back.
    pub fn small_curve(mut self, curve: Curve) -> Self {
        self.small_curve = curve;
        self
    }

    pub fn heights(mut self, heights: Heights) -> Self {
        self.heights = heights;
        self
    }

    /// The width of the focus ring: the look's border otherwise. Its colour is the palette's
    /// ([`Palette::focus`]).
    pub fn ring(mut self, width: Pixels) -> Self {
        self.ring = Some(width);
        self
    }

    /// The side of the icon of a control: a button's, a menu's entry's, a search field's. The
    /// kit's own are 13 to 15 px; the small marks (a chevron, a tick) keep their size.
    pub fn icon(mut self, side: Pixels) -> Self {
        self.icon = Some(side);
        self
    }

    /// The space between two lines one can touch, in every list, menu and choice of the kit: none in
    /// its own design. Lines parted by a rule keep none. A line that comes, goes or moves takes it
    /// with it. [`lines_apart`](Self::lines_apart) gives it to the lists the application stacks.
    pub fn apart(mut self, gap: Pixels) -> Self {
        self.apart = gap;
        self
    }

    /// The heading of a [`Group`](crate::Group), and a
    /// [`section_label`](crate::section_label), in plain words: the interface's face, quiet, the
    /// count beside the name and the chevron after them. In the kit's own design they are in mono
    /// capitals, after the chevron.
    pub fn plain_headings(mut self) -> Self {
        self.plain_headings = true;
        self
    }

    pub fn paints(mut self, paints: Paints) -> Self {
        self.paints = paints;
        self
    }

    pub fn dialogs(mut self, dialogs: Dialogs) -> Self {
        self.dialogs = dialogs;
        self
    }

    /// The radius of `round`, for a surface the application draws itself.
    pub fn radius(&self, round: Round) -> Pixels {
        self.radii.unwrap_or_default().of(round)
    }

    /// The size, the line and the weight of `step`.
    pub fn text_style(&self, step: TextStep) -> TextStyle {
        self.texts[step as usize].unwrap_or_else(|| step.own())
    }

    /// The shadow of what floats, in the colours of `palette`; none when it has none.
    pub fn soft_shadow(&self, afloat: Afloat, palette: &Palette) -> Option<BoxShadow> {
        self.drawn(afloat, 1., palette)
    }

    fn drawn(&self, afloat: Afloat, shown: f32, palette: &Palette) -> Option<BoxShadow> {
        let shadow = self.shadows[afloat as usize].or_else(|| afloat.own())?;
        Some(shadow.drawn(shown, palette))
    }

    pub fn height(&self) -> Heights {
        self.heights
    }

    /// The space between two lines one can touch.
    pub fn lines_apart(&self) -> Pixels {
        self.apart
    }

    /// Its heights, and the space between two lines, on the grid of `look`.
    fn resolved(&self, look: &Look) -> Self {
        let snap = |height: Option<Pixels>| height.map(|height| look.snap(height));
        let mut tokens = self.clone();
        tokens.heights = Heights {
            select: snap(self.heights.select),
            row: snap(self.heights.row),
            setting: snap(self.heights.setting),
            header: snap(self.heights.header),
            switch: snap(self.heights.switch),
        };
        tokens.apart = look.snap(self.apart);
        tokens
            .steps
            .sort_by(|a, b| f32::from(*a).total_cmp(&f32::from(*b)));
        tokens
    }
}

thread_local! {
    static CURRENT: RefCell<Rc<Tokens>> = RefCell::new(Rc::new(Tokens::default()));
}

/// What the application gave by name, for what it draws itself; nothing before
/// [`init_with_tokens`](crate::init_with_tokens).
pub fn tokens() -> Rc<Tokens> {
    CURRENT.with(|current| current.borrow().clone())
}

pub(crate) fn install(tokens: &Tokens, look: &Look) {
    let resolved = Rc::new(tokens.resolved(look));
    CURRENT.with(|current| *current.borrow_mut() = resolved);
}

/// `own`, or the radius given under the name of `round`.
pub(crate) fn rounded(round: Round, own: Pixels) -> Pixels {
    tokens().radii.map_or(own, |radii| radii.of(round))
}

/// The step given for a text the kit's own design sets at `size` px in the face of `role`.
pub(crate) fn given_text(role: FontRole, size: f32) -> Option<TextStyle> {
    tokens().texts[TextStep::at(role, size) as usize]
}

/// The weight of a label.
pub(crate) fn label_weight() -> FontWeight {
    tokens().label.map_or(FontWeight::MEDIUM, FontWeight)
}

/// `own`, a step of the kit's scale, or the nearest of the steps given.
pub(crate) fn step(own: Pixels) -> Pixels {
    let away = |step: Pixels| (f32::from(step) - f32::from(own)).abs();
    let tokens = tokens();
    let steps = tokens.steps.iter().copied();
    steps
        .reduce(|near, step| if away(step) <= away(near) { step } else { near })
        .unwrap_or(own)
}

/// The shadow of what floats, drawn `shown` (0 to 1) of the way.
pub(crate) fn afloat(afloat: Afloat, shown: f32, palette: &Palette) -> Option<BoxShadow> {
    tokens().drawn(afloat, shown, palette)
}

/// The shadow the application gave to what floats, if it did.
pub(crate) fn given_shadow(afloat: Afloat, palette: &Palette) -> Option<BoxShadow> {
    Some(tokens().shadows[afloat as usize]?.drawn(1., palette))
}

/// How long what is moved over `named`, a duration of the kit, lasts.
pub(crate) fn lasting(named: Duration) -> Duration {
    let given = tokens().durations;
    [
        (motion::HOVER, given.hover),
        (motion::PRESS, given.press),
        (motion::ENTER, given.enter),
        (motion::PANEL, given.panel),
        (motion::MODAL, given.modal),
        (motion::COVER, given.cover),
    ]
    .into_iter()
    .find_map(|(name, lasts)| (name == named).then_some(lasts))
    .unwrap_or(named)
}

/// The curve of what moves, or of a small thing.
pub(crate) fn curve(small: bool) -> Curve {
    let tokens = tokens();
    match small {
        true => tokens.small_curve,
        false => tokens.curve,
    }
}

/// The side of a control's icon, `own` in the kit's own design.
pub(crate) fn icon_side(own: f32) -> f32 {
    tokens().icon.map_or(own, f32::from)
}

/// Whether the headings are in plain words.
pub(crate) fn plain_headings() -> bool {
    tokens().plain_headings
}

/// The space between two lines one can touch.
pub(crate) fn apart() -> Pixels {
    tokens().apart
}

/// The colour `p` has for the role the application gives to what `which` picks, if it gives one.
pub(crate) fn paint(p: &Palette, which: impl Fn(Paints) -> Option<Role>) -> Option<Hsla> {
    which(tokens().paints).map(|role| role.of(p))
}

/// The pointer's fill over a card, in a menu and on a button.
pub(crate) fn hover_over(p: &Palette) -> Hsla {
    paint(p, |paints| paints.hover_over).unwrap_or(p.hover)
}

/// The edge of a card.
pub(crate) fn card_line(p: &Palette) -> Hsla {
    paint(p, |paints| paints.card_line).unwrap_or(p.line)
}

/// How the application frames a dialog.
pub(crate) fn dialogs() -> Dialogs {
    tokens().dialogs
}

/// The width of the focus ring, when it is not the border's.
pub(crate) fn ring_width() -> Option<Pixels> {
    tokens().ring
}
