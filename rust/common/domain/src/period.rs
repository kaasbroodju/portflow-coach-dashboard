//! The period in which evaluations count (spec 001, F22; spec 083).

use jiff::civil::{Date, date};

use crate::{Settings, StoreError};

const START: &str = "semester_start";
const END: &str = "semester_end";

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

/// "7-10-2026"
pub fn date_text(day: Date) -> String {
    day.strftime("%-d-%-m-%Y").to_string()
}

const MONTHS: [&str; 12] = [
    "januari",
    "februari",
    "maart",
    "april",
    "mei",
    "juni",
    "juli",
    "augustus",
    "september",
    "oktober",
    "november",
    "december",
];

/// "7 oktober 2026"
fn long_date(day: Date) -> String {
    let month = MONTHS[usize::from(day.month().unsigned_abs()) - 1];
    format!("{} {month} {}", day.day(), day.year())
}

/// A date as people type it: "1-9-2026" or "01-09-2026".
pub(crate) fn typed_day(text: &str) -> Option<Date> {
    let text = text.trim();
    let day = Date::strptime("%d-%m-%Y", text);
    day.or_else(|_| text.parse()).ok()
}

impl Period {
    /// What the user saved. None as long as they did not: then the running semester counts.
    pub fn saved(settings: &(impl Settings + ?Sized)) -> Option<Self> {
        let saved = |key| settings.setting(key)?.parse().ok();
        Some(Self {
            start: saved(START)?,
            end: saved(END)?,
        })
    }

    pub fn save(self, settings: &(impl Settings + ?Sized)) -> Result<(), StoreError> {
        settings.set_setting(START, &self.start.to_string())?;
        settings.set_setting(END, &self.end.to_string())
    }

    /// From two dates that the user typed. The error is for them to read.
    pub fn from_text(start: &str, end: &str) -> Result<Self, &'static str> {
        let (Some(start), Some(end)) = (typed_day(start), typed_day(end)) else {
            return Err("Vul een geldige begin- en einddatum in, bijvoorbeeld 1-9-2026.");
        };
        if start > end {
            return Err("De begindatum ligt na de einddatum. Pas een van de twee aan.");
        }
        Ok(Self { start, end })
    }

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

    /// "1 september 2026 – 31 januari 2027"
    pub fn text(self) -> String {
        format!("{} – {}", long_date(self.start), long_date(self.end))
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
    fn shown_to_the_user() {
        assert_eq!(PERIOD.text(), "1 september 2026 – 31 januari 2027");
        assert_eq!(date_text(date(2026, 10, 7)), "7-10-2026");
    }

    #[test]
    fn typed_by_the_user() {
        let period = Period::from_text(" 01-09-2026", "31-01-2027 ");
        assert_eq!(period, Ok(PERIOD));
        assert_eq!(Period::from_text("2026-09-01", "2027-01-31"), Ok(PERIOD));
        assert!(Period::from_text("2027-02-01", "2026-09-01").is_err());
        assert_eq!(Period::from_text("1-9-2026", "31-1-2027"), period);
        assert!(Period::from_text("31-02-2026", "2026-09-01").is_err());
        assert!(Period::from_text("", "").is_err());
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
