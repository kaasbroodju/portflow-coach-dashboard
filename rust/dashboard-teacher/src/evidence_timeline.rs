//! The evidence and the feedback of a student over the weeks (spec 034, F2-F5; spec 035, F2, F3).

use domain::{
    EvidenceKind, EvidenceTimeline, Feedback, FeedbackRole, Mark, Period, StudentEvidence, Week,
    date_text, local_day, moment,
};
use gpui::prelude::*;
use gpui::{Context, Div, FontWeight, Rgba, SharedString, Stateful, div, px, relative};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use ui::{Icon, icon, theme, tooltip};

use crate::charts::week_labels;
use crate::evidence_view::Chosen;
use crate::parts::{muted, subheading};
use crate::reading_panel::{Read, Reading};
use crate::student_page::StudentPage;

const LABEL: f32 = 100.;
const ROW: f32 = 22.;

/// Everything that the timeline shows, worked out once.
pub struct ShownEvidence {
    fetched: Option<(String, i64)>,
    timeline: EvidenceTimeline,
    feedback: Feedback,
}

impl ShownEvidence {
    pub fn new(evidence: &StudentEvidence, period: Period) -> Self {
        let zone = TimeZone::system();
        Self {
            timeline: evidence.timeline(&domain::LEF, period, &zone),
            feedback: evidence.feedback(period, &zone),
            fetched: evidence.fetched.clone(),
        }
    }

    /// "Bijgewerkt om 14:32", with the day when that is not today.
    fn status(&self) -> String {
        let zone = TimeZone::system();
        let fetched = self.fetched.as_ref();
        let Some(at) = fetched.and_then(|(at, _)| moment(at)) else {
            return "Nog niet opgehaald".into();
        };
        let time = zone.to_datetime(at).strftime("%H:%M").to_string();
        let today = zone.to_datetime(Timestamp::now()).date();
        match local_day(&at.to_string(), &zone) {
            Some(day) if day != today => format!("Bijgewerkt op {} om {time}", date_text(day)),
            _ => format!("Bijgewerkt om {time}"),
        }
    }
}

fn kind_colour(kind: Option<EvidenceKind>) -> Rgba {
    match kind {
        Some(EvidenceKind::File) => theme::file_mark(),
        Some(EvidenceKind::Text) => theme::text_mark(),
        Some(EvidenceKind::Link) => theme::link_mark(),
        Some(EvidenceKind::Other) => theme::other_mark(),
        None => theme::mixed_mark(),
    }
}

fn role_colour(role: Option<FeedbackRole>) -> Rgba {
    match role {
        Some(FeedbackRole::FellowStudent) => theme::text_mark(),
        Some(FeedbackRole::Coach) => theme::coach_mark(),
        Some(FeedbackRole::GuildMaster) => theme::guild_master_mark(),
        Some(FeedbackRole::Other | FeedbackRole::Student) => theme::other_mark(),
        None => theme::mixed_mark(),
    }
}

fn dot(size: f32, colour: Rgba) -> Div {
    div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(colour)
        .text_color(theme::card())
        .text_size(px(10.))
        .font_weight(FontWeight::SEMIBOLD)
}

fn diamond(size: f32, is_answered: bool) -> Div {
    let shape = if is_answered {
        Icon::Diamond
    } else {
        Icon::DiamondOpen
    };
    let shape = icon(shape, px(size)).text_color(theme::file_mark());
    div()
        .relative()
        .size(px(size))
        .flex_none()
        .child(div().absolute().inset_0().child(shape))
        .text_size(px(9.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(if is_answered {
            theme::card()
        } else {
            theme::file_mark()
        })
}

/// In the middle of its place on the line. A mark of more than one has their number in it.
fn placed<K>(
    row: &str,
    (index, mark): (usize, &Mark<K>),
    shape: impl Fn(f32) -> Div,
    size: (f32, f32),
    asked: Read,
    cx: &Context<StudentPage>,
) -> Stateful<Div> {
    let size = if mark.count > 1 { size.1 } else { size.0 };
    let selector = format!("teken {row} {index}");
    let shape = shape(size).when(mark.count > 1, |shape| {
        shape.child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(mark.count.to_string()),
        )
    });
    div()
        .id(("mark", index))
        .debug_selector(|| selector)
        .absolute()
        .left(relative(mark.place))
        .top(px((ROW - size) / 2.))
        .ml(px(-size / 2.))
        .cursor_pointer()
        .child(shape.relative())
        .tooltip(tooltip(mark.lines.clone()))
        .on_click(cx.listener(move |_, _, _, cx| cx.emit(asked.clone())))
}

fn line(
    title: &'static str,
    explanation: &'static str,
    weeks: usize,
    marks: Vec<Stateful<Div>>,
) -> Stateful<Div> {
    let border = theme::border();
    let grid = (0..weeks).map(|_| div().flex_1().h_full().border_r_1().border_color(border));
    let label = div()
        .id("label")
        .w(px(LABEL))
        .flex_none()
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::text_muted())
        .child(title)
        .when(!explanation.is_empty(), |label| {
            label.tooltip(tooltip([explanation]))
        });
    div().id(title).flex().items_center().child(label).child(
        div()
            .relative()
            .flex_1()
            .h(px(ROW))
            .border_b_1()
            .border_dashed()
            .border_color(border)
            .child(div().absolute().inset_0().flex().children(grid))
            .children(marks),
    )
}

fn legend<const N: usize>(items: [(Div, &'static str); N]) -> Div {
    let items = items.map(|(shape, label)| {
        div()
            .flex()
            .items_center()
            .gap(px(5.))
            .child(shape)
            .child(label)
    });
    div()
        .flex()
        .flex_wrap()
        .gap_x(px(14.))
        .text_size(px(13.))
        .text_color(theme::text_muted())
        .children(items)
}

/// `message` says that it is being fetched, or why that did not work.
pub fn evidence_block(
    student: i64,
    shown: &ShownEvidence,
    weeks: &[Week],
    message: Option<SharedString>,
    cx: &Context<StudentPage>,
) -> Div {
    let status = message.unwrap_or_else(|| shown.status().into());
    let selector = status.to_string();
    let head = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(12.))
        .child(subheading("Bewijsstukken per vaardigheid"))
        .child(muted(status).text_size(px(13.)).debug_selector(|| selector));
    let block = div().flex().flex_col().gap(px(8.)).child(head);
    let Some((_, collections)) = shown.fetched else {
        return block;
    };
    let summary = shown.feedback.summary.text();
    let selector = summary.clone();
    let block = block.child(
        div()
            .debug_selector(|| selector)
            .text_size(px(14.))
            .child(summary),
    );
    let empty = if collections == 0 {
        Some("De student heeft (nog) geen collecties met je gedeeld.")
    } else if shown.timeline.total == 0 {
        Some("Nog geen bewijsstukken in deze semesterperiode.")
    } else {
        None
    };
    if let Some(empty) = empty {
        return block.child(muted(empty).debug_selector(|| empty.into()));
    }
    let read = |chosen| Read {
        student,
        what: Reading::Evidence(chosen),
    };
    let rows = shown.timeline.rows.iter().map(|row| {
        let marks = row.marks.iter().enumerate().map(|(index, mark)| {
            let shape = |size| dot(size, kind_colour(mark.kind));
            let asked = read(Chosen::Evidence(mark.ids.clone()));
            placed(row.title(), (index, mark), shape, (12., 18.), asked, cx)
        });
        line(row.title(), row.explanation(), weeks.len(), marks.collect())
    });
    let requests = shown.feedback.requests.iter().enumerate();
    let requests = requests.map(|(index, mark)| {
        let shape = |size| diamond(size, mark.kind == Some(true));
        let asked = read(Chosen::Talks(mark.ids.clone()));
        placed("Feedbackvraag", (index, mark), shape, (14., 20.), asked, cx)
    });
    let requests = line("Feedbackvraag", "", weeks.len(), requests.collect());
    let replies = shown.feedback.replies.iter().enumerate();
    let replies = replies.map(|(index, mark)| {
        let shape = |size| dot(size, role_colour(mark.kind));
        let asked = read(Chosen::Talks(mark.ids.clone()));
        placed("Reactie", (index, mark), shape, (12., 18.), asked, cx)
    });
    let replies = line("Reactie", "", weeks.len(), replies.collect());
    let mondays: Vec<_> = weeks.iter().map(|week| week.monday).collect();
    let axis = div()
        .flex()
        .text_size(px(11.))
        .child(div().w(px(LABEL)).flex_none())
        .children(week_labels(&mondays));
    let swatch = |colour| dot(11., colour);
    block
        .child(
            div()
                .children(rows)
                .child(requests)
                .child(replies)
                .child(axis),
        )
        .child(legend([
            (swatch(theme::file_mark()), "bestand"),
            (swatch(theme::text_mark()), "tekst"),
            (swatch(theme::link_mark()), "link"),
            (swatch(theme::mixed_mark()), "meerdere soorten"),
        ]))
        .child(legend([
            (diamond(12., true), "feedbackvraag, beantwoord"),
            (diamond(12., false), "nog geen reactie"),
            (swatch(theme::text_mark()), "reactie van een medestudent"),
            (swatch(theme::coach_mark()), "coach"),
            (swatch(theme::guild_master_mark()), "gildemeester"),
            (swatch(theme::other_mark()), "overig"),
        ]))
}
