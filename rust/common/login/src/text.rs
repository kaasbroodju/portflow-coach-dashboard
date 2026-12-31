//! Times and names as the connection shows them.

use jiff::Timestamp;
use jiff::tz::TimeZone;

const MONTHS: [&str; 12] = [
    "jan", "feb", "mrt", "apr", "mei", "jun", "jul", "aug", "sep", "okt", "nov", "dec",
];

/// "16:59" today, otherwise "10 nov 16:59".
pub fn local_time(moment: Timestamp, now: Timestamp, zone: &TimeZone) -> String {
    let (local, today) = (
        moment.to_zoned_datetime(zone.clone()),
        now.to_zoned_datetime(zone.clone()),
    );
    let time = format!("{:02}:{:02}", local.hour(), local.minute());
    if local.date() == today.date() {
        return time;
    }
    let month = MONTHS[usize::from(local.month().unsigned_abs()) - 1];
    format!("{} {month} {time}", local.day())
}

/// "nog 3 u 12 min"
pub fn remaining(until: Timestamp, now: Timestamp) -> String {
    let minutes = until.duration_since(now).as_secs().max(0) / 60;
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("nog {minutes} min"),
        (hours, minutes) => format!("nog {hours} u {minutes} min"),
    }
}

/// "Anna van der Berg" becomes "AB": the first and the last name, without "van der".
pub fn initials(name: &str) -> String {
    const SKIP: [&str; 8] = ["van", "de", "der", "den", "ten", "ter", "te", "het"];
    let parts = name.split(|c: char| c == '-' || c.is_whitespace());
    let letters: Vec<char> = parts
        .filter(|part| !SKIP.contains(&part.to_lowercase().as_str()))
        .filter_map(|part| part.chars().next())
        .filter(|letter| letter.is_alphabetic())
        .collect();
    let last = letters.iter().skip(1).last();
    letters
        .first()
        .into_iter()
        .chain(last)
        .flat_map(|letter| letter.to_uppercase())
        .collect()
}

#[cfg(test)]
mod tests {
    use jiff::ToSpan;

    use super::*;

    #[test]
    fn names_and_times() {
        let now: Timestamp = "2026-11-09T12:00:00Z".parse().unwrap();
        let zone = TimeZone::get("Europe/Amsterdam").unwrap();
        assert_eq!(initials("Anna van der Berg"), "AB");
        assert_eq!(initials("Anna"), "A");
        assert_eq!(initials(""), "");
        assert_eq!(
            remaining(now + 3.hours().minutes(12), now),
            "nog 3 u 12 min"
        );
        assert_eq!(remaining(now + 5.minutes(), now), "nog 5 min");
        assert_eq!(remaining(now - 5.minutes(), now), "nog 0 min");
        assert_eq!(local_time(now, now, &zone), "13:00");
        assert_eq!(local_time(now + 48.hours(), now, &zone), "11 nov 13:00");
    }
}
