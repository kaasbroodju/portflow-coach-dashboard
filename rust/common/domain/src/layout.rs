//! Which parts the overview and the page with evaluations show, and in which order
//! (specs 065, 066, 068 and 082).

use crate::{Direction, OverviewStore, StoreError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaidOutPage {
    Overview,
    Evaluations,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PagePart {
    CompactTable,
    DetailedTable,
    /// A dot per evaluation. Only on the overview.
    Swarm,
    WeekChart,
    /// These are only on the page with evaluations.
    Workload,
    ToReview,
    WithColleague,
}

impl PagePart {
    /// In the settings.
    pub fn label(self) -> &'static str {
        match self {
            Self::CompactTable => "Voortgang (compacte tabel met voortgang per student)",
            Self::DetailedTable => {
                "Voortgang (gedetailleerde tabel met voortgang per student, filters en groepering)"
            }
            Self::Swarm => "Evaluaties per dag (beeswarm)",
            Self::WeekChart => "Evaluaties per week",
            Self::Workload => "Werkvoorraad",
            Self::ToReview => "Te beoordelen door mij",
            Self::WithColleague => "Te beoordelen door collega",
        }
    }

    fn short_label(self) -> &'static str {
        match self {
            Self::CompactTable => "compacte tabel",
            Self::DetailedTable => "gedetailleerde tabel",
            Self::Swarm => "evaluaties per dag",
            Self::WeekChart => "evaluaties per week",
            Self::Workload => "werkvoorraad",
            Self::ToReview => "te beoordelen door mij",
            Self::WithColleague => "te beoordelen door collega",
        }
    }
}

impl LaidOutPage {
    /// In the standard order.
    fn parts(self) -> &'static [PagePart] {
        match self {
            Self::Overview => &[
                PagePart::CompactTable,
                PagePart::DetailedTable,
                PagePart::Swarm,
                PagePart::WeekChart,
            ],
            Self::Evaluations => &[
                // What waits for the user comes first (spec 087).
                PagePart::ToReview,
                PagePart::CompactTable,
                PagePart::DetailedTable,
                PagePart::WeekChart,
                PagePart::Workload,
                PagePart::WithColleague,
            ],
        }
    }

    fn is_standard(self, part: PagePart) -> bool {
        match self {
            Self::Overview => matches!(part, PagePart::DetailedTable | PagePart::WeekChart),
            Self::Evaluations => matches!(
                part,
                PagePart::WeekChart | PagePart::Workload | PagePart::ToReview
            ),
        }
    }

    /// As it is stored.
    fn key(self, part: PagePart) -> &'static str {
        match part {
            PagePart::CompactTable if self == Self::Overview => "compact",
            PagePart::CompactTable => "progress",
            PagePart::DetailedTable if self == Self::Overview => "table",
            PagePart::DetailedTable => "progress_detailed",
            PagePart::Swarm => "swarm",
            PagePart::WeekChart => "week_chart",
            PagePart::Workload => "workload",
            PagePart::ToReview => "to_review",
            PagePart::WithColleague => "colleague",
        }
    }

    /// The parts that are on. The order is stored apart, as the Python app did.
    fn shown_setting(self) -> &'static str {
        match self {
            Self::Overview => "overview_parts",
            Self::Evaluations => "evaluations_parts",
        }
    }

    fn order_setting(self) -> &'static str {
        match self {
            Self::Overview => "overview_parts_order",
            Self::Evaluations => "evaluations_parts_order",
        }
    }
}

/// The choice of the user for one page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageLayout {
    page: LaidOutPage,
    /// Every part in the order of the user, and whether it is on.
    parts: Vec<(PagePart, bool)>,
}

impl PageLayout {
    pub fn load(store: &(impl OverviewStore + ?Sized), page: LaidOutPage) -> Self {
        let shown = store.saved_list(page.shown_setting());
        let is_on = |part| match &shown {
            Some(shown) => shown.iter().any(|key| key == page.key(part)),
            None => page.is_standard(part),
        };
        let order = store.saved_list(page.order_setting()).unwrap_or_default();
        // A part without a place comes last.
        let place = |part: &PagePart| order.iter().position(|key| key == page.key(*part));
        let mut parts = page.parts().to_vec();
        parts.sort_by_key(|part| place(part).unwrap_or(usize::MAX));
        let parts = parts.into_iter();
        Self {
            page,
            parts: parts.map(|part| (part, is_on(part))).collect(),
        }
    }

    pub fn save(&self, store: &(impl OverviewStore + ?Sized)) -> Result<(), StoreError> {
        let key = |part| self.page.key(part);
        let shown: Vec<&str> = self.shown().into_iter().map(key).collect();
        let order: Vec<&str> = self.parts.iter().map(|(part, _)| key(*part)).collect();
        store.save_list(self.page.shown_setting(), &shown)?;
        store.save_list(self.page.order_setting(), &order)
    }

    pub fn parts(&self) -> &[(PagePart, bool)] {
        &self.parts
    }

    /// The parts that are on, in the order of the user.
    pub fn shown(&self) -> Vec<PagePart> {
        let shown = self.parts.iter().filter(|(_, is_on)| *is_on);
        shown.map(|(part, _)| *part).collect()
    }

    pub fn has(&self, part: PagePart) -> bool {
        self.parts.contains(&(part, true))
    }

    pub fn toggle(&mut self, part: PagePart) {
        for (known, is_on) in &mut self.parts {
            *is_on ^= *known == part;
        }
    }

    pub fn move_part(&mut self, part: PagePart, direction: Direction) {
        let place = self.parts.iter().position(|(known, _)| *known == part);
        move_one(&mut self.parts, place, direction);
    }

    /// The choice "wie" is on the page with evaluations as long as a part uses it (spec 065, F4).
    pub fn uses_who(&self) -> bool {
        [
            PagePart::CompactTable,
            PagePart::DetailedTable,
            PagePart::WeekChart,
            PagePart::WithColleague,
        ]
        .into_iter()
        .any(|part| self.has(part))
    }

    /// The filters are in the detailed table, or above everything (spec 082, F6).
    pub fn has_filters_in_table(&self) -> bool {
        self.shown().first() == Some(&PagePart::DetailedTable) && !self.has(PagePart::CompactTable)
    }

    /// Next to the title of the folded section in the settings.
    pub fn summary(&self) -> String {
        let shown: Vec<&str> = self
            .shown()
            .into_iter()
            .map(PagePart::short_label)
            .collect();
        let text = shown.join(", ");
        let mut letters = text.chars();
        match (letters.next(), self.page) {
            (Some(first), _) => first.to_uppercase().chain(letters).collect(),
            (None, LaidOutPage::Overview) => "Niets op Overzicht".into(),
            (None, LaidOutPage::Evaluations) => "Niets op Evaluaties".into(),
        }
    }
}

/// Moves an item one place, if there is one in that direction.
pub(crate) fn move_one<T>(items: &mut [T], place: Option<usize>, direction: Direction) {
    let other = place.and_then(|place| match direction {
        Direction::Up => place.checked_sub(1),
        Direction::Down => Some(place + 1).filter(|other| *other < items.len()),
    });
    if let (Some(place), Some(other)) = (place, other) {
        items.swap(place, other);
    }
}
