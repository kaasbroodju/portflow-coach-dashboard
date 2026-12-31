//! The period in which evaluations count (spec 001, F22; spec 083).

use jiff::civil::{Date, date};

/// The first and the last day. The start may lie after the end: then nothing counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Period {
    pub start: Date,
    pub end: Date,
}

/// A date as it is stored. A time after it is ignored.
pub(crate) fn day(text: &str) -> Option<Date> {
    text.get(..10)?.parse().ok()
}

impl Period {
    /// The running semester: 1 September - 31 January, or 1 February - 31 August.
    pub fn running_semester(today: Date) -> Self {
        let year = today.year();
        let (start, end) = match today.month() {
            9.. => (date(year, 9, 1), date(year + 1, 1, 31)),
            1 => (date(year - 1, 9, 1), date(year, 1, 31)),
            _ => (date(year, 2, 1), date(year, 8, 31)),
        };
        Self { start, end }
    }

    /// The period of one student: their own start and end date, if they have them (spec 083, F3).
    pub fn of_student(self, start: Option<&str>, end: Option<&str>) -> Self {
        Self {
            start: start.and_then(day).unwrap_or(self.start),
            end: end.and_then(day).unwrap_or(self.end),
        }
    }

    /// An evaluation without a date that can be read counts.
    pub fn contains(self, date: &str) -> bool {
        day(date).is_none_or(|day| self.start <= day && day <= self.end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PERIOD: Period = Period {
        start: date(2026, 9, 1),
        end: date(2027, 1, 31),
    };

    #[test]
    fn the_running_semester() {
        assert_eq!(Period::running_semester(date(2026, 11, 9)), PERIOD);
        assert_eq!(Period::running_semester(date(2027, 1, 15)), PERIOD);
        let spring = Period {
            start: date(2027, 2, 1),
            end: date(2027, 8, 31),
        };
        assert_eq!(Period::running_semester(date(2027, 3, 10)), spring);
    }

    #[test]
    fn own_dates_replace_those_of_the_semester() {
        let (start, end) = (date(2026, 2, 2), date(2026, 11, 30));
        let own = |start, end| PERIOD.of_student(start, end);
        assert_eq!(own(None, None), PERIOD);
        assert_eq!(own(Some(""), None), PERIOD);
        assert_eq!(own(Some("2026-02-02"), None), Period { start, ..PERIOD });
        assert_eq!(own(None, Some("2026-11-30")), Period { end, ..PERIOD });
        assert_eq!(
            own(Some("2026-02-02"), Some("2026-11-30")),
            Period { start, end }
        );
        assert_eq!(own(Some("februari"), Some("31-01-2027")), PERIOD);
    }

    #[test]
    fn what_lies_in_it() {
        assert!(PERIOD.contains("2026-09-01") && PERIOD.contains("2027-01-31T23:59:00Z"));
        assert!(!PERIOD.contains("2026-08-31") && !PERIOD.contains("2027-02-01"));
        assert!(
            PERIOD.contains("")
                && PERIOD.contains("gisteren")
                && PERIOD.contains("één dag geleden")
        );
        assert!(
            !PERIOD
                .of_student(None, Some("2026-08-31"))
                .contains("2026-10-01")
        );
    }
}
