//! The icons of the kit drawn in two tones: [`IconsTwoTones`] serves, under the same paths as
//! [`Icons`], a second tone that is the first one let through at 20 % (a stroke at 45 % at least,
//! so that a line stays a line). GPUI keeps only the transparency of an svg and colours it, so the
//! two tones are one picture whose alpha has two levels, never two pictures over each other.
//!
//! An application chooses its set when it registers its assets (`with_assets(Icons)` for the
//! lines, `with_assets(IconsTwoTones)` for two tones); nothing else changes. What the two-tone
//! set does not draw is served by the lines, so every [`Icon`](crate::Icon) is in both.

use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString};

use crate::icons::Icons;

macro_rules! drawn {
    ($($name:literal),* $(,)?) => {
        /// The files of the set, by their path in the assets.
        const FILES: [(&str, &[u8]); [$($name),*].len()] = [
            $((
                concat!("icons/", $name, ".svg"),
                include_bytes!(concat!("../assets/icons/two-tones/", $name, ".svg")),
            )),*
        ];
    };
}

drawn![
    "app-window",
    "arrow-down",
    "arrow-up",
    "ask",
    "bell",
    "book",
    "bot",
    "box",
    "chart-column",
    "check",
    "chevron-down",
    "chevron-left",
    "chevron-right",
    "chevron-up",
    "circle-alert",
    "clock",
    "copy",
    "database",
    "ellipsis",
    "eye",
    "file",
    "file-text",
    "folder",
    "git-branch",
    "globe",
    "hand",
    "laptop",
    "layers",
    "list",
    "lock",
    "lock-open",
    "mail",
    "message-square",
    "monitor",
    "panel-right-open",
    "paperclip",
    "play",
    "plug",
    "plus",
    "search",
    "server",
    "settings",
    "sliders-horizontal",
    "smartphone",
    "sparkles",
    "stop",
    "tablet",
    "tag",
    "terminal",
    "trash",
    "trash-2",
    "triangle-alert",
    "undo-2",
    "x",
    "zap",
];

/// The icons of the kit in two tones where they are drawn so, and as lines for the others.
#[derive(Clone, Copy, Debug, Default)]
pub struct IconsTwoTones;

impl IconsTwoTones {
    /// The paths of the files drawn in two tones.
    pub fn drawn() -> impl Iterator<Item = &'static str> {
        FILES.iter().map(|(path, _)| *path)
    }
}

impl AssetSource for IconsTwoTones {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match FILES.iter().find(|(file, _)| *file == path) {
            Some((_, bytes)) => Ok(Some(Cow::Borrowed(*bytes))),
            None => Icons.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut listed = Icons.list(path)?;
        for (file, _) in FILES.iter().filter(|(file, _)| file.starts_with(path)) {
            let file = SharedString::from(*file);
            if !listed.contains(&file) {
                listed.push(file);
            }
        }
        Ok(listed)
    }
}
