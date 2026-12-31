//! The colours of `docs/design-system.md`.

use gpui::{Rgba, rgb};

pub fn sidebar() -> Rgba {
    rgb(0x223b33)
}

pub fn sidebar_text() -> Rgba {
    rgb(0xc9d6d0)
}

pub fn sidebar_text_strong() -> Rgba {
    rgb(0xffffff)
}

pub fn page() -> Rgba {
    rgb(0xf5f6f2)
}

pub fn card() -> Rgba {
    rgb(0xffffff)
}

pub fn border() -> Rgba {
    rgb(0xe6e8e2)
}

pub fn text() -> Rgba {
    rgb(0x1d2723)
}

pub fn text_muted() -> Rgba {
    rgb(0x6b7570)
}

pub fn accent() -> Rgba {
    rgb(0xc17661)
}

pub fn primary() -> Rgba {
    rgb(0x223b33)
}

pub fn primary_hover() -> Rgba {
    rgb(0x3b584e)
}

pub fn dot_grey() -> Rgba {
    rgb(0xb9bfbb)
}

pub fn dot_blue() -> Rgba {
    rgb(0x5b7fb8)
}

pub fn dot_green() -> Rgba {
    rgb(0x4f9a6c)
}

pub fn dot_orange() -> Rgba {
    rgb(0xd69a3c)
}

/// Behind selected text.
pub fn selection() -> Rgba {
    gpui::rgba(0x5b7fb840)
}
