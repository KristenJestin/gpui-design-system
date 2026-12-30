//! Every icon of the kit and every mark of others on one page, still, at the sizes the kit draws
//! them: the lines (`Icons`), the same icons in two tones (`IconsTwoTones`), and the marks, in the
//! text colour of the shade shown.
//!
//! ```text
//! cargo run --example icons [-- --light]
//! ```

mod shot;

use std::borrow::Cow;

use gpui_design_system::{
    Icon, Icons, IconsTwoTones, Identity, Mark, Type, icon, mark, palette, section_label,
};
use gpui_kit::{
    AppContext as _, AssetSource, Bounds, Context, IntoElement, ParentElement, Render, Result,
    SharedString, Styled, TaskExt as _, Window, WindowBounds, WindowOptions, div, px, size, svg,
};

/// The sizes the components draw an icon at, and a mark at.
const ICON_SIZES: [f32; 3] = [14., 16., 18.];
const MARK_SIZES: [f32; 2] = [16., 22.];

/// The page serves both sets: the two-tone icons under `tones/`, beside the lines.
struct Sheet;

impl AssetSource for Sheet {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match path.strip_prefix("tones/") {
            Some(path) => IconsTwoTones.load(path),
            None => Icons.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Icons.list(path)
    }
}

fn main() {
    let mut light = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--light" => light = true,
            other => panic!("unknown argument {other}"),
        }
    }
    gpui_kit::application().with_assets(Sheet).run(move |cx| {
        gpui_design_system::init(Identity::new("Icons"), cx);
        if light {
            gpui_design_system::appearance::appear(
                gpui_design_system::Appearance {
                    source: gpui_design_system::Source::Theme("own".into()),
                    shade: gpui_design_system::theme::Shade::Light,
                },
                cx,
            );
        }
        let bounds = Bounds::centered(None, size(px(900.), px(800.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, move |window, cx| {
            shot::prepare(window, cx);
            cx.new(|_| Page)
        })
        .detach_and_log_err(cx);
    });
}

struct Page;

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let wrap = || div().flex().flex_wrap().gap(px(12.)).items_center();
        let mut page = div()
            .size_full()
            .bg(p.body)
            .text_color(p.text)
            .ui_text()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(4.));
        page = page.child(section_label("Lines", cx));
        for size in ICON_SIZES {
            page = page.child(
                wrap()
                    .child(
                        div()
                            .w(px(40.))
                            .text_color(p.faint)
                            .child(format!("{size} px")),
                    )
                    .children(Icon::ALL.map(|glyph| icon(glyph).size(px(size)).text_color(p.text))),
            );
        }
        page = page.child(section_label("Two tones", cx));
        for size in ICON_SIZES {
            page = page.child(
                wrap()
                    .child(
                        div()
                            .w(px(40.))
                            .text_color(p.faint)
                            .child(format!("{size} px")),
                    )
                    .children(IconsTwoTones::drawn().map(|path| {
                        svg()
                            .path(format!("tones/{path}"))
                            .size(px(size))
                            .flex_none()
                            .text_color(p.text)
                    })),
            );
        }
        page = page.child(section_label("Marks", cx));
        for size in MARK_SIZES {
            page = page.child(
                wrap()
                    .child(
                        div()
                            .w(px(40.))
                            .text_color(p.faint)
                            .child(format!("{size} px")),
                    )
                    .children(Mark::ALL.map(|one| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .children(mark(one.id, px(size)).map(|svg| svg.text_color(p.text)))
                            .child(div().text_color(p.mute).child(one.name))
                    })),
            );
        }
        page
    }
}
