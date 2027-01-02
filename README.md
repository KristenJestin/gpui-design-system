# gpui-design-system

The components, tokens and motion shared by applications built on GPUI through
[gpui-kit](https://crates.io/crates/gpui-kit) and GPUI Fast: buttons, rows, cards, menus,
dialogs, drawers, toasts, fields, tabs, skeletons, progress bars, the palette every screen reads, and the motion
they share. Every screen of an application is built from these pieces; a second, slightly
different version of one of them is a defect.

The kit knows nothing of what an application is about. The application tells it its name, its
themes and the desktops whose theme it offers to follow when it starts.

Bootstrapped from the `flottille-ui` crate of
[Flottille](https://github.com/KristenJestin/flottille).

## Depending on it

A git dependency, pinned to a tag:

```toml
[dependencies]
gpui-design-system = { git = "https://github.com/KristenJestin/gpui-design-system", tag = "v0.1.0" }
gpui-kit = { version = "=1.1.0", default-features = false, features = ["assets", "gpui-fast"] }
```

Every version is a tag that never moves, with a release and its changelog: `vX.Y.Z` for a stable
release, `vX.Y.Z-beta.N` for each commit of `main`, `vX.Y.Z-alpha.<branch>.N` for each push of a
feature branch (deleted with the branch). Pin a stable tag; take a beta or an alpha only while
trying something. See [`docs/releases.md`](docs/releases.md).

The kit is built on `gpui-kit =1.1.0` with GPUI Fast, tested with `gpui-fast` 0.1.24, and needs
Rust 1.100 or newer. It turns gpui-kit's `x11` feature on: an application that turns the default
features off runs on X11 as before.

### From gpui-kit 0.8

An application moving its tag from a kit on 0.8 moves its own `gpui-kit` to `=1.1.0` too, and:

- drops any `gpui-fast` held back in its `Cargo.lock` (`cargo update -p gpui-kit`);
- reads gpui-kit's release notes from 0.8.1 to 1.1.0 for what it calls itself. `open_window` is
  asynchronous, `Path` takes no type parameter, an element no longer writes its own
  `impl IntoElement`, and `ScrollWheelEvent` and `on_scroll_wheel` are `ScrollEvent` and
  `on_scroll`. GPUI now keeps a scroll within its ends by itself: a listener of the
  application's own that read how far the wheel had overshot no longer sees it;
- checks what changed with no new signature: pasting several lines into a single-line input
  puts a space between them, a read-only or disabled input clears its undo history, and views
  that were not notified keep their last frame.

### Features

- `omarchy` (on by default): the current theme of the Omarchy desktop as a desktop source
  (`omarchy::Omarchy`), followed live. With `default-features = false`, nothing in the kit reads
  Omarchy's files or names it.

## Starting it

```rust
use gpui_design_system::omarchy::Omarchy;
use gpui_design_system::theme::Shade;
use gpui_design_system::{Icons, Identity, Palette, Theme};

/// A look of the application's own: the kit's with a teal primary.
fn teal(shade: Shade) -> Palette {
    let mut palette = Palette::own(shade);
    palette.acc = gpui_design_system::color::hex(0x2bb3a0);
    palette
}

fn main() {
    gpui_kit::application().with_assets(Icons).run(|cx| {
        let identity = Identity::new("Notes")
            .themes([
                Theme::new("plain", "Plain", Palette::own),
                Theme::new("teal", "Teal", teal),
            ])
            .desktop(Omarchy::from_system());
        gpui_design_system::init(identity, cx);
        // Open the windows.
    });
}
```

- **Its name** starts the lines the kit logs and is said in the reasons it gives.
- **Its themes**: each has an id, a name a person reads and a palette in each shade
  (`fn(Shade) -> Palette`). Without `.themes(..)`, the application has one: the kit's own look,
  under its name.
- **Its desktop sources**: each is a `DesktopTheme` (a name, whether it is here, how it reads the
  current palette or why it cannot, and when it changed). The first one is followed until the user
  chooses otherwise; with none, the first theme is shown.

The user's choice is an `Appearance`: a desktop source or a theme, by its id, and a shade.
`appearance::appear` switches to it with a cross-fade; `appearance::shown` says what is shown
(the application's first theme when the desktop's cannot be used); `appearance::refused` says why
a desktop cannot be chosen here. Keeping the choice between two runs is the application's job.

## The look

The faces, the corners, the borders, the shadow and the sizes of the kit are its look, given once
with `init_with(identity, look, cx)` in place of `init(identity, cx)`. Every field defaults to
the kit's own design: `Look::default()` is what `init` draws, exactly as before. The colours stay
the theme's, a desktop source's included.

| Field | What it gives | Default |
|---|---|---|
| `fonts: Fonts { ui, title, control }` | the families of the interface (`Type::ui_text`), of the titles (`title_text`) and of the controls' words (`control_text`: buttons, segmented controls, selects, tabs, chips); `None` takes the interface's | `"Geist"`, `None`, `None` |
| `corners: Corners` | `Rounded` (the kit's radii), `Square`, or `Notch { step, steps }`: each corner cut by `steps` stairs of `step` px, the border following them | `Rounded` |
| `border: Pixels` | the width of every border and separating line | `px(1.)` |
| `shadow: Option<Shadow { x, y, color }>` | a hard shadow, offset and unblurred, under the buttons and the overlays, in the colour of a role of the palette (`look::Role`: `Shadow`, the overlays' shadow colour at full strength, `Line`, `Line2`, `Text`, `Faint` or `Accent`), so it follows the theme; a pressed button moves onto it over `PRESS` (at once with reduced motion) instead of shrinking | `None` |
| `grid: Option<Pixels>` | the unit the look's sizes, paddings and shadow offset are whole multiples of, rounded to the nearest | `None` |
| `sizes: Sizes` | the heights of the controls and the space beside their words: `button` 30, `button_padding` 12, `icon_button` 28, `float_button` 32, `field` 34, `field_padding` 10, `pill` 24, `pill_padding` 9, `segmented` 26, `segment_padding` 9, `tab` 34, `tab_padding` 10, `chip` 22, `chip_padding` 9 | the kit's |

The application registers the files of its own faces with `typography::add_fonts`, then names
their families in the look. The mono face (Geist Mono: paths, counts, times) and the pixel grids
of the faces are given beside it ("A mono face and pixel grids", below).
`look()` gives the look the kit draws with, its sizes on the grid.

A pixel look: notched corners, a 2 px border, a hard shadow, a 4 px grid and faces of its own:

```rust
use std::borrow::Cow;

use gpui_design_system::look::Role;
use gpui_design_system::{Corners, Fonts, Icons, Identity, Look, Shadow, Sizes, typography};
use gpui_kit::px;

fn pixel() -> Look {
    Look {
        fonts: Fonts {
            ui: "Pixel Sans".into(),
            title: Some("Pixel Display".into()),
            control: Some("Pixel Mono".into()),
        },
        corners: Corners::Notch { step: px(2.), steps: 1 },
        border: px(2.),
        // The stronger border colour: black would hardly read on a dark page.
        shadow: Some(Shadow { x: px(4.), y: px(4.), color: Role::Line2 }),
        grid: Some(px(4.)),
        sizes: Sizes { button: px(32.), ..Sizes::default() },
    }
}

gpui_kit::application().with_assets(Icons).run(|cx| {
    typography::add_fonts(
        [
            Cow::Borrowed(include_bytes!("../fonts/PixelSans.ttf").as_slice()),
            Cow::Borrowed(include_bytes!("../fonts/PixelDisplay.ttf").as_slice()),
            Cow::Borrowed(include_bytes!("../fonts/PixelMono.ttf").as_slice()),
        ],
        cx,
    );
    gpui_design_system::init_with(Identity::new("Notes"), pixel(), cx);
    // Open the windows.
});
```

### A mono face and pixel grids

A pixel font is sharp only at whole multiples of the grid it was drawn on: 16 or 32 px for one of
16 px, 10, 20 or 30 px for one of 10 px. A `Typeset`, given with the look, says the grid of each
face, and names the mono face. Everything in it is optional, and `init_with` draws as before:

```rust
use gpui_design_system::{FontRole, Typeset};

let typeset = Typeset::new()
    .mono("Pixel Sans")
    .grid(FontRole::Ui, px(16.))
    .grid(FontRole::Mono, px(16.))
    .grid(FontRole::Title, px(10.))
    .grid(FontRole::Control, px(10.));
gpui_design_system::init_with_typeset(Identity::new("Notes"), pixel(), typeset, cx);
```

- **The size**: every text the kit sets in a face that has a grid is drawn at the nearest whole
  multiple of it, never below one. A size half way between two takes the larger: 15 px on a 10 px
  grid is drawn at 20 px. A face without a grid keeps its sizes.
- **A face not given** (`title` or `control` left to `None`) is the interface's, and on its grid
  unless it has one of its own.
- **The lines and the controls** follow: a line grows by as much as its text, and a control only
  when its words no longer fit it (then to the look's `grid`, when there is one). A line of
  controls' words in a face with a grid is a quarter more than the words.
- This grid is not `Look::grid`, which holds sizes, paddings and offsets, and no text.
- **An application's own texts** keep to the same grids with `Type`: `.text_in(FontRole::Ui, 13.)`
  in place of `.text_size(px(13.))`, `.text_lines(FontRole::Ui, 13., 20.)` with a line height, and
  `.mono(12.)`. A size set with `.text_size` is drawn as given.
- The labels of a `Chart`'s axes and its tooltip are gpui-component's, at sizes of its own: they
  are not on the grids.

### Radii, texts, steps, shadows and motion by name

What else makes a design an application's own is given by name in a `Tokens`, beside the look and the
typeset. Everything in it is optional, and what is not given is the kit's own, drawn as before:

```rust
use gpui_design_system::look::Role;
use gpui_design_system::motion::Curve;
use gpui_design_system::{
    Afloat, Dialogs, Heights, Paints, Radii, SoftShadow, TextStep, TextStyle, Tokens,
};

let tokens = Tokens::new()
    .radii(Radii { small: px(4.), control: px(12.), card: px(20.), dialog: px(24.) })
    .text(TextStep::Interface, TextStyle::new(15., 22., 400.))
    .text(TextStep::Title, TextStyle::new(26., 34., 700.))
    .label_weight(600.)
    .steps([3., 6., 10., 14., 18., 24., 36.].map(px))
    .shadow(Afloat::Menu, SoftShadow::new(px(20.), px(48.)))
    .curve(Curve::Bezier(0.16, 1., 0.3, 1.))
    .small_curve(Curve::Bezier(0.34, 1.56, 0.64, 1.))
    .heights(Heights { select: Some(px(38.)), row: Some(px(38.)), ..Heights::default() })
    .ring(px(3.))
    .icon(px(20.))
    .apart(px(2.))
    .plain_headings()
    .paints(Paints { secondary: Some(Role::Card2), dialog: Some(Role::Bg), ..Paints::default() })
    .dialogs(Dialogs { title: Some(TextStep::Title), foot_line: true, ..Dialogs::default() });
gpui_design_system::init_with_tokens(Identity::new("Notes"), look, typeset, tokens, cx);
```

- **Radii** (`Round`): `Small` for a tag, a box to tick, a tooltip; `Control` for the controls and the
  lines; `Card` for cards and menus; `Dialog`, for a toast of several lines too. A pill stays one, and a ring around a surface
  is as much rounder as it is away from it. They are for a look whose corners are `Rounded`.
- **Texts** (`TextStep`): `Title`, `Large`, `Heading`, `Reading`, `Interface`, `Detail`, `Code`,
  `Small`, each a size, a line and a weight. Every text of the kit is on one, by its face and its
  size, and takes it; the lines and the controls that hold it follow. A face's pixel grid comes
  after. `.text_step(TextStep::Reading)` sets a text of the application's.
- **Steps**: the gaps and paddings the kit takes from its scale (`space`) go to the nearest one, the
  larger when half way; `space::step(space::LG)` is the same for the application.
- **Shadows** (`Afloat`): `Tooltip`, `Menu`, `Action`, `Toast`, `Dialog`, `Drawer`, `DrawerRight`,
  `Detail`, `Held`, in the palette's `shadow`. A look with a hard shadow draws that one instead.
- **Motion**: `.durations(Durations { panel, ..Durations::default() })` says how long what moves over
  `motion::PANEL` lasts, the application's own motions included: the constants are names. The
  small curve is for a switch's knob, a tick, a dot, and may go past its end.
- **Heights**: a select's field, a switch, and the least of a line, of a setting in a card and of a
  page's title. The other controls' are the look's `sizes`.
- **Paints**: which role of the palette (`look::Role`, so it follows every theme, a desktop's too) is
  drawn where the kit has its own choice: `secondary`, the fill of a secondary button in place of its
  border; `hover_over`, the pointer's fill over a card, in a menu and on a button with none of its own;
  `field_over`, a select's under the pointer, whose border moves otherwise; `segment`, the highlight
  of a segmented control; `entry`, the words of a menu, its icons a step quieter; `card_line`, a
  card's edge (`Role::Card` draws none); `dialog`, a dialog's surface.
- **Dialogs**: the step of the title, the space on each side, the width of one that is not wide, a line
  over the buttons.
- **Icon**: the side of the icon of a button, of a menu's entry, of a search field.
- **Apart**: the space between two lines one can touch, in every list, menu and choice; a line that
  folds away takes it with it. Lines parted by a rule keep none, and so do all of them by default.
- **Plain headings**: the heading of a `Group` in the words of the interface, its count beside them and
  its chevron after, in place of mono capitals.
- `tokens()` gives them back: `tokens().radius(Round::Card)`, `.text_style(..)`, `.soft_shadow(..)`.

Four roles of a `Palette` go with it, each `None` until it is given: `acc_ink` and `wait_ink`, for a
primary or a colour of what waits that is a fill and does not read as a word; `faint_over`, the
faintest ink over `card2` and `sel`; `focus`, the focus ring, which is the text's where it would not
stand out at 3:1. `examples/own_look` is such a look, whole and invented: `cargo run --example gallery -- --own`.

GPUI draws no cut corner: a notched surface is drawn by layers under its children, its border
keeping its room. A child that overflows a notched card or list (a row scrolled under its edge)
can cover the border and the cut corners, where a rounded one is clipped inside its border.

## Pictures

What a choice names may have a picture of its own, a face, a logo, a mark in a colour: the application
gives it as a `Picture`, a key and a function that draws it in the side it is told (22 px, less in a
lower control), and the kit puts it before the name.

```rust
let cover = Picture::new("sea", |side, _, _| img("covers/sea.png").size(side));
Select::new("album", [
    SelectOption::new("sea", "The sea").picture(cover),
    SelectOption::new("none", "None"),
], chosen)
```

`SelectOption`, a `Menu`'s entry, `MenuItem`, `Dropdown`, `Segmented`, `RadioChoices`, `ChoiceRow` and
`ChipOption` take one. It is the same on the closed control and in its list, where the names of the
entries that have none start where the others' do; one that draws nothing keeps its place. It is never
said to a screen reader, which is told the name. Draw it still: a list may hold many.

## Icons

`Icons` serves the Lucide icons the components use (the base set of `Icon`). An application that
needs more declares them itself: another Lucide icon by its name (`Icon::Lucide("ticket")`),
embedded with `gpui_kit::assets::icon_assets!`, or a glyph of its own (`Icon::Asset(path)`
stroked, `Icon::Filled(path)` solid). Its assets serve those files and fall back to `Icons`:

```rust
use std::borrow::Cow;

use gpui_design_system::{Icon, Icons};
use gpui_kit::{AssetSource, Result, SharedString};

pub const TICKET: Icon = Icon::Lucide("ticket");

gpui_kit::assets::icon_assets!(Lucide, [Ticket]);

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match Lucide.load(path)? {
            Some(found) => Ok(Some(found)),
            None => Icons.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = Icons.list(path)?;
        paths.extend(Lucide.list(path)?);
        Ok(paths)
    }
}
```

## Tokens in a text

`TokenField` is a multi-line text field that holds tokens where they were put: a chip (an
optional glyph, a label, an optional detail) with an id of the application's. The caret steps
over one, Backspace or Delete removes it whole, a copy keeps it (pasted elsewhere, it is its
label). `TokenLook::removable()` ends a chip, in a field that can be edited, with a small ×
(`<field id>-<token id>-remove`, the next copies' `…-remove-<n>`, labelled `Remove <label>`, its
hover fading over `HOVER`): a click folds that copy away as Backspace does and says it removed. A
chip is never wider than the field: its detail is cut first, the × stays. `TokenText` draws the
same chips in a text that is only read, without the ×, and says which one is clicked.

```rust
use gpui_design_system::{Icon, Piece, Token, TokenEvent, TokenField, TokenLook, TokenText};

let field = cx.new(|cx| TokenField::new("draft", window, cx));
cx.subscribe(&field, |_, _, event: &TokenEvent, _| match event {
    TokenEvent::Removed(id) => { /* the person removed it: drop what it stands for */ }
    TokenEvent::Added(id) => { /* a paste or an undo brought it back */ }
})
.detach();

// A picture pasted: its chip at the caret.
let picture = Token::new("picture-1", TokenLook::new("Image 1").glyph(Icon::File).detail("photo.png · 2 MB"));
field.update(cx, |field, cx| field.insert(picture, window, cx))?;

// Sent: the text and the tokens in their order.
let pieces: Vec<Piece> = field.read(cx).value(cx);
// Shown in the conversation, its chips clicked.
TokenText::new("message-1", pieces).on_token_click(|id, window, cx| { /* open it */ });
```

The events are per id, not per copy: `Added(id)` when the first copy of an id comes into the
text, `Removed(id)` when its last copy leaves it. What the application does itself (`insert`,
`remove`, `relabel`, `set_value`) is not said back to it, except the tokens an `insert` replaces over a
selection, which are said `Removed`. A copy with tokens pasted into another field brings its chips
there, said `Added` there; the same words copied by another application stay text.

`relabel(id, look)` gives the chips of an id a new look in place (a list of pictures numbered
again once one is removed): no undo step, no `Change`, the caret and the selection stay, and the
chip's ink fades out and back in over `HOVER`, so the person's undo still reaches their removal.
The text the input holds keeps the label the token was put with. The field's own look wins: a
paste (a copy made before the relabel) keeps the look the field holds for the id, and only brings
the look of an id the field does not know.

## Chips that can be removed, and a picker of them

`RemovableChip::new(id, label)` is a tag that can be taken away: its `.detail(..)` in the faint
ink, a remove button (the kit's icon button, tooltip "Remove <label>") that calls
`.on_remove(..)`. It unfolds sideways and fades in when it is first drawn, folds away when
`.present(false)` (build it on every frame while it folds), and fades its hover; `.at_rest()`
draws it whole from its first frame. It is not `Chip` (a read-only fact under a title) nor `Tag`.
In a chip too narrow for both, the detail is cut before the label, and a cut chip says both whole
in a tooltip.

In a list edited in place, `.on_open(f)` makes the words of a chip a button, `<id>-open`, with a
chevron, and it and the cross stops of the Tab key; `.under_way(bool)` outlines the one being worked on
in the accent, the outline fading over `PANEL`. The list ends with what adds to it,
`Button::secondary(id, "Add a place").leading(Icon::Plus).dashed()`, a stop of the Tab key too, and
stands in a `ScrollStrip` with `.arrows()` when it may be longer than its line.

`ChipPicker::new(id, label, &input, options, chosen)` is a multi-select whose value is an ordered
list of keys: the application keeps it and is told the new list by `.on_change(keys)`. `options`
are `ChipOption::new(key, label).detail(..)`; `input` is an `InputState` the caller made with
`follow_theme`, as for `SearchField`.

- The chosen keys are chips in the order added, then a search field; above them the label, a
  count once something is chosen, and "None" while nothing is.
- The field opens a menu of what is not chosen yet, filtered by `fuzzy` as the user types, each
  item with its detail. It opens below the field, above it when the window has no room, and over
  the dialog it may be in. It scrolls past 272 px, and stays open after an add.
- Keys: the arrows move the mark, Enter adds, Escape closes the menu (and nothing around it),
  Backspace in an empty field removes the last chip.
- `MenuItem::marked(bool)` is the row the keys are on: its fill fades over `HOVER`.

## The parts of a form

What a form asks beyond a word or a choice. Each says its own name to a screen reader and is used by the
keyboard; a `Field` draws its label. `cargo run --example form_parts` shows them.

**Several, or all.** `Select::several(id, all, options, chosen)` keeps its list open while one ticks:

```rust
Select::several("albums", "Every album", options, self.albums.clone())   // the indexes ticked
    .track_focus(&self.albums_focus)
    .on_change(|albums, _, _| { /* none of them means all */ })
```

The first line of the list, `<id>-all`, is all of them. The field says the first two names and how many
more, on as many lines as they need.

**Words that each turn on.** `ToggleChips::new(id, label).word(key, words, on)…` with
`.on_turn(|index, on, ..|)`: the days of a week. `FilterChips` stays the choice of one.

**Several values of one field.** `FieldList` is an entity: a line for each value, the first being the main
one. `.values(cx)` gives those that are not empty, in order, and `FieldListEvent::Changed` says the user
changed them. `FieldListWords` holds what it says.

**A list one adds to.** `ListPicker::new(id, label, options, chosen)` is a `ChipPicker` for what needs more
than a word: a line for each thing picked, with its sentence and its cross, and a button that opens
the list of the others. The value is the application's, a list of keys told to `.on_change(keys)`; `.adds`,
`.none` and `.removes` are its words.

**A text.** `TextField::new(id, &input, label)` frames one line, `TextField::long(id, &textarea, label)` a
long text, which grows with what is written: `.rows(least, most)`. The state is the caller's, styled with
`follow_theme`.

**A folder.** `FolderPicker` is walked through, typed in, and makes a folder. It reads no disk, which may be
another computer's: it asks, and draws the answer.

```rust
let folder = cx.new(|cx| FolderPicker::new("folder", start, window, cx));
cx.subscribe_in(&folder, window, |form, folder, event, window, cx| match event {
    FolderEvent::Open(key) => { /* ask for it, then: */
        folder.update(cx, |folder, cx| folder.show(place, window, cx)); // or `.refuse(why, cx)`
    }
    FolderEvent::Typed(path) => { /* what it holds, once it is a folder */ }
    FolderEvent::Make(name) => { /* make it where one is, and show it */ }
}).detach();

FolderPlace::new("~/pictures").up("~", "Back to your home").folder("~/pictures/2026", "2026")
```

A folder has a key, which is asked for, and a name, which is read: the picker never takes a path apart.
Until the answer comes the list waits, dimmed, and something else can be asked meanwhile. A folder that is
refused as it is made keeps its name, the reason under it. An answer that comes late, for a folder that is no longer the
one asked for, is the application's to drop. `.path(cx)` is the folder chosen.

**Steps in an order.** `Reorderable::numbered(|place| format!("Step {place}"))` starts each row with its number, a
stop of the Tab key whose up and down arrows ask for the move, as a drag does.

**A bubble held by its button.** `Popover::held()` gives the panel a tail that points at its trigger, and
dims the rest of the window while it is open.

**The line of a card.** `SettingRow::new(id, name).line(sentence).control(element)` is what a card of settings
is made of, one in each `Block`: the words wrap, and the control goes under them where there is no room.

## The parts of a page of settings

What a page of settings is made of beside its controls. `cargo run --example setting_parts` shows one.

**A switch and what it unfolds.** `SettingRow::unfolds(open, lines)` draws under a line the ones that only
mean something while its switch is on: they unfold and fold away, a line over each.
`Switch::tab_stop()` makes the switch a stop of the Tab key, with the ring of the others.

**A text edited elsewhere.** `Excerpt::new(id, label, text).none(words).action(button)` shows four lines of it
at most and the button that opens its form.

**Finding, then lighting.** A `SearchField` finds and `Lit` shows: what can be found is drawn in one, all the
time, and the one asked for glides into sight, is lit for a moment, and has the keyboard.

```rust
// `request` is a counter of the screen's: each search has a new one.
let request = self.asked.filter(|(line, _)| *line == name).map(|(_, request)| request);
Lit::new(id, name, request, row).scrolled_by(&self.scroll)
```

What unfolds around it meanwhile is followed: unfold the group it is in as you ask. Give `None` again once
another page is shown, so that coming back lights nothing.

**The list of subjects.** `Subjects::new(id, label, &scroll, max_height)` is a `KeyList` of `Subject`s in groups
(`.group(name)`), the chosen one told by its key. `Subject::inside()` sets one in under another, and
`.off(Some("Off"))` says in a word that it is turned off. With a `.line(..)` under each, `.moved_by(&keys)`
and `.on_open(f)` for a click and for Enter, in the field too, it is also the list of what a search found.

**How much is used.** `Usage::new(id, words, share).back(words)` is a sentence over a bar. Unlike a
`Progress` it comes back down, and it takes the colour of what waits for the user from 85 % on
(`.near(share)`). A share that is no number, of a limit of 0, is not known.

**Nothing in it yet.** `EmptyLine::in_card()` is the one line of a card, whose frame it takes: what goes
there, in a sentence, and the button that starts it.

## A select and the keyboard

`Select::new(..).track_focus(&focus)` is a stop of the Tab key, as a `Button` given one is, with
the same ring while the keyboard is on it. Enter, Space, Down and Up open it; Escape or a choice
close its list and leave it the keyboard. Tab in an open list closes it and goes on from the select.
A disabled one is no stop.

An application opens it from a key or an action of its own with a `SelectOpener`, which the screen
keeps and gives to the select:

```rust
// kept by the screen: opener: SelectOpener::new()
let category = Select::new("category", options, chosen).opened_by(&self.opener);

// in the handler of the screen's "change the category" action
self.opener.open(window, cx);
```

The keyboard is then in the list (in its search field when it has one), and once it is closed, by
Escape, a choice or a click outside, it is back where it was before. A compact select is opened the
same way. Nothing happens while the select is disabled, not drawn, behind a dialog or open already.
`track_focus` is not needed for it. Bind the key in a context that leaves the text fields theirs.

## A select whose list is searched

`Select::new(id, options, chosen).searchable("Search countries")` is for a list too long to look
through (`SelectOption::group(..)` names its groups). The open list has the kit's `SearchField` above
the options, `<id>-search`, with the caret in it and nothing typed.

- What is typed is looked for in each title and in its group's name (`fuzzy`): "berr" finds a group
  "Berries" whole. The order and the groups stay; what does not match folds away over `PANEL`, a
  group's name with the last of its options, and `<id>-no-match` says when nothing does.
- The first match is the active one: the arrows go from match to match, Enter picks, Escape clears
  the text, then closes the list. Closed, the select has the focus again (or what had it, when a
  `SelectOpener` opened it).
- The list keeps the height it opened with. The select makes and keeps the text itself.

`.on_add(|name, window, cx| ..)` also adds what is typed: while no option has that name (case and
accents aside), a last line `Add “…”` tells the application the text, trimmed. `Err` is a sentence
shown there. `.mixed("Mixed")` says that several things are chosen and disagree: the field shows
the word, no option is checked, and any one picked is reported.

## A name changed in place

`ListRow::rename` and `TreeRow::rename` take a `Rename::new(editing, on_edit, on_keep)`: two
clicks or F2 ask to rename (`KeyList::on_rename` for a list that has the focus), and the title
becomes a field at its place, selected, or up to a part (`.select_before(".jpg")`). Enter and
leaving keep, Escape gives up, an `Err` of `on_keep` is said under the field, which stays.

## A button with an arrow of its own

`SplitButton::new(first, name, open, toggle)`: `first` is a `Button` of any kind, which does the
usual thing, and the arrow at its end, named `name`, opens the list of the others. One shape, one
line between the two parts; each is a stop of the Tab key, and the down arrow on the first opens
too. `open` and `toggle` are what a `Popover` or a `PointedList` gives its trigger:

```rust
Popover::new("compare", |open, toggle, _, _| {
    let before = Button::secondary("before", "Before").on_hold(|held, _, cx| { /* … */ });
    SplitButton::new(before, "Compare with", open, toggle).into_any_element()
}, content, cx)
```

A menu draws it itself: `Menu::new("kinds", "Other kinds", cx).split(|_, _| Button::primary("new",
"New"))`. What opens hangs from the whole shape and is as wide as it at least. The first part may
be held (`on_hold`) or chosen (`Button::chosen`, which fills the arrow too); disabled, it leaves
the arrow.

## A name asked in the place of a button

`AskedName::new(id, asking, on_done, says, on_name)` goes around the place a button needing a name
is in (a bar, a row, without its padding). While `asking`, a field rises over it, with the button
that does it and a cross: nothing around moves. `says` answers, for what is typed, what the button
says (`Keep`, `Replace`) and why it cannot be done, if it cannot; `.proposed(name)` is there, all
selected. Enter does it; Escape, the cross and leaving the field untouched or empty give the button
back; a typed name stays in the field when it is left. The field holds the keys while it has the
focus, and gives the focus back.

## A question with more than two ways out

`Confirm` asks before one thing, which is a danger. `Question::new(id, question)` is for when there
are several answers and none is the wrong one (keep it, throw it away, stay): `.action(label, f)` is
the main one, `.other(key, label, f)` and `.danger(label, f)` the ones beside it, two at most, and
`.on_cancel(f)` is Cancel, Escape and the scrim. The danger is alone at the left, outlined; only the
main action is filled. Enter takes the main action, never the danger.

```rust
Question::new("leave", "Close the album?")
    .open(self.leaving)
    .pictures([
        QuestionPicture::new("new", "Not named yet", picture).asked(),
        QuestionPicture::new("sea", "The sea at dusk", other),
    ])
    .named_action("", says, on_name)
    .danger("Throw away", throw)
    .on_cancel(stay)
```

`.pictures(..)` shows what it is about, each whole whatever its ratio over its name, side by side in
as many as fit; past `question::PICTURES_MAX`, or what the window leaves, they scroll and the buttons
stay in sight. `.named_action(proposed, says, on_name)` in the place of `.action` needs a name first,
with the `says` and `on_name` of an `AskedName`: the field is under the picture that is `.asked()`,
or under them all, and has the focus. While the main action waits, a line above the buttons says why.
`.body(element)` shows what it is about when that is not a picture, `DiffLines` or a list, at the
width of the dialog. What is typed stays when it is refused or the field is left; Cancel gives it up. Each answer closes
nothing by itself: the application says `.open(false)`, and the focus goes back where it was.

## A text with no room

`CutText::new(id, text)` cuts the middle of a text (`.keep("_08")` cuts before an end that stays),
never inside a grapheme, and says it whole in a tooltip. `.two_lines()` breaks it at `_ - . /` or
a space first.

## Quoting a passage: a floating action, a quote chip and a quote block

`FloatingAction::new(id, label).leading(Icon).at(Option<Point>).on_click(f)` is a button that
floats by a point of the window, over the page: the action a text selection offers by the end of
what is selected. Build it on every frame with the point, or `None` to have it go: it stands centred
above the point, inside the window, on the `LIST` layer and the card's colour, and fades in over
`HOVER` where it stands, never moving under the pointer, and out where it was. A press on it is its
own from its first frame (the selection under it stays), and anywhere on its frame, its edge too, is
its click, the edge fading its hover and its press as the button does; once its point goes it
takes no more clicks. Its frame is `<id>`, its button `<id>-button`.

`QuoteChip::new(id, passage).open(bool).slot(el).on_toggle(f).on_remove(f)` is a passage taken into
a field to be answered: a full-width line, a quote icon, the passage's first words on one line (its
tooltip says it once cut), a chevron and a remove button ("Remove quote"). A click on the line asks
for the other state; while open, the slot (a field for the answer) unfolds under it, and folds away
when it closes. Its fill and ink fade over `HOVER`, the chevron turns over `PANEL`. Chips that are
added and removed are the rows of a `Listing`. Its line is `<id>-line`, its words `<id>-words`, its
chevron `<id>-chevron`, its remove button `<id>-remove`, its slot `<id>-slot`.

`QuoteBlock::new(id, passage).label(what_a_click_does).on_click(f)` draws a passage as a block
quote: a bar on its left, the whole passage wrapped in the muted ink. With `on_click`, its fill
fades in and its bar takes the accent under the pointer. Its text is `<id>-text`.

## A month, to choose a day

`Month::new(id, label, words, chosen).on_choose(f)` is a small month: its name between the two buttons that
turn it, its days a week a row. `chosen` is a `Day` or none, `Day::new(2027, 1, 31)` being none for a day no
calendar has. `.today(day)` is in a stronger weight, `.earliest(day)` and `.latest(day)` bound what can be
chosen (the days out of them are faint, and the month is not turned past them), `.starts_on(6)` starts a week
on a Sunday (0, a Monday, when nothing is said). The kit knows no language and reads no clock: `MonthWords::new(month,
day, week, before, after)` gives the name of a month, a day in full, the seven names of the days of the week, a Monday
first, and what the two buttons say.

Its days are one stop of the Tab key: the arrows go a day and a week, Page Up and Page Down a month (its last day
when it is shorter), with Shift a year, Home and End to the ends of the week; each chooses the day it reaches, and a
screen reader is told that day in full. The chosen day's fill and ink fade over `PANEL`, a day under the
pointer over `HOVER`, the month turned to slides in from its side and the height follows its weeks. Parts:
`<id>-name`, `<id>-before`, `<id>-after`, `<id>-days` (it takes the keys) and a day `<id>-2027-01-31`.

## Swatches, and a menu entry that waits

`Swatches::new(id, label).swatch(Swatch::new(key, title, colour))…` is a few colours to choose
among (a device's colour, a label's): round buttons `<id>-<key>` named by their title, the chosen
one ringed in the ink colour, the ring moving over `PANEL` as the choice changes and fading in over
`HOVER` under the pointer. `.chosen(index)`, `.on_choose(f)` (the index clicked, never the chosen
one). Put it in a `Field`, which draws its label.

`.custom(colour, on_pick)` adds a last swatch `<id>-custom`, "Custom colour": a dashed ring with a
"+" while `colour` is `None`, that colour once it holds one, kept while a fixed swatch is chosen. It
is the swatch after the fixed ones: `.chosen(n)`, `n` their number, chooses it, and `on_choose` is
told `n` when a colour is picked or when its click chooses it again. Its click opens a
`ColourPicker` (`<id>-picker`) in a `Popover` anchored to it, the square taking the focus; Escape
or a click outside closes it and the colour stays. `ColourPicker::new(id, colour).on_pick(f)` is the picker
on its own, to put in a `Field`: a square of saturation and brightness (`<id>-square`, its knob
`<id>-knob`), a hue slider (`<id>-hue`, `<id>-hue-knob`), a hex field (`<id>-hex-input`) beside a
preview. A drag says the colour on every move; the arrows move the knob of the focused part (Shift:
bigger steps), stopping at the square's edges and the hue's ends, and Tab goes square, hue, hex
(Shift+Tab back, and out of the picker from the square). The hex is checked as it is typed: a colour once it is
`#rrggbb`, and a value that cannot become one said under the field (`<id>-hex-error`), not applied.
A knob follows the pointer, glides over `HOVER` when moved by a key and over `PANEL` to a colour
typed or given; with reduced motion it jumps.

`Menu::entry(..).disabled(reason)` makes the entry before it inert while something it needs is
missing: its ink fades to the faint one (and back when it is enabled again), it takes no hover and
no click, and its second line says `reason` in place of a detail. A "⋯" menu that offers what
cannot be done now is clearer than one that hides it.

## A row's menu, with a right click

`Menu::new(..).context()` is a menu with no button of its own, a row's: `TreeRow::menu(menu)` and
`ReorderGroup::menu(menu)` give it to a tree row or a group's heading, `with_menu(row, &menu, ..)`
to a row the application draws itself. A right click on the row opens it at the pointer
(`Menu::open_at(Some(point))`); the Menu key or Shift+F10 on the focused row opens it below the row
(`open_at(None)`). Nothing shows on hover but the row's own fill. The row is a tab stop, lit as
under the pointer while it (or its open menu) holds the focus, the light fading over `HOVER`, and
its accessible description says it has a menu (`MENU_HINT`). The list rises and fades in and out as
any menu's, and closes the same way: Escape, a click outside, an entry picked.

## A dot, a ring and a popover on an icon button

An icon button says a state without a word, and opens a small panel with that state's actions.

`Button::icon(..).badge(Badge::dot(kind))` puts an 8 px dot on the button's corner. `DotKind` is
`Run`, `Ok`, `Needs` (the colour of what waits for the user) and `Ink`, filled in a colour of the
palette, or `Hollow`, a ring of the text colour with nothing inside. The dot scales and fades in
over `PANEL`, cross-fades to another kind (filled to hollow included) over the same, and fades out
when the button is built without it. A test finds it as `<button>-dot`, its two colours as
`<button>-dot-fill` and `<button>-dot-ring` (`seen::colour`).

`Button::icon(..).ring(ProgressRing::new(id, share))` draws a thin ring around the button that
fills with the share (0 to 1), easing to each new one over `PANEL` and never going back; a
transfer that starts again has a new id. Once it is full the ring fades and shrinks away and is no
longer drawn. A test finds it as `<id>`, its share and how far it is in through `seen` (`<id>` and
`<id>-fold`).

`Popover::new(id, trigger, content, cx)` is an entity. `trigger(open, toggle, window, cx)` draws the
element that opens it, on every frame, and may read the owner's state (a dot or a ring that follows
an entity): a button given `.track_focus(toggle.focus())` and whose click calls
`toggle.call(window, cx)`. `content(window, cx)` draws any element the panel holds, also on every
frame. The panel opens under the trigger, above it when the window has no room, lined up on its
right edge unless `.align(Align::Start)`, as wide as its content (at most a menu's width), on the
`LIST` layer, over a backdrop. It rises and fades in and fades out over `PANEL`.

The focus goes into the panel's content as it opens. Escape, a click outside, or the trigger again
close it, and the focus goes back to the trigger button (`trigger_focus()`), so that Enter and
Space press it again; closed by the owner's navigation (`dismiss_top_overlay`, the mouse's back and
forward buttons) the focus is left where the owner put it. It is the list of the dropdowns and the
"⋯" menu, placed and closed by the same code: its panel is `<id>-menu`, its backdrop
`<id>-backdrop`, its content `<id>-content`. `open`, `close` (which returns the focus) and `toggle`
take the window; `is_open` says where it is.

From the moment a list, a menu or a popover is closed, and while it is still drawn fading out, it
takes neither the clicks nor the moves of the pointer: what is behind has them, and what it holds (a
menu's entries, a button of a popover's content) is not lit, not pressed, not chosen. The click that
closes an open one is still taken by its backdrop, and is not for what is behind; the second press of a
double click that closed it stops on the panel too. A modal and a
drawer do the same as they close. What an application draws itself in a panel, with its own mouse
handlers, is its own to quiet while `is_open` is false.

## A list with pictures that says what is pointed at

`PointedList` is a list in a popover, to go from one thing to another by looking at it: the
application shows the row pointed at while the list is open, and takes it back when none is. It is
built on every frame, under the element that opens it, given a `Toggle` as a `Popover`'s:

```rust
let rows = views.iter().map(|view| {
    PointedRow::new(view.id.clone(), view.name.clone())
        .line("Seen from above")          // a second line, if it needs one
        .picture(view.picture.clone())    // an Option: it may come later
        .menu(view.menu.clone())          // or `.trailing(|window, cx| ..)`: a mark, a button
});
PointedList::new("views", "Views", rows, |open, toggle, _, _| {
    Button::secondary("views-button", "Front")
        .expanded(open)
        .track_focus(toggle.focus())
        .on_click(move |_, window, cx| toggle.call(window, cx))
        .into_any_element()
})
.current(Some(at))
.search("Search views")
.on_change(move |pointing, window, cx| match pointing {
    Pointing::At(row) => show(row, window, cx),
    Pointing::Left => show_the_current_one(window, cx),
    Pointing::Chosen(row) => keep(row, window, cx),
    Pointing::Escaped | Pointing::Outside => {}
})
```

`At` and `Left` are told once each, by the pointer and by the keys alike, with no `Left` from one
row to the next. A list that closes without a choice tells `Left` first when a row was pointed at,
then `Escaped` or `Outside`; `Chosen` comes alone, for the current row too. A pointer at rest under
a list that opens, scrolls or changes points at nothing until it moves, and the row of an open menu
stays pointed at.

It opens with the current row in sight, a check on it and the keys on it. Up, Down, Home and End
move, Enter chooses, Escape closes, the Menu key or Shift+F10 opens the row's menu, and the
keyboard goes back where it was. Past nine rows (`SEARCHED_PAST`) a search field stands above them:
what is typed goes there, the names and the second lines are searched, the keys are on the best
match, in sight (a name that begins with the text first, then one with a word that does; of two as
good, the first), Home and End are the text's once there is one, and Escape clears it before it closes the
list. The list keeps its height meanwhile.

A picture is 48 by 36, cut to fill; its place is kept until it comes. The list is 286 px wide unless
`.width(px)`, lined up on the left edge of its trigger unless `.align(Align::End)` or no room.

What moves: the list rises and fades in over `ENTER` and out over `HOVER`; the light of a row, its
ring under the keys and its "⋯" button fade over `HOVER`; a picture that comes, the check, a row
that comes, goes or does not match, over `PANEL`.

## A list under another element

A bar with no room left puts some of its controls into a menu at its end, "More". Their lists then
open under the button of that menu: a `ListAnchor`, which the screen keeps, measures it, and a
`Select`, a `PointedList` and a `Menu` are given it the same way, `under(Some(&anchor))`:

```rust
// kept by the screen: more: ListAnchor::new(Align::End), and who is in the menu: folded
let under = self.folded.then_some(&self.more);
let kind = Select::new("kind", options, chosen).opened_by(&self.opener).under(under);
bar.child(kind).child(self.more.around(self.more_popover.clone()))
// as the bar folds, for a menu, which lives on: self.sort.update(cx, |menu, cx| menu.under(under, cx))
```

Given one, the component draws no trigger of its own and takes no room; it stays where it was drawn,
where its state lives, so that a `SelectOpener` opens it as before. It is no stop of the Tab key.
What the `trigger` of a `PointedList` builds is not drawn, and its `Toggle` is still given. The list
opens under the anchor's element, lined up with its `align` edge, above it when the window has no
room below, and kept whole inside the window at its sides; it follows the element as it moves.

A line of the menu opens it: the line closes the menu first, which gives the keyboard back to its
button, then opens the list (`opener.open`, `toggle.call`, `menu.open`), which takes the keyboard.
Escape, a choice or a click outside give it back to what had it, the button of the menu. A key of
the application opens it there too, with the menu closed, and gives the keyboard back where it was.

Given `None` while the list is open, as a window that widens gives the trigger its place back, the
list stays open, under its trigger now: it is never in two places. Without an anchor nothing
changes.

## A list that scrolls past a height

`ScrollArea::new(id, &scroll, max_height)` holds rows (it is a parent: `.children(..)`, each row in
its `Item` when they come from a `Listing`). Under `max_height` it is as tall as its rows, with no
bar and no empty space; past it, it stops there and scrolls inside, a thin bar on its right side
saying how far it is scrolled and how much it shows. Its height follows its rows as they unfold and
fold away. The screen keeps the `ScrollHandle`, so that the place is kept across renders.

The bar fades in over `HOVER` when the rows outgrow the area, and out when they fit again. It
follows what the previous layout measured: an area that opens already overflowing fades its bar in
on its first frames, as one whose rows grow past the maximum does. It takes no pointer: the wheel
and the trackpad scroll the area. A test finds the area as `<id>`, its scrolling column as
`<id>-scroll` and the bar as `<id>-scrollbar` (drawn only while it shows, how far through `seen`).

`.fading(surface)` says the scroll at its edges too: the rows fade into `surface`, the opaque colour
the area is drawn on, over 16 px at an edge that hides some, following the scroll, and not at all at
an end the rows are scrolled to. A test finds them as `<id>-edge-top` and `<id>-edge-bottom`.

## A row of tiles that scrolls sideways

`ScrollStrip::new(id, &handle)` holds tiles (`.children(..)`, each `flex_none`) on one line that
never wraps: it is as tall as its tallest tile whatever their number. Past its width it scrolls
sideways, by the trackpad and by a mouse's wheel, a thin bar along its bottom saying how far; the bar
is drawn over the tiles' bottom edge (leave them a few pixels under) and fades as `ScrollArea`'s
does. The strip takes the wheel while it can still move that way; at its end the wheel scrolls what is
behind. The screen keeps the `StripHandle`, its place and the last tile revealed, so that a strip drawn
again after a while away is where it was. `.role(Role::List, "Files")` says what it is and its name to a
screen reader; its tiles say theirs.

`.reveal(request, index)` glides the tile at `index` into sight over `PANEL`, once for each new
`request` (a counter of the screen's; give the same one on every render): a tile that just joined,
even while it unfolds, or the one the keyboard is on. A scroll of the user's stops the glide. A test
finds the strip as `<id>`, its row as `<id>-scroll` and the bar as `<id>-scrollbar`.

`.arrows()` puts the tiles between two arrow buttons, `<id>-before` and `<id>-after`, while they do not
all fit: they unfold and fold away over `PANEL`. A click glides the strip by most of what is in
sight, clicks in a row add up, and each is off at its end. They are stops of the Tab key, and a stop
in a tile out of sight is brought into sight as the keyboard reaches it.

## A block drawn from a text

`DrawnBlock::new(id, title, source)` is a card for what an application draws from a text: a figure
from its source, a chart from its data. Its header holds the title, a mono `.meta(..)`, a
`Segmented` between its two `.faces(..)` (`("drawing", "Figure"), ("source", "Source")`, or a chart
and its table), copy (`.on_copy(..)`, enabled once the text is whole) and, with `.on_open(..)`,
open larger, which a click on the drawing calls too. `.copies(label)` says what copy copies
("Copy the source" unless told; "Copy the table" for a chart). The block keeps the face the user
chose.

- `.arriving(line)`: the text is still coming. The source shows as it grows, a ring turns beside
  `line`, and the controls are faded and inactive.
- `.drawn(drawing, second)`: the faces. `DrawnBlock::source_face(id, source)` is the source drawn
  as the block draws it before, as selectable text (gpui-base's `SelectableText`, which needs the
  application's `TextSelectionLayer`). The source cross-fades into the drawing while the body's height
  moves over `PANEL`; switching faces does the same, and the controls fade in.
- `.failed(reason)`: the text cannot be drawn. It stays its source, and the line saying why
  unfolds under it.

With reduced motion the cross-fade and the height jump and the ring stands still. A test finds
`<id>-title`, `<id>-meta`, `<id>-faces-<key>`, `<id>-copy`, `<id>-open`, `<id>-body` (the frame
whose height moves), `<id>-drawing`, `<id>-source`, `<id>-arriving` and `<id>-reason`.

## A chart

With the `chart` feature, `Chart::bar(id, data)` and `Chart::line(id, data)` draw a few named
series over the same labels: `ChartData::new(labels, [Series::new(name, values), ..]).unit(..)`. A
bar chart draws one series, the first (gpui-component's `BarChart` takes one); a line chart draws a
line per series, and its tooltip lists them all. The legend under the drawing names each series in
its colour: the primary, then a categorical sequence (`chart::colour`) that stays clear of every
state's hue, so no series reads as done, failed or waiting. `ChartTable::new(id, data)` is the same
data as a table, the form a screen reader reads, and `data.text()` the table as tab-separated
lines, what an application copies (a tab or a line break inside a label or a name becomes a space).

The drawing is gpui-component's charts (the feature enables gpui-kit's `component`), with their
motion on the kit's durations: the data draws in over `COVER` the first time it is painted, and a
crosshair and a tooltip follow the pointer, fading over `HOVER`. With reduced motion the data is
drawn at once. They read gpui-component's theme for their grid, axes and tooltip:

- an application with no such theme gets one the kit makes, which follows the palette;
- an application with its own (it uses gpui-component's widgets) keeps it, and the kit sets only
  the series' colours and the grid in it.

With the feature, `init` starts gpui-base alone, not the whole of gpui-component, whose theme would
restyle the base layer's scrollbars: an application that uses gpui-component's own widgets beside
the charts calls `gpui_kit::component::init` itself. Without the feature, nothing changes: `init`
starts what gpui-kit's features the application enabled start, as before.

A test finds `<id>-plot` (the drawing), `<id>-legend-<series>` (its name as its label), and in a
table `<id>-cell-<row>-<column>`, the header row 0 and the labels column 0.

## The inks of code

`Syntax::of(&palette)`, or `syntax(cx)` for the palette in use, gives the ink of each kind of token
a highlighter tells apart: `keyword`, `string`, `comment`, `type_`, `number`, `function`,
`constant`, `punctuation`, and the `inserted` and `deleted` lines of a diff. A token is not a
state: keyword (magenta), string (lime), type (yellow), number and constant (pink) and function
(sky) are hues of their own, clear of every state's hue and of each other, lighter on a dark page
as a chart's series are, and moved until they read on `card` and `card2`. A comment is `faint`,
punctuation `text`, and a diff's lines `ok` and `fail`, as `add` and `del` are. Code cross-fades
with the theme. `Ink` names a kind and `Syntax::ink` gives its colour. The kit holds no
highlighter: the application tells the kinds apart and draws each in its ink, or gives them to a
`CodeEditor`.

## An editor of code

`CodeEditor` is a text of code that is edited, or only read: its lines are numbered, a long one
scrolls sideways, and it is as large as what holds it. The editing is gpui-base's own engine, which
the kit already stands on: no dependency comes with it, and no grammar.

```rust
use gpui_design_system::{CodeEditor, CodeEvent, Coloured, Icon, Ink, LineMark, Tone};

let code = cx.new(|cx| {
    let mut code = CodeEditor::new("code", "Source", text, window, cx);
    code.set_colouring(
        |line, _| Coloured {
            inks: line.find("//").map(|at| (at..line.len(), Ink::Comment)).into_iter().collect(),
            then: 0,
        },
        cx,
    );
    code
});
cx.subscribe(&code, |app, code, event: &CodeEvent, cx| match event {
    CodeEvent::Changed => app.read_again(code.read(cx).text(cx)),
    CodeEvent::CaretLine(line) => app.show_what_is_on(*line),
    CodeEvent::Left => {}
})
.detach();
```

- `set_colouring(f, cx)`: `f` is given a line, without its end, and what the line above left, a
  number whose meaning is its own (0 for the first line, 1 inside a comment that is still open). It
  gives back the ranges of bytes that have an `Ink`, in their order, and what the line leaves to
  the next. It is called again for a line that changed, then for those below while what they are
  left changes, 32 KB at a time: the typing never waits for the end of a long text. A line over
  10,000 bytes keeps the ink of the text.
- `set_marks([LineMark::new(line, tone, sign)], cx)`: the marks from now on, one to a line, the
  first line being 1. A mark washes its line and puts its sign beside the number; it follows its
  line as the text changes above.
- `line(cx)` is the line of the caret, `CaretLine` says it when it is another one.
  `go_to_line(line, cx)` puts the caret on a line and brings it into sight, and never takes the
  focus; it is not told back.
- `text(cx)`, and `set_text(text, window, cx)` for a text that comes from outside: the caret and
  the first line in sight stay on what they are on, and one undo takes it back. It is not told as
  `Changed`; its undo is.
- `set_saved(text, cx)` says what is saved (at first, the text it was made with), `differs()`
  whether the text is another one.
- `set_read_only(true, cx)`: the caret, the selection and the copy stay, and `set_text` still
  works. What was typed before can no longer be undone.
- `Tab` writes a tab, drawn over 4 columns. `Escape` leaves the text and says `Left`; from there
  `Tab` goes on and `Shift+Tab` comes back, and the next `Escape` is what is around's. In a text
  that is only read, `Tab` goes on.
- It has no search, no folding and no list of completions. `Ctrl+F` is left to the application.

The frame and the line of the caret fade with the focus and the frame with the hover, over `HOVER`;
marks fade in and out over `HOVER`; a line out of sight is glided to over `PANEL`, which a scroll of
the person's stops. A test finds `<id>-text`, and in `seen` `<id>-ring` and `<id>-mark-<line>`. A
mark is not told to a screen reader: what it says is also said elsewhere (a message under the text).

## A QR code

`QrCode::new(id, text, label)` draws the QR code of `text` (a link, a pairing code): near-black
modules on a near-white plate, with the quiet zone of 4 modules inside the plate. The colours are
the same in every theme, dark ones included, on purpose: a scanner expects dark on light, and a
plate that followed the palette would pass through mid-greys while a theme changes, at a moment
it does not scan.

- `label` names what the code holds for assistive technology (never the text itself).
- `.size(px)` is the most it takes a side (288 by default). The module is the whole number of
  pixels that fits, at least 1 px, so the plate can be a little smaller than `size`, and larger
  under (modules + 8) px.
- `.shown(false)` folds it away and fades it out; `true` unfolds it and fades it in.
- The error correction is Medium, which keeps a text of 180 characters (a link and a base32 code)
  at 53 modules. A text over 2331 bytes draws nothing at all: no plate, no label, no unfolding.
- The encoder is the `qrcodegen` crate (MIT).

## A machine mark

`MachineMark::new(id, icon, colour, state, label)` is a machine's own icon in its own colour with a
small badge on its bottom-right corner, for an application that shows several machines side by
side. The icon and its colour are the application's and never change with the state: the state is
the badge's **shape**, so it never relies on the machine's colour.

| `MachineState` | badge | icon |
|---|---|---|
| `Here` | a solid house | the machine's colour |
| `Online` | a filled green dot | the machine's colour |
| `Offline` | a hollow ring | greyed |
| `Update` | an amber dot with an up arrow | the machine's colour |
| `Unknown` | a dashed ring | the machine's colour, a little faded; darkened or lightened when faded it would not reach 3:1 with what is behind it |

- `.size(MarkSize::Large | Medium | Small)`: 16, 14 or 12 px (a heading, a row, a line of small
  text). The badge is 0.58 of the icon's side and hangs out of its box by 0.24 of it, right and
  bottom: leave room.
- The badge sits on a cut-out of the surface behind it. `.on(colour)` gives that surface (the left
  tree's by default); a row that is hovered or chosen passes its own, and the cut-out follows it
  over `HOVER`.
- `label` (`server · offline since 09:33`) is the mark's tooltip and its accessible label.
- A state that changes fades and scales the old badge out and the new one in, and moves the
  icon's colour, over `PANEL`; with reduced motion they jump. A first state is simply there.
- The colours are the palette's (`text`, `ok`, `faint`, `wait`, `on_wait`), so both themes have
  their own. The house, the arrow and both rings are painted as paths (GPUI draws no solid house
  and no dashed circle from a style; a ring keeps its thickness in a look with a thick border); the dots are
  boxes shaped by the look.
- A test finds the mark as `<id>`, its icon `<id>-icon`, its badge `<id>-badge`, the cut-out
  `<id>-cutout` and the shape drawn `<id>-here`, `-online`, `-offline`, `-update` or `-unknown`.

## Tabs that open and close

`Tabs::new(id, label, chosen).tab(key, name)` switches what is shown; `.counted(key, name, count)`
says how many it lists. A tab may have an icon (`.icon(Icon::File)`, after the tab it is for) and
a cross (`.closable()`, likewise); one without is never closed. `.on_choose(f)` is told the index
clicked or reached by a key, `.on_close(f)` the index the cross (`<id>-<key>-close`, "Close
<name>"), the middle button or Delete asks to close. The application removes the tab and says which
one is chosen next; the marker slides to it.

- A tab that comes grows in and fades in, one that goes shrinks out, over `PANEL`.
- A tab with something not kept in it has a dot: `.unkept(words)`, after the tab it is for, with
  the application's words or `None`. The dot stands where the cross is and fades into it under
  the pointer; the cross is pressed there at any time. A tab without a cross has it in its end
  padding. The tab keeps its width. The words are the tab's description for an accessibility
  client, and follow the name in the tooltip of a cut one.

  ```rust
  Tabs::new("docs", "Documents", chosen)
      .tab("letter", "Letter")
      .closable()
      .unkept(changed.then(|| "changes not kept".into()))
  ```
- A name wider than 180 px is cut with an ellipsis and said whole in a tooltip.
- Tabs never shrink: without the room they scroll sideways, the chosen one brought into sight.
- The tabs are one stop of the Tab key: the arrows go round them, Home and End the first and the
  last, Delete closes the chosen one, and the focus stays on the tabs.
- `.on_menu(f)` is told the index of the tab whose menu is asked for and the point to open it at:
  the pointer for a right click, under the tab for the Menu key and Shift+F10 on the chosen one.
  The tab is not chosen by it. The application opens a `Menu::context` there with `open_at`.

## A list the keys move

`KeyList::new(id, label, &scroll, max_height).chosen(Some(n)).on_choose(f).children(rows)` is a
column of rows (`ListRow`s, the chosen one `.selected(true)`) that is one stop of the Tab key. The
up and down arrows move the choice, Page Up and Page Down by a view, Home and End to the first and
last. While the keyboard is on it a ring stands around the chosen row, or around the list while
none is chosen. It scrolls past `max_height` as a `ScrollArea`, the chosen row brought into sight.
With `None` in place of `max_height` it is as tall as what it is in, which has a height of its own (a
pane). `.track_focus(&focus)` gives it the screen's own focus, to put the keyboard on it.
Rows of a `Listing` are given with `.item(id, placement, row)`.

Every one of those rows is built on every frame: right for some dozens, not for thousands. A long
list gives the rows of one height in place of children, and only those in sight, with two around on
each side, are built, also on the way to a far one:

```rust
KeyList::new("letters", "Letters", &scroll, px(400.))
    .chosen(chosen)
    .on_choose(f)
    .uniform_rows(
        letters.len(),
        px(36.),
        move |n| ids[n].into(),                      // which row is at an index
        move |n, _, _| ListRow::new(ids[n], names[n].clone()).selected(chosen == Some(n)),
    )
```

- The keys, the ring, the bar, the parts and what a screen reader is told are the same; it is told
  how many rows there are too.
- **The place is kept when rows come or go above**, while the list fills. The application says the new
  index of the chosen row with `.chosen(..)` and nothing else: by the keys the list knows that the
  rows are the same ones further down, and moves its scroll with them. The chosen row stays
  where it is when it is in sight, the first row in sight otherwise. A list at its very top, whose
  chosen row is not in sight, stays at its top and shows what comes.
- The key is what tells the row from the others wherever it goes, never its index, and is cheap (a
  number, a shared text): when the rows changed, all the keys may be read once.
- **Rows that come and go are not animated one by one** in the long list: they are there, or gone,
  at once. The hover, the choice, the ring and the glide to the chosen row are animated as in the
  short one. A list whose rows should unfold is a `Listing`'s, given with `.item(..)`.

### In groups, and as tiles

A long list may be in groups, and its rows be tiles instead:

```rust
let list = KeyList::new("photos", "Photographs", &scroll, px(600.))
    .chosen(chosen)
    .on_choose_with(f)                              // told the index and the keys held
    .groups(p.bg, sizes, move |n, _, _| {           // how many rows each month has
        GroupHeading::new(months[n].clone()).trailing(places[n].clone())
    })
    .uniform_rows(photos.len(), px(if tiles { 170. } else { 36. }), key, row);
let list = if tiles { list.tiles(px(150.), px(4.)) } else { list };
```

- **A heading** says its name, how many rows the group has and what `.trailing(..)` gives it. The one
  of the group at the top of the view stays there, its rows passing under it, until the next one
  pushes it away. The colour given to `.groups` is the opaque one the list is drawn on. The keys go
  from a row to a row, over the headings, and a row they go to is never left under one. The sizes
  add up to the number of rows; a group may have none.
- **Tiles**: as many columns as fit for the least width, all as wide, with the gap between them; the
  height is the one of `.uniform_rows`, and `row` builds the tile, as large as its place
  (`.size_full()`). Left and right move by one; up, down and the pages keep the column, also past a
  line too short for it.
- **From one to the other**, the application gives `.tiles(..)` or not, with the same keys. Then, and
  when the number of columns changes, the chosen row, or the first in sight when it is not, stays in
  sight at about the same height; what was in sight glides to its new place over `PANEL`, what
  comes fades in, and what is no longer in sight is gone at once.
- The columns follow the width the last layout measured: a list never laid out draws its tiles from
  its second frame on.
- **Several chosen**: `.on_choose_with(f)` in place of `.on_choose(f)` also tells the keys pressed with
  Shift or Ctrl (Cmd on a Mac), and which are held. The application decides which rows are chosen
  and draws them so; `.chosen(..)` stays the one the keys are on, which has the ring. A click is the
  row's own, whose event says the same (`event.modifiers()`).

### As a tree

The rows of a long list may be a tree whose branches fold: a table of contents, folders of documents.

```rust
KeyList::new("contents", "Contents", &scroll, px(400.))
    .chosen(chosen)
    .on_choose(f)
    .uniform_rows(rows.len(), px(28.), key, move |n, _, _| {
        TreeRow::new(ids[n], names[n].clone()).selected(chosen == Some(n))
    })
    .tree(
        move |n| match rows[n].holds {               // what the row at an index is
            true => TreeNode::branch(rows[n].level, rows[n].unfolded),
            false => TreeNode::leaf(rows[n].level),  // the first level is 1
        },
        move |n, unfold, _, cx| { /* keep that row n is unfolded, or folded */ },
    )
```

- **The application gives the rows that are unfolded**, in order, each branch followed by what it holds,
  and keeps what is folded. It is told what to unfold or fold, by a key, a chevron or a screen reader.
- **Right** unfolds a folded row, then goes to its first child; **Left** folds an unfolded one, then goes
  to its parent. The other keys go through the rows as in any list. With `.on_choose_with(f)`, Shift and
  Ctrl are told when Left and Right go to a row.
- **What a branch holds unfolds and folds away** over `PANEL` and what is under it slides, whoever
  turned it, the application too. Only what is in sight moves and is built, for ten rows as for ten
  thousand, and a branch turned above the view moves nothing in it. Rows that come and go otherwise
  do so at once.
- **The closures hold what they show** (a shared list), and never look it up in the application by
  its index: those of the frame before draw what folds away, which the application no longer gives.
- **A branch folded over the chosen row**: the application has no index for that row any more and says
  `.chosen(None)`; the list then asks for the branch with `.on_choose(..)`, as a key would. The keys are
  never on a row that is not there.
- **`TreeRow` is its row**: it takes from the list its level, its state, its place and what its chevron
  does, is indented with a guide line for each level, and keeps the place of the chevron when it holds
  nothing. `.cut_middle()` cuts a long title in its middle. A button given to `.trailing(..)` calls
  `cx.stop_propagation()`, or its click is the row's too.
- It needs `.uniform_rows(..)`. `.groups(..)` are left out of a tree.

### A tree in tiles

With `.tiles(..)`, the same rows are one level of a grid: folders of photographs, recipes and their
steps. Going from lines to tiles changes nothing for the application but `.tiles(..)`.

```rust
KeyList::new("recipes", "Recipes", &scroll, px(400.))
    .chosen(chosen)
    .on_choose(f)
    .tiles(px(96.), px(4.))
    .band(px(72.), px(64.))                              // the small tiles of a band
    .band_heading(|n, _, cx| meta(format!("{} steps", count(n)), cx))
    .uniform_rows(rows.len(), px(88.), key, move |n, _, _| {
        TreeTile::new(ids[n], names[n].clone())
            .selected(picked(n))
            .size_full()
            .child(tile(n))                              // the application's own drawing
    })
    .tree(node, on_fold)
```

- **A tile that holds others unfolds in a band** as wide as the grid, just under its line, with a notch
  that points at it; what it holds, deeper rows included, is in it as smaller tiles on as many lines
  as they need. Several bands under one line follow each other in the order of their tiles.
- **The keys go by what is seen**: Left and Right to the tile before or after, into a band and out of
  it; Up and Down to the next line near the same place across, Down from a tile into the band under
  it; Home, End, Page Up and Page Down, Shift and Ctrl as in any list. **Space** unfolds and folds a
  tile, and folds the band a small tile is in, whose tile then takes the choice.
- **A band unfolds and folds** over `PANEL`, the rows under it slide and what is looked at stays in
  place, also when the width changes the number of columns: the tiles glide and the notch with them.
- **`TreeTile` is its tile**: it says what a `TreeRow` says to a screen reader and draws nothing of
  its own. The same item may be in two bands: each row has its key, and several rows may be drawn
  chosen while the keys are on one.

### Moved from a field over it

A search over a long list keeps the caret in the field while the arrows go through what it found.
The screen keeps a `ListKeys`, as it keeps the list's scroll, and gives it to both:

```rust
let field = SearchField::new("search", &self.input, "Search the letters").moves(&self.keys);
let list = KeyList::new("letters", "Letters", &self.scroll, px(400.))
    .moved_by(&self.keys)
    .chosen(chosen)                                 // its place among what matches, or none
    .on_choose(f)
    .uniform_rows(found.len(), px(36.), key, row);
```

- **Up, Down, Page Up and Page Down** in the field ask for a row as they do on the list, rows,
  tiles and groups alike: the column is kept, the headings crossed, a page is the last measured
  view. A choice that is not in the list is taken as none: Down takes the first, Up the last.
- **Every other key is the text's**: Left, Right, Home and End, also over tiles, and the arrows
  with Shift or Ctrl. A list where several may be chosen is told of none held. Enter and what is
  typed are the application's, as on any field: the kit filters nothing.
- **The ring stands around the chosen row while the field has the caret**, however it got there, as
  a searched `Select` marks the option its arrows are on. With none chosen there is none: the field's
  own border says where the keys are. The chosen row is brought into sight, a key held repeats.
- **To a screen reader** the focus stays on the field and the chosen row says it is selected, as
  an option of a searched `Select` does. A row the application builds says it itself (`ListRow`
  does).
- A list that is no longer drawn, or that has no row or no `.on_choose(..)`, leaves the keys to the
  field.
- It is one value for one list and one field, and not the list being told of the field, so that a
  field and a list in two places of a screen share it without either knowing the other.

## Carried from one list to another

What a row stands for is taken from it with `Carry` and dropped on a `CarryPlace`: photographs on an
album, documents on a folder.

```rust
// In a list, around each row (or tile, with `.size_full()`), whose click goes on working.
Carry::new(("take", id), Photos(chosen.clone()), "3 photographs")
    .count(3)
    .child(ListRow::new(id, name).on_click(f))

// Around what takes it: a row above all, any element.
CarryPlace::new(("album", id))
    .takes(
        move |photos: &Photos, _| photos.album != id,          // whether it takes these
        move |photos: &Photos, window, cx| { /* they were dropped here */ },
    )
    .child(ListRow::new(id, album))

// A place that is there only meanwhile.
presence("new-album", carrying::<Photos>(cx).is_some(), CarryPlace::new("new").takes(..).child(..))
```

- What is carried is of any type of the application's that is cloned at little cost (a key, a shared
  list of keys): it is given for each row that is drawn. A place takes the types it names, one
  `.takes(..)` for each.
- **It is taken** once the pressed pointer has moved more than 4 px. A small card follows the pointer
  with the name given and, for several, how many. The application is not told: it reads `carrying`
  as it draws, the window being drawn again when that changes.
- **The place under the pointer** that takes it is lit over `HOVER`. One that refuses shows nothing
  and the cursor says no. Of two, one inside the other, the inner one answers, also to refuse.
- **Given up**: by Escape, a release anywhere else (where it was taken from too), a window that loses
  the pointer or the focus. The card goes back to where it was taken from over `PANEL`, and nobody
  is told.
- **A list that is longer than its view** (a `KeyList`, any `ScrollArea`) scrolls while something is
  held within 36 px of its top or its bottom, faster nearer the edge.
- With reduced motion the card, the light and the way back jump; the list still scrolls, as it
  follows the hand.
- **The keyboard does not carry, nor does a screen reader: the application must give the same by a
  menu or a key** ("Move to…").

It is GPUI's own drag and drop underneath, so a drag that the application makes with `.on_drag` is taken
by a `CarryPlace` of its type too, without the card, the light and the rest. `Reorderable` stays the one
for the order inside a list.

## A line between two panes

### A text written in place

`MarkdownField::new(id, label, text, cx)` is an entity: a Markdown text drawn as a page and written
where it is read, with no mode to enter. A click puts the caret, and what is typed goes into the
Markdown there: what is not touched stays as its author wrote it. Enter makes a passage of the same
kind (the next item of a list), Backspace at the start of one takes its mark, then joins it to the
one before; the arrows go by what is seen, a table's cells included; copy, cut, paste, undo and redo
have their usual keys. What is copied from a field keeps its Markdown in another. `MarkdownFieldEvent::Changed` says that the user changed it, `.text()` gives
the Markdown, `set_text(..)` puts another in place with the caret in its passage (the same text
keeps what can be undone, another has nothing to undo), `set_editable(false)`
leaves it to be read and copied. Around its passages (`.passages()`): `set_marked(..)` draws a line in
the margin, `set_lit(..)` a fill that fades, `set_under(..)` an element of the application under one,
which unfolds and folds away; `go_to(passage)` scrolls there. What the user selected is said by
`.selected()`, as its Markdown, and where it stands by `.selection_bounds()`, by which a
`FloatingAction` is placed; `clear_selection(..)` lets it go. `.mono_links(f)` draws the links whose words `f` takes whole, in
the fixed-width face. A link opens on a click where it is only read or drawn whole, on Ctrl (Cmd) and
a click where it is written. A long text builds what is in sight, and
the caret does not blink: at rest it asks for no frame.

A step is taken back to the byte: what Enter made goes with Backspace, and with the caret when
nothing was written on its line. What is typed in a block of code never closes it (its fence gets
longer), and a bar typed in a cell of a table stays in it. A key reads again the blocks beside the caret, some 2 ms in
100,000 characters; one block as long as that (a list of 2,000 items), or a text with link
definitions (`[a]: …`), is read whole, some 40 ms.

`Split::new(id, label, size).pane(list).rest(message)` is two panes side by side and the line that
is dragged between them. The size is the sized pane's width, the application's:
`.on_resize(f)` is told `SplitChange::Changing(size)` while the line moves, then one
`SplitChange::Done(size)`, which is what to keep. `.min(..)` and `.max(..)` bound it (the most is
what the window has, less the least of the other pane), and `.usual(..)` is what two clicks give
back. `.sized(SplitPane::Right)` sizes the pane on the right; `Above` and `Below` stack the two,
the size then a height.

- What is asked never leaves the limits. A size given outside them is drawn within them and
  nothing is said. A most under the least loses: the sized pane keeps its least.
- The line is as wide as the look's border; what takes the pointer is 9 px, over both panes
  (`<id>-handle`, the drawn line `<id>-line`). While it is dragged nothing else of the window takes
  the pointer, a release outside of the window ends it, and Escape gives back the size from before.
- One stop of the Tab key: the arrows move it 10 px (`.step(..)`), with Shift ten times that,
  Home and End go to the least and the most.
- A key, two clicks or a size the application changes glide over `PANEL` (at once with reduced
  motion); a drag and limits that change are followed at once.

## A line carried across two versions of a picture

`Curtain::new(id, label, share).before(one).after(other)` lays two versions of a picture one over
the other: the first shows on the left of a line, the second on its right. Both keep the bounds of
the whole and are only clipped, so nothing is laid out again as the line moves; a `Split` gives
each side its own room, which is another thing. The place of the line is the application's, a share
of the width from 0 to 1: `.on_move(f)` is told `CurtainChange::Changing(share)` while it is
carried, then one `CurtainChange::Done(share)`, which is what to keep.

```rust
Curtain::new("versions", "Place of the line", self.share)
    .before(draft)
    .after(finished)
    .names("Draft", "Final")
    .on_move(move |change, _, cx| keep(change.share(), cx));
```

- Only the line, its knob and a 28 px band around them take the pointer (`<id>-handle`): a press
  anywhere else goes to the side that shows there. A drag of the line is followed as a `Split`'s:
  everywhere, a release outside of the window ends it, Escape gives back the place from before.
- One stop of the Tab key: the arrows move it by a hundredth (Shift: ten), Home and End go to the
  edges, two clicks give the middle back.
- The line is white between two dark edges in every theme, to be seen on any picture.
- `.names(..)` writes what the sides are called in the bottom corners; each fades while the line
  is over it.
- A key, two clicks or a place the application changes glide over `PANEL` (at once with reduced
  motion); a drag is followed at once.

## A page with nothing to show

`EmptyState::new(id, Icon::File, "No document yet").line(..).action(button)` is an icon, a title,
up to two lines and up to two buttons in the middle of the room it is given (give it a size). In a
room too small it starts at the top and scrolls. `.selectable()` lets its lines be selected and
copied, for an error someone looks up (the window needs the `Root` of gpui-kit). `EmptyLine` stays
for the one line of an empty list inside a page.

## A choice that may have none

`Segmented::optional(id, label, options, chosen)` is a choice among any number of words where none
may be chosen (`None`): named views, none of which is the one once the view is turned by hand.
`options` are `(key, words)` as `Segmented::new`'s, `.on_choose(f)` is told the index clicked or
reached by a key, and only the application unchooses. The mark slides from one to another, fades
out when there is none and comes back where the next one is (`<id>-mark`). Without the room for
its words it keeps to one line and scrolls sideways inside its frame (`<id>-scroll`), the chosen
one brought into sight.

`.unkept(index, words)`, on any `Segmented`, says that something behind a choice is not kept: a dot
fades in at its corner (`<id>-<key>-dot`), chosen or not, and `words` tell it to a screen reader. The
control keeps its width.

Every `Segmented` is one stop of the Tab key: the arrows choose the one before or after, round the
ends, Home and End the first and the last. A press leaves the focus where it was.

### One that is a number

`.number(index, value, limits, written, on_step)` makes the choice at `index` a number between a "-"
and a "+" of its own (`<id>-less`, `<id>-more`), each off at its limit:

```rust
Segmented::new("span", "How long", [("once", "Once"), ("weeks", ""), ("always", "Always")], chosen)
    .number(1, weeks, 1..=12, |weeks| format!("{weeks} weeks"), |weeks, _, _| {
        /* keep it, and make it the choice: a step chooses the number too */
    })
    .on_choose(|index, _, _| { /* a click on the number chooses it as it is */ })
```

It keeps the width of its widest writing. While it is the chosen one, the up and down arrows step it;
left and right go through the choices as ever.

## A number and its unit

`NumberField::new(id, label, value).min(0.).max(100.).step(5.).decimals(1).unit("ms")` is a number
between two buttons (`<id>-decrease`, `<id>-increase`, repeating while held), its unit beside it.
Put it in a `Field`, which draws its label. The up and down arrows step (Shift: ten steps), and so
does the wheel once the field has the focus or the pointer has rested on it, the page behind
staying put. A number typed is checked on Enter or as the focus leaves (a comma is a point, held
within the limits, rounded), and Escape gives back the value.

The value is the application's: `.on_change(f)` is told `NumberChange::Changing(v)` while a button,
an arrow or the wheel is at it, then one `NumberChange::Done(v)`, which is what to keep. A number
typed is only `Done`.

## A small number, stepped

`Stepper::new(id, label, value, 1..=20)` is a whole number between a "-" and a "+" (`<id>-less`,
`<id>-more`), never typed: each is off at its limit, and the number keeps the width of its widest
writing, so that the "+" stays under the pointer. `.written(|n| format!("{n} %"))` says how it is
written, `.step(5)` how far a step goes, and `.on_change(f)` is told the number asked for. One stop of
the Tab key: the arrows step it, Home and End go to its limits. Put it in a `Field`, which draws its
label. A number that is typed, held or has decimals is a `NumberField`.

## A cell tied to the next one

`GridCell::new(id, label, on)` is a cell of a grid that is in or not: days, seats. `.tied(true)` says
the one on its right is in too: the gap between them, `CELL_GAP`, fills over `PANEL` and no cell moves.
The application lays the grid out, never ties the last cell of a line, and turns a cell on
`.on_click(f)`. `.says("Monday 14")` is its name to a screen reader, `.size(w, h)` its size. Each is a
stop of the Tab key.

## A value on a line

`Slider::new(id, label, value, 0.0..=1.0)` is a value in a range, on a line with the value written
beside it:

```rust
Slider::new("opacity", "Opacity", opacity, 0.0..=1.0)
    .step(0.01)
    .mark(started_at)          // a notch, on which a drag stops lightly
    .written(
        |value| format!("{:.0} %", value * 100.),
        |typed| typed.trim_end_matches('%').trim().parse::<f64>().ok().map(|v| v / 100.),
    )
    .on_change(|change, _, _| match change {
        NumberChange::Changing(value) => { /* follow */ }
        NumberChange::Done(value) => { /* keep: one step of an undo */ }
    })
```

- A press anywhere on the row takes the value there and goes on as a drag, followed outside of
  the window too. The wheel changes nothing.
- One stop of the Tab key: the arrows move by a step, with Shift by ten, as Page Up and Page Down
  do; Home and End go to the ends. A key held is one change, `Done` as it is let go.
- A click on the value, or Enter, types it: Enter or leaving the field takes it, Escape leaves it,
  a comma is a point, and what is no number changes nothing.
- `.mixed("Mixed")` for several things that do not agree: no knob, the word instead of the value,
  and any change gives one value.
- The knob glides over `PANEL` to a value the hand did not drag (at once with reduced motion) and
  follows a drag at once.

## A colour in a panel

`ColourRow::new(id, label, colour, open)` is a colour among the settings of a panel: its name, a
small swatch and its value on a line, and the picker that unfolds under it, in place. A click folds
it again, and so does Escape:

```rust
ColourRow::new("calendar", "Calendar", self.colour, self.open)
    .on_toggle(cx.processor(|panel, open, _, cx| { panel.open = open; cx.notify(); }))
    .on_change(move |change, _, cx| match change {
        ColourChange::Changing(colour) => { /* follow */ }
        ColourChange::Done(colour) => { /* keep: one step of an undo */ }
        ColourChange::Cancelled(colour) => { /* as before the change: nothing to undo */ }
    })
```

- A drag is one change, `Done` as the button is let go; so is a key held, and a colour typed, `Done`
  on Enter or as the field is left. A row that folds, or is no longer drawn, ends what was going on.
- Escape during a drag gives back the colour of its start and leaves the row unfolded.
- `.mixed("Mixed")` for several things whose colours are not the same: the word instead of the value,
  a bar in the swatch, no knob, and any pick gives one colour, even the one the row was given.
  `Cancelled` then gives back several colours, which only the application knows: it takes its own.
- One stop of the Tab key while folded. The focus goes to the picker as it unfolds and comes back to
  the line as it folds.
- A colour set over another one says so, and is given back, in a `SetHere` around the row.

The picker is a `ColourPicker`, which takes the same `.on_change(f)` (in place of `on_pick`) and
`.mixed(word)`, and the width it is given with `.full_width()`: 200 px is enough.

## A ring of progress

`ProgressRing::new(id, share)` and `ProgressRing::unknown(id)` are drawn alone, 14 px (a line of
text) or `.size(px(32.))`, `.label("Copying")` naming them. A known share eases to each new one and
never goes back; an unknown one turns. With reduced motion the arc jumps, and an unknown one stands
still, lit and dimmed in turn. Given to `Button::ring`, it goes round the button and folds away
once full.

## A button that is held

`Button::on_hold(f)` is for what lasts as long as the button is down: a picture shown as it was
before, for as long as the button is held. `f` is told `true` when the hold starts and `false`
when it ends, by the left button of the pointer or by Space or Enter on its focus
(`.track_focus(..)`; a key that repeats starts it once).

```rust
Button::secondary("before", "Before")
    .track_focus(&self.before_focus)
    .on_hold(cx.listener(|editor, held: &bool, _, cx| {
        editor.show_before = *held;
        cx.notify();
    }))
```

Each `true` is followed by one `false`, the application guessing nothing:

- the pointer is released, over the button or away from it (leaving the button does not end it);
- the key that started it is released;
- the focus the button holds with leaves it;
- the window is no longer active;
- the button is disabled;
- the button is no longer drawn (it is known by its id, which must not change while it is held).

A window that closes takes its button with it and says nothing: an application that keeps what was
held beyond the window drops it with the window.

While it is held, the button is pressed and filled as a chosen one. A held button is not clicked:
`on_click` is not told. An accessibility client can only click: a click holds, the next one lets
go, and the button's toggled state says which it is.

## Toasts

A toast says what one would not see otherwise: what happened elsewhere, what can be undone, what
failed, what goes on, a question asked from elsewhere. What shows on the page itself needs none.

They stand at the top of the window, in its middle, each as wide as what it says, up to 460 px, and
each with a cross. The newest is in front, two more show behind it, and never more. The pointer or
the keyboard on them unfolds them and stops their time.

| | It stays | |
|---|---|---|
| `Toast::success(words)` | 4 s | |
| `.undo(label, run)` | 6.5 s | the time left goes around its icon |
| `Toast::notice(words)` | 8 s | something told: buttons, a click on its lines (`on_open`) |
| `Toast::failure(words)` | until its cross | |
| `Toast::running(words)` | until its end is said | a ring that turns, and a bar with `.share(0.4)` |
| `.stays()` on any | until it is answered | |

What goes on and its end are one toast: give both the same key.

```rust
toast(Toast::running("Copying recipes").detail("12 of 48 MB").share(0.25).keyed("copy"), cx);
// Later:
toast(Toast::success("recipes is copied").keyed("copy"), cx);
```

`.icon(icon)` gives another icon than the kind's, `.leading(draw)` a picture in its place: who speaks.

**Never over a field nor an open list.** A toast that would cover a text field of the kit, or a list
that is open, goes under it. An application says the same of what is its own with `uncovered`, a
child that takes no room:

```rust
use gpui_design_system::toast::uncovered;

div().child(yes).child(no).child(uncovered("answers"))
```

An application with a bar of controls along the bottom, or a column of them at the right, says how
much they take: the toasts are in the middle of what is left, never go down to the bar, and move
there when it changes. The same value said again costs nothing.

```rust
use gpui_design_system::toast::keep_off;

// Wherever the shell is drawn: the whole of what is taken, zero where nothing is.
keep_off(bar_height, column_width, cx);
```

**The keyboard.** The buttons and the crosses of the toasts in sight are stops of the Tab key.
Escape closes the one in front when nothing else is open and nothing else took the key; once one
that had the focus is closed, the focus goes back where it was.

## The Tab key

A `Button` given `.track_focus(&handle)` (the handle a `tab_stop(true)`) and every `ChoiceRow` that
can be picked are stops of the Tab key; Space and Enter press them. The one the keyboard is on shows
the focus ring, in the ink of the text: around a button, as the border of a row. It fades over
`HOVER`, and a focus the pointer gave shows none. A press on a `ChoiceRow` picks it and leaves the
focus where it was. A test reads the ring in `seen` under `<id>-focus-ring`, how far it is in and its colour.

An open `Modal`, `Confirm` or `Question` has the keys, as its scrim has the pointer. Tab and Shift+Tab go round its
stops, never to the page behind. The focus is in it from its first frame (where the owner gave it, on
the dialog itself otherwise) and goes back where it was once it closes, unless the owner gave it to
something else. A key pressed while the focus is behind brings it into the dialog, and Space or Enter
presses nothing there. A dialog over a dialog has its own stops, and gives the focus back to the one
below; the panel of a `Popover` has its own too. For the focus to be given back, draw the dialog all the
time and say whether it is open, as its animation asks.

Cancel, the actions given to a `Modal` and the danger button of a `Confirm` are stops, after the fields (a
large one's, and its close button, before its body, as they are drawn), with nothing for the owner to do:
each `Button` there has a focus of its own, or the one `.track_focus(..)` gave it. A disabled one is
skipped. None has the focus as the dialog opens unless its owner gives it, and a press leaves the focus in
the field that has it. Enter in a text field stays the field's own.

`Modal::crossed()` closes a dialog by a cross in its header, `<id>-close`, in place of Cancel: for a form that
keeps what was typed, or one that saves as it goes. The cross is the first stop, before the fields; Escape and a
click outside close it too, and with no action it has no footer. `Icon::Someone`, three dots, is the mark of what
waits for someone else: `palette.away` is its ink.

The body of a dialog scrolls to the stop that has the focus when it is out of sight, over `PANEL`; a scroll
of the user's stops it. A large dialog, whose body scrolls by itself, is wrapped in a
`FollowFocus::new(id, &scroll, column)` for the same.

## What an accessibility client is told

A screen reader, or a program that drives the window through the system's accessibility bus, finds
every component by its **role** and its **name**, reads its **state**, and does what a click does.
With no client attached nothing of it is built, and a page at rest still draws no frame with one.

| Component | Role | State |
|---|---|---|
| `Button`, `Chip` clicked, a remove button | button | disabled, pressed (`choice`, held by `on_hold`), expanded (`.expanded(open)`) |
| `TreeRow` | tree item | level (`.level(n)`: 1 for a `top` row, 2 otherwise), expanded, selected |
| `TreeTile` in a `KeyList` tree in tiles | tree item | level, place, expanded, selected; it takes `Expand` and `Collapse` |
| `ListCard`, `ListRow`, `FlatRow`, `RemovableChip` | list, list item | selected |
| `ScrollStrip` given a `.role(role, name)`, `ScrollArea` given a `.role(role)` | that role | |
| `TokenField`, `CodeEditor`, a field given to `text_input` | (multi-line) text input | its text, its placeholder, disabled |
| `Checkbox`, `Switch`, a square `ChoiceRow` | check box, switch | on, off, mixed, disabled |
| `RadioChoices`, `Segmented`, `FilterChips`, `Swatches`, a round `ChoiceRow` | radio group, radio button | chosen |
| `Month` | radio group, its value the day the keys are on; radio button | chosen, disabled out of its limits |
| `Stepper` | spin button, its two buttons | value, limits, step; a button off at its limit is disabled; it takes `Increment` and `Decrement` |
| The number of a `Reorderable`'s row | spin button | its place and how many there are; it takes `Increment` and `Decrement` |
| `ToggleChips` | button | pressed |
| `Subjects` | list, list item, the name of a group a heading | selected; the word of one that is off is its description |
| `Usage` | meter | percentage |
| `Lit`, `Excerpt` | group; the whole text is told | |
| `GridCell` | check box | in or not |
| `NumberField` | spin button (its unit in its name), its buttons and its text | value, limits, step, disabled; it takes `Increment`, `Decrement` and `SetValue` |
| `Tabs` | tab list, tab, the cross a button | selected; what is not kept, in the tab's description |
| `KeyList` | list, the heading of a group a heading; with `.tree(..)`, a tree | with `uniform_rows`, how many rows; the `TreeRow`s of a tree say their level, their place among their siblings and how many those are |
| `Slider` | slider, and a button on its value | value (none when mixed), the value as written, range, step, disabled; it takes `Increment`, `Decrement` and `SetValue` |
| `MarkdownField` | multiline text input; a document when it is only read | its name, its Markdown; the line in its margin says its label |
| `ColourRow` | button, and its value read | the colour or the word for several, expanded |
| `Split` | splitter | value, limits, step; it takes `Increment`, `Decrement` and `SetValue` |
| `Curtain` | slider | the place of the line, in percent; it takes `Increment`, `Decrement` and `SetValue` |
| `EmptyState` | group, its lines read; copied when `selectable` | |
| `Select` | combo box, list box, option | expanded, disabled; an option: checked when chosen, selected too under the arrow keys |
| `Dropdown`, `Menu` | button, menu, menu item (with a check or a switch: its own role) | expanded, checked, disabled and why |
| `Disclosure`, `Group`, `Unfolding`, `Summary`, `QuoteChip`, a `Reorderable`'s heading | button | expanded |
| `Modal`, `Confirm`, `Question` | dialog, alert dialog | modal; a picture of a `Question` is an image with its name, and why its main action waits is read out |
| `Popover` | dialog | |
| `PointedList` | dialog, list box, option | an option: checked when it is the current one, selected too when it is pointed at, its second line as its description |
| `Toast` | alert for a failure, status otherwise | read out as it comes |
| `Progress`, `ProgressRing` | progress indicator | percentage |
| `Field`, `SearchField`, `TextField`, `SettingRow` | group, holding its control | |
| `FolderPicker` | group: a text input, a list, buttons | that it waits is a status, why it was refused an alert |

What unfolds takes `Expand` and `Collapse`, a text field `SetValue` and `Focus`, a row with a menu
`ShowContextMenu`; the rest takes `Click`. What a row draws only under the pointer
(`TreeRow::actions`) is told all the time.

On Linux the bus is AT-SPI, and AccessKit's adapter passes on less than the kit says: a client reads
roles, names, what is checked, pressed or selected, and the text of a field; it can `Click` and give
the focus. It is not told what is expanded or that a button is disabled, and cannot set a field's
text there: it types into the field that has the focus.

While a client is attached, Shift+Tab stays on a text field that has the focus (GPUI knows a stop by its
focus handle, which the field's node shares with its input); Tab goes on from it.

What the application still says itself:

- **A text field.** The `Input` and `Textarea` of `gpui_kit::base::input` say nothing of
  themselves: give the element drawn tight around one to `text_input` (gpui-component's say their
  own, and are not given to it). `TokenField::label(..)` names a token field (its
  placeholder does otherwise).

  ```rust
  text_input(div().id("title-text").flex_1(), &self.title, "Title", window, cx)
      .child(Input::new(&self.title))
  ```

- **A name the kit cannot know:** `Popover::label`, `Drawer::label`, `Progress::label`,
  `Unfolding::label`.
- **What it draws itself:** an id, `.role(..)` and `.aria_label(..)`. GPUI drops the label of an
  element that has no role.
- **Ids that differ.** A node is known by the ids above it and its own, and only elements that have
  an id count: two rows `div().child(TreeRow::new("a", ..))` are the same node, whatever is around
  them. Once a client is attached, a debug build panics on the second; a release build drops it from
  the tree, with no message, and a click on the one left runs the handlers of both.
- **A click on what it draws itself.** GPUI answers a client's click on such an element by pressing
  the mouse at its middle, so what is scrolled out of view, or under something else, is not the one
  that is clicked: give it `.on_a11y_action(AccessibleAction::Click, ..)`. The kit's components do:
  a client's click runs their own handler wherever they are, and nothing when they are disabled or
  behind an open `Modal`.

## The rules the kit holds

Its tests are its contract: GPUI's own `.hover(..)` is refused (every colour fades), everything
that moves is animated with the same durations and easing, overlays stack and close as one, long
texts are cut with their whole text at hand, a label is never on an element with no role (it would
not be told), and a scan keeps the sources from naming what an application is about.

```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo test --no-default-features
cargo run --example gallery
cargo run --example components
cargo run --example list_parts
cargo run --example code_editor
```

The tests run on GPUI's test platform and open no window.

## Pictures of the examples

A pull request that touches what is drawn (`tools/drawn.sh`) gives pictures of the six examples,
in both themes: each page whole, and what only shows itself after a gesture drawn open. The `gallery`
job of the run makes them in a compositor without a screen, and keeps them for 14 days:

```
gh run download <run> -n gallery-pictures -D <folder>
```

They are for a person to look at: nothing compares them, and no pixel refuses a pull request. The
job is red when an example does not start, a gesture finds nothing, what was to open changed
nothing, or a page is longer than its screen.

`tools/gallery-pictures.sh` holds the list of the pictures, and runs on CI only. A new component is
added to an example; one that opens by a gesture also gets its line in that list, naming the ids to
click or to point at.

## Licence

AGPL-3.0-only (see `LICENSE`). The bundled Geist and Geist Mono fonts are under the SIL Open Font
License (`assets/fonts/OFL.txt`).
