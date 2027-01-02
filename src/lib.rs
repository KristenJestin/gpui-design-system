//! The shared window components of an application: tokens, rows, cards, menus, dialogs, toasts and
//! the motion they share.
//!
//! Every screen is built from these pieces, with the same tokens, the same states and the same
//! motion. A second, slightly different version of one of them is a defect. The kit knows nothing
//! of what an application is about: the application tells it its name and its look at [`init`].

mod a11y;
pub mod appearance;
pub mod asked_name;
mod bands;
mod branches;
pub mod bulk_bar;
pub mod button;
pub mod card;
pub mod carry;
#[cfg(feature = "chart")]
pub mod chart;
pub mod checkbox;
pub mod chip_picker;
pub mod choice_row;
pub mod code_editor;
pub mod color;
pub mod colour_picker;
pub mod colour_row;
mod colouring;
pub mod confirm;
pub mod curtain;
pub mod cut;
pub mod diff;
pub mod disclosure;
pub mod dot;
pub mod drawer;
pub mod drawn;
pub mod dropdown;
pub mod excerpt;
pub mod field;
pub mod field_list;
pub mod filter_chips;
pub mod floating;
pub mod folder_picker;
pub mod follow;
pub mod fuzzy;
pub mod grid_cell;
pub mod group;
mod held;
mod hold;
pub mod icons;
pub mod identity;
mod ids;
mod in_place;
mod inert;
mod interact;
pub mod key_list;
pub mod layer;
mod line;
pub mod lines;
pub mod list_picker;
pub mod listing;
pub mod lit;
pub mod look;
pub mod machine_mark;
pub mod markdown_field;
pub mod menu;
pub mod modal;
pub mod model_choice;
pub mod model_picker;
pub mod month;
pub mod motion;
pub mod number_field;
#[cfg(feature = "omarchy")]
pub mod omarchy;
pub mod page;
pub mod pager;
pub mod path;
pub mod picture;
mod plan;
pub mod pointed_list;
pub mod popover;
pub mod progress;
pub mod qr_code;
pub mod question;
pub mod quote;
pub mod radio;
pub mod rename;
pub mod reorder;
pub mod reveal;
pub mod ring;
pub mod rows;
pub mod scroll_area;
pub mod scroll_strip;
pub mod search_field;
pub mod seen;
pub mod segmented;
pub mod select;
pub mod set_here;
pub mod setting;
pub mod skeleton;
pub mod slider;
pub mod space;
pub mod split;
pub mod split_button;
pub mod stepper;
pub mod subjects;
pub mod subpage;
pub mod swatches;
pub mod switch;
pub mod syntax;
pub mod tabs;
pub mod tag;
pub mod text_field;
pub mod theme;
mod through;
pub mod toast;
pub mod token_field;
pub mod tokens;
pub mod tree_tile;
pub mod typography;
mod uncovered;
pub mod unfolding;

use gpui_kit::App;

pub use a11y::text_input;
pub use appearance::{Appearance, DesktopTheme, Source};
pub use asked_name::AskedName;
pub use branches::TreeNode;
pub use bulk_bar::BulkBar;
pub use button::{Badge, Button, ButtonKind, Tooltip, tipped};
pub use card::{Block, Card};
pub use carry::{Carry, CarryPlace, carrying};
#[cfg(feature = "chart")]
pub use chart::{Chart, ChartData, ChartTable, Series};
pub use checkbox::{CheckState, Checkbox};
pub use chip_picker::{ChipOption, ChipPicker, RemovableChip};
pub use choice_row::ChoiceRow;
pub use code_editor::{CodeEditor, CodeEvent, LineMark};
pub use colour_picker::{ColourChange, ColourPicker};
pub use colour_row::ColourRow;
pub use colouring::{Coloured, LineState};
pub use confirm::Confirm;
pub use curtain::{Curtain, CurtainChange};
pub use cut::{CutText, QUOTED_CHARS, quoted, quoted_title, tipped_when_cut};
pub use diff::{DiffLine, DiffLines};
pub use disclosure::Disclosure;
pub use dot::DotKind;
pub use drawer::{Drawer, Side};
pub use drawn::DrawnBlock;
pub use dropdown::{Align, Dropdown, ListAnchor, MenuItem};
pub use excerpt::Excerpt;
pub use field::{Field, StyledField, field_style, follow_theme};
pub use field_list::{FieldList, FieldListEvent, FieldListWords};
pub use filter_chips::{FilterChip, FilterChips, ToggleChips};
pub use floating::FloatingAction;
pub use folder_picker::{FolderEvent, FolderPicker, FolderPlace, FolderWords};
pub use follow::FollowFocus;
pub use grid_cell::{CELL_GAP, GridCell};
pub use group::{Group, Grouped};
pub use icons::{Icon, Icons, icon};
pub use identity::{Identity, identity};
pub use interact::{
    Hoverable, dismiss_on_navigate, dismiss_top_overlay, fade, hoverable, keys_held, open_overlay,
    pressable, selectable, text_region, tint,
};
pub use key_list::{GroupHeading, KeyList, ListKeys};
pub use lines::{
    CardHead, Chip, FlatRow, FooterAction, LINE_GAP, LabelledLine, caption, lines_block,
};
pub use list_picker::ListPicker;
pub use listing::{Item, Listing, Placement};
pub use lit::Lit;
pub use look::{Corners, Fonts, Look, Shadow, Sizes, Typeset, look};
pub use machine_mark::{MachineMark, MachineState, MarkSize};
pub use markdown_field::{MarkdownField, MarkdownFieldEvent, Passage, PassageKind};
pub use menu::{MENU_HINT, Menu, with_menu};
pub use modal::Modal;
pub use model_choice::{Chosen, ModelChoice, ModelEntry};
pub use model_picker::{ModelAccount, ModelPicker, ModelProvider, ModelWords};
pub use month::{Day, Month, MonthWords};
pub use number_field::{NumberChange, NumberField};
pub use page::{EmptyLine, EmptyState, PageHeader, Section};
pub use pager::{Dots, Sliding, sliding};
pub use path::path_line;
pub use picture::{PICTURE, Picture};
pub use pointed_list::{PointedList, PointedRow, Pointing};
pub use popover::Popover;
pub use progress::{Progress, Usage};
pub use qr_code::QrCode;
pub use question::{Question, QuestionPicture};
pub use quote::{QuoteBlock, QuoteChip};
pub use radio::RadioChoices;
pub use rename::Rename;
pub use reorder::{ReorderGroup, Reorderable, RowMove};
pub use reveal::{
    Changing, Fold, Growing, Presence, PresenceOf, PulsingLabel, changed, changing, enter,
    fold_frame, growing, presence, presence_of,
};
pub use ring::ProgressRing;
pub use rows::{
    ListCard, ListRow, Tie, TieAt, TreeRow, meta, section_label, tie_below_id, tie_id,
    tie_through_id, tie_turn_id, toggle_id, tree_children, tree_through, tree_tie, tree_tie_at,
    turning,
};
pub use scroll_area::ScrollArea;
pub use scroll_strip::{ScrollStrip, StripHandle};
pub use search_field::SearchField;
pub use segmented::Segmented;
pub use select::{Select, SelectOpener, SelectOption, Tone};
pub use set_here::SetHere;
pub use setting::SettingRow;
pub use skeleton::{Awaiting, Skeleton, awaiting};
pub use slider::Slider;
pub use split::{Split, SplitChange, SplitPane};
pub use split_button::SplitButton;
pub use stepper::Stepper;
pub use subjects::{Subject, Subjects};
pub use subpage::Subpage;
pub use swatches::{Swatch, Swatches};
pub use switch::Switch;
pub use syntax::{Ink, Syntax, syntax};
pub use tabs::Tabs;
pub use tag::Tag;
pub use text_field::TextField;
pub use theme::{Palette, Theme, palette};
pub use toast::{Toast, ToastKind, ToastStack, toast};
pub use token_field::{Piece, Token, TokenEvent, TokenField, TokenLook, TokenText};
pub use tokens::{
    Afloat, Dialogs, Durations, Heights, Paints, Radii, Round, SoftShadow, TextStep, TextStyle,
    Tokens, tokens,
};
pub use tree_tile::TreeTile;
pub use typography::{FontRole, Type};
pub use unfolding::{Summary, Unfolding};

/// Initialises gpui-kit (which reads the system's reduced-motion setting), the bundled fonts and
/// the theme, for the application `identity`: its first desktop source's when it offers one and
/// it can be used, its first theme's otherwise. Register [`Icons`], or assets that serve it, as
/// the application's assets. The kit is drawn in its own look ([`Look::default`]).
pub fn init(identity: Identity, cx: &mut App) {
    init_with(identity, Look::default(), cx);
}

/// [`init`], the kit drawn in `look`: the application's faces, corners, borders, shadow and
/// sizes. Register the files of its own faces with [`typography::add_fonts`].
pub fn init_with(identity: Identity, look: Look, cx: &mut App) {
    init_with_typeset(identity, look, Typeset::default(), cx);
}

/// [`init_with`], the look's faces set by `typeset`: a mono face of the application's own, and
/// the pixel grid of each face that has one.
pub fn init_with_typeset(identity: Identity, look: Look, typeset: Typeset, cx: &mut App) {
    init_with_tokens(identity, look, typeset, Tokens::default(), cx);
}

/// [`init_with_typeset`], with what the application gives of its design by name: radii, the scale
/// of its texts, steps, soft shadows, durations and curves, heights, the focus ring, and which
/// role of the palette its controls and its dialogs take.
pub fn init_with_tokens(
    identity: Identity,
    look: Look,
    typeset: Typeset,
    tokens: Tokens,
    cx: &mut App,
) {
    // First: what follows is measured and moved with them.
    tokens::install(&tokens, &look);
    // With charts, gpui-kit's own `init` would also start all of gpui-component, whose theme
    // restyles the base layer (its scrollbars): the kit needs its charts alone, which read no
    // more than a few colours it gives them. Without charts, gpui-kit starts what the application
    // enabled, as it always did.
    #[cfg(feature = "chart")]
    {
        gpui_kit::base::init(cx);
        chart::install(cx);
    }
    #[cfg(not(feature = "chart"))]
    gpui_kit::init(cx);
    cx.set_global(identity);
    typography::register(cx);
    look::install(&look, &typeset);
    appearance::install(cx);
    held::install(cx);
    select::install(cx);
}
