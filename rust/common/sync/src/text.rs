//! The text next to the button Verversen (specs 005, 041, 047 and 063).

use jiff::Timestamp;
use jiff::tz::TimeZone;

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

/// "Bijgewerkt om 14:32" today, "Bijgewerkt op 8 november, 14:32" before that (spec 005, F8).
pub fn updated(finished: Option<Timestamp>, now: Timestamp, zone: &TimeZone) -> String {
    let Some(finished) = finished else {
        return "Nog niet opgehaald".into();
    };
    let (finished, today) = (zone.to_datetime(finished), zone.to_datetime(now).date());
    let time = format!("{:02}:{:02}", finished.hour(), finished.minute());
    if finished.date() == today {
        return format!("Bijgewerkt om {time}");
    }
    let month = MONTHS[finished.month() as usize - 1];
    format!("Bijgewerkt op {} {month}, {time}", finished.day())
}

/// The short form for the button: "14:32", "gisteren" or "7-11" (spec 087, R9).
pub fn moment(finished: Option<Timestamp>, now: Timestamp, zone: &TimeZone) -> String {
    let Some(finished) = finished else {
        return String::new();
    };
    let (finished, today) = (zone.to_datetime(finished), zone.to_datetime(now).date());
    match (today - finished.date()).get_days() {
        ..=0 => format!("{:02}:{:02}", finished.hour(), finished.minute()),
        1 => "gisteren".into(),
        _ => format!("{}-{}", finished.day(), finished.month()),
    }
}

/// While a round runs (spec 047, F6).
pub fn running(done: usize, total: usize, full: bool) -> String {
    match (total, full) {
        (0, _) => "Ophalen…".into(),
        (1, true) => format!("Ophalen… {done} van 1 student"),
        (_, true) => format!("Ophalen… {done} van {total} studenten"),
        (_, false) => format!("Controleren… {done} van {total}"),
    }
}
