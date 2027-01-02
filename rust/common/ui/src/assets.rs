//! The icons and the font that come with the program.

use std::borrow::Cow;

use gpui::prelude::*;
use gpui::{App, AssetSource, Pixels, Result, SharedString, Svg, svg};

use crate::theme;

pub const FONT: &str = "DM Sans";
/// For the wordmark, from the computer itself.
const MONOSPACE: [&str; 7] = [
    "SF Mono",
    "Menlo",
    "Consolas",
    "DejaVu Sans Mono",
    "Liberation Mono",
    "Noto Sans Mono",
    "Ubuntu Mono",
];

/// The first one that this computer has, or else the font of the other texts.
pub fn monospace(cx: &App) -> &'static str {
    let installed = cx.text_system().all_font_names();
    let mut fonts = MONOSPACE.into_iter();
    fonts
        .find(|font| installed.iter().any(|name| name == font))
        .unwrap_or(FONT)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Calendar,
    Clipboard,
    Sankey,
    ChevronsRight,
    ChevronsLeft,
    Power,
    User,
    Coach,
    Diamond,
    DiamondOpen,
    ChevronRight,
    ChevronDown,
    Eye,
    EyeOff,
    Flag,
    Folder,
    Grid,
    Guild,
    Home,
    Columns,
    List,
    Message,
    Pencil,
    Refresh,
    Robot,
    Search,
    Sliders,
    UserPlus,
    Users,
}

impl Icon {
    const ALL: [Self; 29] = [
        Self::ChevronRight,
        Self::ChevronDown,
        Self::Diamond,
        Self::DiamondOpen,
        Self::Clipboard,
        Self::Sankey,
        Self::ChevronsRight,
        Self::ChevronsLeft,
        Self::Power,
        Self::User,
        Self::Columns,
        Self::List,
        Self::Message,
        Self::Pencil,
        Self::UserPlus,
        Self::Users,
        Self::Coach,
        Self::Guild,
        Self::Calendar,
        Self::Eye,
        Self::EyeOff,
        Self::Flag,
        Self::Folder,
        Self::Grid,
        Self::Home,
        Self::Refresh,
        Self::Robot,
        Self::Search,
        Self::Sliders,
    ];

    fn path(self) -> &'static str {
        match self {
            Self::Calendar => "icons/calendar.svg",
            Self::Clipboard => "icons/clipboard.svg",
            Self::Sankey => "icons/sankey.svg",
            Self::ChevronRight => "icons/chevron-right.svg",
            Self::ChevronDown => "icons/chevron-down.svg",
            Self::ChevronsRight => "icons/chevrons-right.svg",
            Self::ChevronsLeft => "icons/chevrons-left.svg",
            Self::Power => "icons/power.svg",
            Self::User => "icons/user.svg",
            Self::Message => "icons/message.svg",
            Self::Coach => "icons/coach.svg",
            Self::Diamond => "icons/diamond.svg",
            Self::DiamondOpen => "icons/diamond-open.svg",
            Self::Columns => "icons/columns.svg",
            Self::List => "icons/list.svg",
            Self::Pencil => "icons/pencil.svg",
            Self::UserPlus => "icons/user-plus.svg",
            Self::Users => "icons/users.svg",
            Self::Guild => "icons/guild.svg",
            Self::Eye => "icons/eye.svg",
            Self::EyeOff => "icons/eye-off.svg",
            Self::Flag => "icons/flag.svg",
            Self::Folder => "icons/folder.svg",
            Self::Grid => "icons/grid.svg",
            Self::Home => "icons/home.svg",
            Self::Refresh => "icons/refresh.svg",
            Self::Robot => "icons/robot.svg",
            Self::Search => "icons/search.svg",
            Self::Sliders => "icons/sliders.svg",
        }
    }

    fn drawing(self) -> &'static [u8] {
        match self {
            Self::Calendar => include_bytes!("../assets/icons/calendar.svg"),
            Self::Clipboard => include_bytes!("../assets/icons/clipboard.svg"),
            Self::Sankey => include_bytes!("../assets/icons/sankey.svg"),
            Self::ChevronRight => include_bytes!("../assets/icons/chevron-right.svg"),
            Self::ChevronDown => include_bytes!("../assets/icons/chevron-down.svg"),
            Self::ChevronsRight => include_bytes!("../assets/icons/chevrons-right.svg"),
            Self::ChevronsLeft => include_bytes!("../assets/icons/chevrons-left.svg"),
            Self::Power => include_bytes!("../assets/icons/power.svg"),
            Self::User => include_bytes!("../assets/icons/user.svg"),
            Self::Message => include_bytes!("../assets/icons/message.svg"),
            Self::Coach => include_bytes!("../assets/icons/coach.svg"),
            Self::Diamond => include_bytes!("../assets/icons/diamond.svg"),
            Self::DiamondOpen => include_bytes!("../assets/icons/diamond-open.svg"),
            Self::Columns => include_bytes!("../assets/icons/columns.svg"),
            Self::List => include_bytes!("../assets/icons/list.svg"),
            Self::Pencil => include_bytes!("../assets/icons/pencil.svg"),
            Self::UserPlus => include_bytes!("../assets/icons/user-plus.svg"),
            Self::Users => include_bytes!("../assets/icons/users.svg"),
            Self::Guild => include_bytes!("../assets/icons/guild.svg"),
            Self::Eye => include_bytes!("../assets/icons/eye.svg"),
            Self::EyeOff => include_bytes!("../assets/icons/eye-off.svg"),
            Self::Flag => include_bytes!("../assets/icons/flag.svg"),
            Self::Folder => include_bytes!("../assets/icons/folder.svg"),
            Self::Grid => include_bytes!("../assets/icons/grid.svg"),
            Self::Home => include_bytes!("../assets/icons/home.svg"),
            Self::Refresh => include_bytes!("../assets/icons/refresh.svg"),
            Self::Robot => include_bytes!("../assets/icons/robot.svg"),
            Self::Search => include_bytes!("../assets/icons/search.svg"),
            Self::Sliders => include_bytes!("../assets/icons/sliders.svg"),
        }
    }
}

/// An icon has the colour of `text_color`, which has to be set on the icon itself.
pub fn icon(icon: Icon, size: Pixels) -> Svg {
    svg().path(icon.path()).flex_none().size(size)
}

/// In front of or behind a part that folds.
pub fn fold_arrow(is_open: bool) -> Svg {
    let arrow = if is_open {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    icon(arrow, gpui::px(16.)).text_color(theme::text_muted())
}

/// For `Application::with_assets`.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let icon = Icon::ALL.into_iter().find(|icon| icon.path() == path);
        Ok(icon.map(|icon| icon.drawing().into()))
    }

    fn list(&self, folder: &str) -> Result<Vec<SharedString>> {
        let paths = Icon::ALL.into_iter().map(Icon::path);
        Ok(paths
            .filter(|path| path.starts_with(folder))
            .map(Into::into)
            .collect())
    }
}

/// Without them the texts have the font of the computer.
pub(crate) fn load_fonts(cx: &App) {
    let fonts: [&[u8]; 3] = [
        include_bytes!("../assets/fonts/DMSans-Regular.ttf"),
        include_bytes!("../assets/fonts/DMSans-SemiBold.ttf"),
        include_bytes!("../assets/fonts/DMSans-ExtraBold.ttf"),
    ];
    let fonts = fonts.map(Into::into).into();
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        eprintln!("Het lettertype kan niet worden geladen: {error:#}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_there() {
        for icon in Icon::ALL {
            let drawing = Assets.load(icon.path()).unwrap().unwrap();
            assert!(drawing.starts_with(b"<svg"), "{icon:?}");
        }
        assert!(Assets.load("icons/none.svg").unwrap().is_none());
        assert_eq!(Assets.list("icons").unwrap().len(), Icon::ALL.len());
    }
}
