//! An application's own look, whole and invented: its colours in both shades, its radii, the scale of its texts,
//! its steps, its shadows, its motion, its heights, its focus ring and what its controls take. The gallery draws it with
//! `--own`, and `tests/own_look.rs` holds it.

use std::time::Duration;

use gpui_design_system::color::{hex, mix, over};
use gpui_design_system::look::Role;
use gpui_design_system::motion::Curve;
use gpui_design_system::theme::Shade;
use gpui_design_system::{
    Afloat, Dialogs, Durations, Heights, Look, Paints, Palette, Radii, Sizes, SoftShadow, TextStep,
    TextStyle, Tokens,
};
use gpui_kit::{px, rgba};

/// Its colours, invented: blue surfaces and a lime primary that is also what waits for the user. By
/// day the lime is a fill only, and its words are the text's.
pub fn palette(shade: Shade) -> Palette {
    let light = shade == Shade::Light;
    let pick = |dark: u32, day: u32| hex(if light { day } else { dark });
    let (ground, sheet) = (pick(0x0c1420, 0xe6edf6), pick(0x111b2a, 0xfafcff));
    let (raised, raised2) = (pick(0x18253a, 0xf0f5fb), pick(0x22324b, 0xdfe8f3));
    let line = pick(0x2c3f5e, 0xc6d4e6);
    let (text, mute) = (pick(0xe8f0fa, 0x10203a), pick(0xb4c3d8, 0x3d4f6b));
    let (acc, on_acc) = (hex(0xb8e04a), hex(0x1c2600));
    let (run, ok, fail) = (
        pick(0x8ab4ff, 0x1f49a8),
        pick(0x6fd6a0, 0x0f5f38),
        pick(0xff9a94, 0x9c1f2b),
    );
    let shade_of = rgba(if light { 0x10203a33 } else { 0x02060c99 });
    let ink = light.then_some(text);
    // What it does not name is mixed from the others, or stays the kit's.
    let own = Palette::own(shade);
    let wash = |colour| over(colour, 0.12, sheet);
    Palette {
        body: ground,
        rail: ground,
        side: ground,
        bg: sheet,
        card: raised,
        shell: raised,
        field: raised,
        card2: raised2,
        line,
        line2: line,
        field_line: line,
        focus_line: mix(raised, text, 0.4),
        focus_ring: raised2,
        hover: pick(0x15202f, 0xe9eff8),
        sel: pick(0x2a3d5c, 0xd3dfee),
        text,
        mute,
        faint: pick(0x8fa1ba, 0x53647f),
        faint_over: Some(mute),
        acc,
        on_acc,
        acc_ink: ink,
        wait: acc,
        on_wait: on_acc,
        wait_ink: ink,
        wait_bg: pick(0x1d2a22, 0xeef6df),
        wait_line: pick(0x47582a, 0xcfe39a),
        focus: Some(pick(0x7d9a2f, 0xd3ec94)),
        run,
        run_bg: wash(run),
        ok,
        ok_bg: wash(ok),
        add: wash(ok),
        fail,
        fail_bg: wash(fail),
        del: wash(fail),
        on_fail: sheet,
        fail_line: over(fail, 0.3, raised),
        pend_bg: wash(own.pend),
        away_bg: wash(own.away),
        scrim: shade_of.into(),
        shadow: shade_of.into(),
        ..own
    }
}

pub fn look() -> Look {
    Look {
        sizes: Sizes {
            button: px(36.),
            button_padding: px(16.),
            icon_button: px(34.),
            field: px(40.),
            ..Sizes::default()
        },
        ..Look::default()
    }
}

pub fn tokens() -> Tokens {
    let below = |y: f32, blur: f32| SoftShadow::new(px(y), px(blur));
    let texts = [
        (TextStep::Title, 26., 34., 700.),
        (TextStep::Large, 32., 40., 700.),
        (TextStep::Heading, 17., 24., 700.),
        (TextStep::Reading, 16., 26., 400.),
        (TextStep::Interface, 15., 22., 400.),
        (TextStep::Detail, 14., 20., 400.),
        (TextStep::Code, 14., 22., 400.),
        (TextStep::Small, 12.5, 16., 500.),
    ];
    let ms = Duration::from_millis;
    texts
        .into_iter()
        .fold(Tokens::new(), |tokens, (step, size, line, weight)| {
            tokens.text(step, TextStyle::new(size, line, weight))
        })
        .label_weight(600.)
        .radii(Radii {
            small: px(4.),
            control: px(12.),
            card: px(20.),
            dialog: px(24.),
        })
        .steps([3., 6., 10., 14., 18., 24., 36.].map(px))
        .shadow(Afloat::Tooltip, below(3., 10.))
        .shadow(Afloat::Menu, below(20., 48.))
        .shadow(Afloat::Action, below(4., 12.))
        .shadow(Afloat::Toast, below(18., 40.))
        .shadow(Afloat::Dialog, below(36., 90.))
        .durations(Durations {
            hover: ms(200),
            panel: ms(360),
            ..Durations::default()
        })
        .curve(Curve::Bezier(0.16, 1., 0.3, 1.))
        .small_curve(Curve::Bezier(0.34, 1.56, 0.64, 1.))
        .heights(Heights {
            select: Some(px(38.)),
            row: Some(px(38.)),
            setting: Some(px(60.)),
            header: Some(px(72.)),
            switch: Some(px(24.)),
        })
        .ring(px(3.))
        .icon(px(20.))
        .apart(px(3.))
        .plain_headings()
        .paints(Paints {
            secondary: Some(Role::Card2),
            hover_over: Some(Role::Sel),
            field_over: Some(Role::Card2),
            segment: Some(Role::Sel),
            entry: Some(Role::Text),
            card_line: Some(Role::Line2),
            dialog: Some(Role::Bg),
        })
        .dialogs(Dialogs {
            title: Some(TextStep::Title),
            side: Some(px(36.)),
            width: Some(px(600.)),
            foot_line: true,
        })
}
