//! The inks of code's tokens come from the palette, in every theme and both shades.

mod common;

use common::init_as;
use gpui_design_system::color::{TEXT_CONTRAST, contrast, hex};
use gpui_design_system::syntax::{Syntax, syntax};
use gpui_design_system::theme::{Shade, palette};
use gpui_design_system::{Identity, Palette, Theme};
use gpui_kit::TestAppContext;

#[test]
fn every_ink_of_code_reads_on_a_code_block_in_both_shades() {
    for shade in [Shade::Dark, Shade::Light] {
        let p = Palette::own(shade);
        let s = Syntax::of(&p);
        let inks = [
            ("keyword", s.keyword),
            ("string", s.string),
            ("comment", s.comment),
            ("type", s.type_),
            ("number", s.number),
            ("function", s.function),
            ("constant", s.constant),
            ("punctuation", s.punctuation),
            ("inserted", s.inserted),
            ("deleted", s.deleted),
        ];
        for (name, ink) in inks {
            for (surface, fill) in [("card", p.card), ("card2", p.card2)] {
                let ratio = contrast(ink, fill);
                assert!(
                    ratio >= TEXT_CONTRAST,
                    "{shade:?}: {name} on {surface}: {ratio:.2}"
                );
            }
        }
    }
}

#[test]
fn the_kinds_a_reader_tells_apart_have_inks_of_their_own() {
    for shade in [Shade::Dark, Shade::Light] {
        let s = Syntax::of(&Palette::own(shade));
        let kinds = [
            ("keyword", s.keyword),
            ("string", s.string),
            ("comment", s.comment),
            ("type", s.type_),
            ("number", s.number),
            ("function", s.function),
        ];
        for (i, (a, ink)) in kinds.iter().enumerate() {
            for (b, other) in &kinds[i + 1..] {
                assert_ne!(ink, other, "{shade:?}: {a} and {b} share an ink");
            }
        }
    }
}

#[test]
fn punctuation_keeps_the_text_ink_and_a_comment_the_faint_one() {
    for shade in [Shade::Dark, Shade::Light] {
        let p = Palette::own(shade);
        let s = Syntax::of(&p);
        assert_eq!(s.punctuation, p.text, "{shade:?}");
        assert_eq!(s.comment, p.faint, "{shade:?}");
    }
}

/// The kit's own look with an invented violet in place of the palette's.
fn plum(shade: Shade) -> Palette {
    let mut palette = Palette::own(shade);
    palette.pend = hex(0xc678dd);
    palette
}

#[gpui_kit::test]
fn code_is_coloured_in_the_palette_in_use(cx: &mut TestAppContext) {
    init_as(
        Identity::new("Notes").themes([Theme::new("plum", "Plum", plum)]),
        cx,
    );
    let (inks, p) = cx.update(|cx| (syntax(cx), palette(cx)));
    assert_eq!(inks, Syntax::of(&p));
    assert_eq!(inks.keyword, hex(0xc678dd));
}
