//! "Mijn werkvoorraad": the requests to the user that came in, were assessed and are open
//! (spec 057).

#[cfg(test)]
mod tests;

use jiff::ToSpan;
use jiff::civil::Date;
use jiff::tz::TimeZone;

use crate::charts::week_text;
use crate::period::day;
use crate::progress::mondays;
use crate::{Period, local_day, normalize_name};

/// A request to the user, as it is stored, with everything that others wrote in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RequestHistory {
    pub created_at: String,
    /// The day of the self-evaluation: before that, it could not be assessed (spec 091, F5).
    pub handed_in: Option<String>,
    /// As Portflow gives it, such as "not_started" or "denied".
    pub status: String,
    /// The date and the assessor of every assessment.
    pub assessments: Vec<(String, String)>,
    /// The date and the author of every general comment, without those of the student.
    pub comments: Vec<(String, String)>,
}

/// A request that counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkItem {
    pub submitted: Date,
    /// None as long as it waits for the user.
    pub assessed: Option<Date>,
}

impl RequestHistory {
    /// None when it is not known when it came in, or when it is finished without a known day:
    /// such a request was never open and never assessed (spec 057, F2).
    pub fn work(&self, user: Option<&str>, zone: &TimeZone) -> Option<WorkItem> {
        let submitted = local_day(&self.created_at, zone)?;
        let assessed = match &*self.status {
            "not_started" | "in_progress" => None,
            "denied" => return None,
            _ => Some(self.assessed_on(user, zone)?),
        };
        // The student can change it later.
        let handed_in = self.handed_in.as_deref().and_then(day);
        let ready = handed_in.map_or(submitted, |handed_in| handed_in.max(submitted));
        Some(WorkItem {
            submitted: assessed.map_or(ready, |assessed| ready.min(assessed).max(submitted)),
            assessed,
        })
    }

    /// What the user did counts first, then what anyone did.
    pub fn assessed_on(&self, user: Option<&str>, zone: &TimeZone) -> Option<Date> {
        let user = user.map(normalize_name);
        let last = |texts: &[(String, String)], day: &dyn Fn(&str) -> Option<Date>| {
            let is_own = |name: &str| user.as_ref() == Some(&normalize_name(name));
            let own = texts.iter().filter(|(_, name)| is_own(name));
            let own = own.filter_map(|(date, _)| day(date)).max();
            own.or_else(|| texts.iter().filter_map(|(date, _)| day(date)).max())
        };
        last(&self.assessments, &day)
            .or_else(|| last(&self.comments, &|date| local_day(date, zone)))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkWeek {
    pub number: usize,
    pub monday: Date,
    pub came_in: usize,
    pub assessed: usize,
    /// At the end of the week, or today. None in the future.
    pub open: Option<usize>,
}

impl WorkWeek {
    /// "W4, 21/9 – 27/9: 3 binnen, 0 nagekeken, 3 open"
    pub fn text(&self) -> String {
        let open = self.open.map(|open| format!(", {open} open"));
        format!(
            "{}: {} binnen, {} nagekeken{}",
            week_text(self.number, self.monday),
            self.came_in,
            self.assessed,
            open.unwrap_or_default()
        )
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Workload {
    pub weeks: Vec<WorkWeek>,
    /// Per day from the start of the period up to today.
    pub open: Vec<(Date, usize)>,
}

impl Workload {
    pub fn new(items: &[WorkItem], period: Period, today: Date) -> Self {
        let open_on = |day: Date| {
            let is_open = |item: &&WorkItem| {
                item.submitted <= day && item.assessed.is_none_or(|assessed| assessed > day)
            };
            items.iter().filter(is_open).count()
        };
        let weeks = mondays(period).into_iter().enumerate();
        let weeks = weeks.map(|(place, monday)| {
            let sunday = monday.saturating_add(6.days());
            let is_in = |day: Date| {
                monday <= day && day <= sunday && period.start <= day && day <= period.end
            };
            let assessed = items.iter().filter_map(|item| item.assessed);
            WorkWeek {
                number: place + 1,
                monday,
                came_in: items.iter().filter(|item| is_in(item.submitted)).count(),
                assessed: assessed.filter(|day| is_in(*day)).count(),
                open: (monday <= today).then(|| open_on(sunday.min(today))),
            }
        });
        let days = period.start.series(1.day());
        let days = days.take_while(|day| *day <= period.end.min(today));
        Self {
            weeks: weeks.collect(),
            open: days.map(|day| (day, open_on(day))).collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        let is_quiet = |week: &WorkWeek| week.came_in == 0 && week.assessed == 0;
        self.weeks.iter().all(is_quiet) && self.open.iter().all(|(_, count)| *count == 0)
    }

    /// The highest value above the line, and the highest below it.
    pub fn highest(&self) -> (usize, usize) {
        let came_in = self.weeks.iter().map(|week| week.came_in);
        let open = self.open.iter().map(|(_, count)| *count);
        let assessed = self.weeks.iter().map(|week| week.assessed);
        (
            came_in.chain(open).max().unwrap_or_default(),
            assessed.max().unwrap_or_default(),
        )
    }
}
