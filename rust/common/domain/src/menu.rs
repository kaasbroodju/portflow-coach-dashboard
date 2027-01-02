//! The menu: whether it is folded, and where "Instellingen" is (specs 061 and 069).

use crate::{Settings, StoreError};

const COLLAPSED: &str = "sidebar_collapsed";
const PLACE: &str = "settings_menu_place";
const AGENT: &str = "uses_agent";

/// Where the menu item "Instellingen" is. It is always somewhere.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsItem {
    Sidebar,
    #[default]
    UserMenu,
    Both,
}

impl SettingsItem {
    pub const ALL: [Self; 3] = [Self::Sidebar, Self::UserMenu, Self::Both];

    fn key(self) -> &'static str {
        match self {
            Self::Sidebar => "links",
            Self::UserMenu => "rechtsboven",
            Self::Both => "allebei",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Sidebar => "in de linker navigatiekolom",
            Self::UserMenu => "in het gebruikersmenu rechtsboven",
            Self::Both => "allebei",
        }
    }

    pub fn load(store: &(impl Settings + ?Sized)) -> Self {
        let stored = store.setting(PLACE);
        let mut all = Self::ALL.into_iter();
        let found = all.find(|place| stored.as_deref() == Some(place.key()));
        found.unwrap_or_default()
    }

    pub fn save(self, store: &(impl Settings + ?Sized)) -> Result<(), StoreError> {
        store.set_setting(PLACE, self.key())
    }

    pub fn is_in_sidebar(self) -> bool {
        self != Self::UserMenu
    }

    pub fn is_in_user_menu(self) -> bool {
        self != Self::Sidebar
    }
}

/// Whether the page "Agent" is in the menu; off until the user turns it on (spec 088, F1).
pub fn uses_agent(store: &(impl Settings + ?Sized)) -> bool {
    store.setting(AGENT).as_deref() == Some("1")
}

pub fn use_agent(store: &(impl Settings + ?Sized), is_on: bool) -> Result<(), StoreError> {
    store.set_setting(AGENT, if is_on { "1" } else { "0" })
}

pub fn is_sidebar_collapsed(store: &(impl Settings + ?Sized)) -> bool {
    store.setting(COLLAPSED).as_deref() == Some("1")
}

pub fn collapse_sidebar(
    store: &(impl Settings + ?Sized),
    collapsed: bool,
) -> Result<(), StoreError> {
    store.set_setting(COLLAPSED, if collapsed { "1" } else { "0" })
}
