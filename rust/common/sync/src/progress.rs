//! How far a round is (spec 047, F6).

/// What happened in a round.
#[derive(Clone, Copy, Debug)]
pub enum Step {
    /// The number of students in the round is known.
    Start(usize),
    /// Portflow told whether a student has something new.
    Checked { is_unchanged: bool },
    /// A student with something new was fetched, or that failed.
    Fetched,
}

/// Checking everyone is the first half, and fetching everyone the second. A student without
/// anything new does not have to be fetched, so that part is done right after the check.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    students: usize,
    checked: usize,
    unchanged: usize,
    fetched: usize,
}

impl Progress {
    pub fn take(&mut self, step: Step) {
        match step {
            Step::Start(students) => {
                *self = Self {
                    students,
                    ..Self::default()
                };
            }
            Step::Checked { is_unchanged } => {
                self.checked += 1;
                self.unchanged += usize::from(is_unchanged);
            }
            Step::Fetched => self.fetched += 1,
        }
    }

    pub fn percent(self) -> u8 {
        let done = self.checked + self.unchanged + self.fetched;
        let percent = (done * 100).checked_div(self.students * 2);
        percent.map_or(0, |percent| u8::try_from(percent).unwrap_or(100).min(100))
    }

    pub fn fetched(self) -> usize {
        self.fetched
    }

    pub fn text(self) -> String {
        let to_fetch = self.students - self.unchanged.min(self.students);
        if self.students == 0 {
            "Ophalen…".into()
        } else if self.checked < self.students || to_fetch == 0 {
            format!("Controleren… {} van {}", self.checked, self.students)
        } else {
            format!("Ophalen… {} van {to_fetch}", self.fetched)
        }
    }
}
