//! A short list edited in place, for the gallery: the places of a walk as chips in a strip between
//! two arrows, the button that adds one, and the numbers of the walk. A place taken out can be put
//! back from the message that says it.

use gpui_design_system::{
    Button, CELL_GAP, Field, GridCell, Icon, Listing, RemovableChip, ScrollStrip, Segmented,
    Stepper, StripHandle, Toast, ToastStack, section_label, toast,
};
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, px,
};

const PLACES: [(&str, &str); 6] = [
    ("harbour", "Harbour"),
    ("market", "Market"),
    (
        "bridge",
        "The old bridge over the river, on the side of the mill",
    ),
    ("garden", "Garden"),
    ("museum", "Museum"),
    ("station", "Station"),
];

pub struct ShortList {
    id: &'static str,
    /// The places by their index in [`PLACES`], and the one under way.
    places: Vec<usize>,
    shown: Listing<usize>,
    under_way: usize,
    strip: StripHandle,
    /// The last place added, to bring it into view.
    added: u64,
    walkers: i64,
    span: usize,
    weeks: i64,
    days: [bool; 7],
    toasts: Entity<ToastStack>,
}

impl ShortList {
    pub fn new(id: &'static str, cx: &mut Context<Self>) -> Self {
        Self {
            id,
            places: (0..PLACES.len()).collect(),
            shown: Listing::default().at_rest(),
            under_way: 1,
            strip: StripHandle::default(),
            added: 0,
            walkers: 12,
            span: 1,
            weeks: 3,
            days: [false, true, true, true, false, true, false],
            toasts: cx.new(ToastStack::new),
        }
    }

    fn take_out(&mut self, place: usize, cx: &mut Context<Self>) {
        let Some(at) = self.places.iter().position(|other| *other == place) else {
            return;
        };
        self.places.remove(at);
        cx.notify();
        let this = cx.entity().downgrade();
        let message = Toast::notice(format!("{} is taken out", PLACES[place].1))
            .action("Put it back", move |_, cx| {
                this.update(cx, |list, cx| {
                    let at = at.min(list.places.len());
                    list.places.insert(at, place);
                    cx.notify();
                })
                .ok();
            })
            .reachable();
        toast(message, cx);
    }
}

impl Render for ShortList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let id = self.id;
        let now = cx.background_executor().now();
        self.shown.sync(
            self.places
                .iter()
                .map(|place| (PLACES[*place].0.to_owned(), *place)),
            now,
            cx.reduce_motion(),
        );
        let under_way = self.under_way;
        let chips = self.shown.rows().map(|row| {
            let place = *row.value;
            let chip = RemovableChip::new(format!("{id}-{}", row.key), PLACES[place].1)
                .present(!row.placement.is_gone())
                .under_way(place == under_way)
                .on_open(cx.listener(move |list, _, _, cx| {
                    list.under_way = place;
                    cx.notify();
                }))
                .on_remove(cx.listener(move |list, _, _, cx| list.take_out(place, cx)));
            match row.placement.is_rest() {
                true => chip.at_rest(),
                false => chip,
            }
        });
        let mut strip = ScrollStrip::new(format!("{id}-strip"), &self.strip)
            .arrows()
            .children(chips);
        if self.added > 0 {
            strip = strip.reveal(self.added, self.places.len().saturating_sub(1));
        }
        let missing = (0..PLACES.len()).find(|place| !self.places.contains(place));
        let add = Button::secondary(format!("{id}-add"), "Add a place")
            .leading(Icon::Plus)
            .dashed()
            .disabled(missing.is_none())
            .on_click(cx.listener(move |list, _, _, cx| {
                if let Some(place) = missing {
                    list.places.push(place);
                    list.added += 1;
                    cx.notify();
                }
            }));

        let this = cx.entity().downgrade();
        let walkers = Stepper::new(format!("{id}-walkers"), "Walkers", self.walkers, 1..=12)
            .on_change(move |walkers, _, cx| {
                this.update(cx, |list, cx| {
                    list.walkers = walkers;
                    cx.notify();
                })
                .ok();
            });
        let (this, stepped) = (cx.entity().downgrade(), cx.entity().downgrade());
        let options = [("once", "Once"), ("weeks", ""), ("always", "Always")];
        let span = Segmented::new(format!("{id}-span"), "How long", options, self.span)
            .number(
                1,
                self.weeks,
                1..=12,
                |weeks| match weeks {
                    1 => "1 week".to_owned(),
                    weeks => format!("{weeks} weeks"),
                },
                move |weeks, _, cx| {
                    stepped
                        .update(cx, |list, cx| {
                            (list.weeks, list.span) = (weeks, 1);
                            cx.notify();
                        })
                        .ok();
                },
            )
            .on_choose(move |span, _, cx| {
                this.update(cx, |list, cx| {
                    list.span = span;
                    cx.notify();
                })
                .ok();
            });
        let names = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];
        let days = (0..names.len()).map(|day| {
            let this = cx.entity().downgrade();
            GridCell::new(format!("{id}-day-{day}"), names[day], self.days[day])
                .tied(self.days.get(day + 1).copied().unwrap_or(false))
                .on_click(move |_, cx| {
                    this.update(cx, |list, cx| {
                        list.days[day] = !list.days[day];
                        cx.notify();
                    })
                    .ok();
                })
        });
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(section_label("A short list, in place", cx))
            .child(strip)
            .child(div().flex().child(add))
            .child(Field::new(
                format!("{id}-walkers-field"),
                "Walkers",
                walkers,
            ))
            .child(Field::new(
                format!("{id}-span-field"),
                "How long",
                div().flex().child(span),
            ))
            .child(Field::new(
                format!("{id}-days-field"),
                "Days",
                div().flex().gap(CELL_GAP).children(days),
            ))
            .child(self.toasts.clone())
    }
}
