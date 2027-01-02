//! A card for each result of a question (spec 088, F5, F14 and F15). Every text on it comes from
//! the database.

use domain::{
    Card, CardContent, EvaluationCard, EvidenceCard, EvidenceTalk, LEF, Said, Span, TextBlock,
    ThemeProposal, date_text, local_day, markdown,
};
use gpui::prelude::*;
use gpui::{Context, Div, FontWeight, SharedString, Stateful, div, px};
use jiff::civil::Date;
use jiff::tz::TimeZone;
use ui::{Emphasis, button, rich_text, theme};

use super::{FromQuestions, QuestionsPage};
use crate::ai_parts::fold;
use crate::evaluation_parts::{bubble, skill_code, tag};
use crate::evidence_view::Chosen;
use crate::parts::{card, counted, muted, text_link};
use crate::reading_panel::{Read, Reading};

const LABEL: f32 = 130.;

pub fn question_card(
    question: i64,
    shown: &Card,
    is_open: bool,
    cx: &Context<QuestionsPage>,
) -> Stateful<Div> {
    let place = shown.place;
    let card = card()
        .id(SharedString::from(format!("kaart {question} {place}")))
        .debug_selector(|| format!("kaart {place}"))
        .px(px(18.))
        .py(px(14.))
        .flex()
        .flex_col()
        .gap(px(8.));
    match &shown.content {
        CardContent::Gone(what) => {
            card.child(muted(format!("{what} staat niet meer in het dashboard.")))
        }
        CardContent::NotesOff => card.child(muted(
            "Notities staan uit bij Instellingen, dus deze notitie is niet te zien.",
        )),
        CardContent::Evaluation(found) => card
            .child(evaluation_head(place, found, cx))
            .child(evaluation_about(found))
            .child(evaluation_texts(found))
            .children(own_texts(question, &shown.number, found, is_open, cx)),
        CardContent::Evidence(found) => card
            .child(evidence_head(place, found, cx))
            .child(muted(where_from([
                Some(found.talk.name.clone()),
                found.kind.map(|kind| kind.text().into()),
                found.date.map(date_text),
            ])))
            .when(found.talk.messages.is_empty(), |card| {
                card.child(muted("Nog geen feedback bij dit bewijsstuk."))
            })
            .children(talk(&found.talk, &found.found)),
        CardContent::Note(note) => {
            let day = local_day(&note.date, &TimeZone::system());
            card.child(head(place, &note.about))
                .child(muted(where_from([
                    Some("Notitie".into()),
                    day.map(date_text),
                ])))
                .child(rich_text("note", &markdown(&note.text)))
        }
        CardContent::Student(id, line) => card
            .child(head(place, &line.name).child(open_student(*id, cx)))
            .child(muted(line.about())),
    }
}

/// A theme that the AI proposes. Nothing happens before the click of the user (spec 089, F5).
pub fn proposal_card(
    question: i64,
    place: usize,
    proposal: &ThemeProposal,
    is_busy: bool,
    cx: &Context<QuestionsPage>,
) -> Div {
    let draft = &proposal.draft;
    let title = match (proposal.is_removal, proposal.replaces) {
        (true, _) => "Voorstel: thema verwijderen",
        (false, Some(_)) => "Voorstel: thema aanpassen",
        (false, None) => "Voorstel voor een nieuw thema",
    };
    let name = div()
        .font_weight(FontWeight::SEMIBOLD)
        .child(draft.title.clone());
    let head = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.))
        .child(name)
        .children(draft.skills.iter().filter_map(|code| skill(code)));
    let link = text_link("Naar Thema's")
        .underline()
        .on_click(cx.listener(|_, _, _, cx| cx.emit(FromQuestions::Themes)));
    let (label, emphasis, done) = if proposal.is_removal {
        ("Thema verwijderen", Emphasis::Caution, "✓ Verwijderd")
    } else {
        ("Opslaan", Emphasis::Primary, "✓ Opgeslagen")
    };
    let accept = button(label, emphasis).on_click(cx.listener(move |this, _, _, cx| {
        this.accept(question, place, cx);
    }));
    let end = div().flex().items_center().gap(px(10.));
    let end = if proposal.is_saved {
        end.child(done).child(link)
    } else {
        end.child(accept)
            .child(muted("Nog niet bewaard.").text_size(px(13.)))
    };
    card()
        .debug_selector(|| format!("voorstel {}", place + 1))
        .border_color(theme::mint())
        .px(px(18.))
        .py(px(14.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(muted(title).text_size(px(13.)))
        .child(head)
        .when(!proposal.is_removal, |card| {
            card.child(draft.description.clone())
        })
        .when(!is_busy, |card| card.child(end))
}

/// The number that the answer has, and the name.
fn head(place: usize, name: &str) -> Div {
    let name = div()
        .font_weight(FontWeight::SEMIBOLD)
        .child(name.to_string());
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.))
        .child(tag(place.to_string(), theme::empty()))
        .child(name)
}

fn skill(code: &str) -> Option<Stateful<Div>> {
    let place = LEF.iter().position(|skill| skill.code == code)?;
    Some(skill_code(place, &LEF[place]))
}

fn where_from<const N: usize>(parts: [Option<String>; N]) -> String {
    let parts = parts.into_iter().flatten();
    parts.collect::<Vec<_>>().join(" · ")
}

/// At the right side of the head.
fn at_right(link: Stateful<Div>) -> Div {
    div().flex_1().flex().justify_end().child(link.underline())
}

fn open_student(student: i64, cx: &Context<QuestionsPage>) -> Div {
    at_right(
        text_link("Student openen")
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(FromQuestions::Student(student)))),
    )
}

fn evaluation_head(place: usize, found: &EvaluationCard, cx: &Context<QuestionsPage>) -> Div {
    let level = found.level.as_ref();
    let level = level.map(|level| tag(format!("niveau {level}"), theme::empty()));
    let open = match found.request {
        Some(request) => {
            let open = move |_: &mut QuestionsPage,
                             _: &gpui::ClickEvent,
                             _: &mut gpui::Window,
                             cx: &mut Context<QuestionsPage>| {
                cx.emit(FromQuestions::Evaluation(request));
            };
            at_right(text_link("Evaluatie openen").on_click(cx.listener(open)))
        }
        None => open_student(found.student, cx),
    };
    head(place, &found.student_name)
        .children(skill(&found.skill))
        .children(level)
        .child(open)
}

fn evaluation_about(found: &EvaluationCard) -> Div {
    let names = found.evidence.iter().map(|name| format!("\"{name}\""));
    let names = names.collect::<Vec<_>>().join(", ");
    let evidence = match found.evidence.len() {
        0 => None,
        1 => Some(format!("bewijsstuk {names}")),
        _ => Some(format!("bewijsstukken {names}")),
    };
    muted(where_from([
        Some(found.title.clone()),
        found.date.map(date_text),
        evidence,
    ]))
}

fn labelled(label: impl Into<SharedString>, text: impl IntoElement) -> Div {
    div()
        .flex()
        .gap(px(12.))
        .child(muted(label).w(px(LABEL)).flex_none())
        .child(div().flex_1().min_w_0().text_size(px(14.)).child(text))
}

fn quoted(text: &[TextBlock]) -> Vec<TextBlock> {
    let quote = || Span {
        text: "\"".into(),
        ..Span::default()
    };
    let mut text = text.to_vec();
    if let Some(first) = text.first_mut() {
        first.spans.insert(0, quote());
    }
    if let Some(last) = text.last_mut() {
        last.spans.push(quote());
    }
    text
}

fn evaluation_texts(found: &EvaluationCard) -> Div {
    let own = if found.quote.is_empty() {
        muted("geen tekst").into_any_element()
    } else {
        rich_text("quote", &quoted(&found.quote)).into_any_element()
    };
    let feedback = match &found.assessor {
        None if !found.is_assessed => Some(labelled("Beoordeling", muted("nog niet beoordeeld"))),
        _ if found.feedback.is_empty() => None,
        assessor => {
            let from = match assessor.as_deref() {
                None => "Jouw feedback".into(),
                Some("") => "Feedback van een ander".into(),
                Some(name) => format!("Feedback van {name}"),
            };
            Some(labelled(from, format!("\"{}\"", found.feedback)))
        }
    };
    let why = found.fit.as_ref().map(|fit| {
        let verdict = if fit.is_sure {
            "Past volgens het model"
        } else {
            "Het model twijfelt of dit past"
        };
        labelled(
            "Waarom",
            muted(format!("{verdict} bij \"{}\".", fit.criterion)),
        )
    });
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(labelled("Uit de zelfevaluatie", own))
        .children(feedback)
        .children(why)
}

/// F14, folded at first.
fn own_texts(
    question: i64,
    number: &str,
    found: &EvaluationCard,
    is_open: bool,
    cx: &Context<QuestionsPage>,
) -> Option<Div> {
    let (texts, words) = found.own_count;
    if texts == 0 {
        return None;
    }
    let (texts, words) = (
        counted(texts, "tekst", "teksten"),
        counted(words, "woord", "woorden"),
    );
    let number = number.to_string();
    let head = fold("Alles wat jij hierbij schreef", is_open)
        .text_size(px(14.))
        .child(muted(format!("· {texts}, {words}")).font_weight(FontWeight::NORMAL))
        .on_click(cx.listener(move |this, _, _, cx| this.fold(question, &number, cx)));
    let shown = div()
        .pt(px(10.))
        .flex()
        .flex_col()
        .gap(px(12.))
        .border_t_1()
        .border_color(theme::border())
        .child(head);
    if !is_open {
        return Some(shown);
    }
    let own = found.own_texts.iter().enumerate().map(|(place, own)| {
        let about = where_from([Some(own.label.clone()), own.date.map(date_text)]);
        beside_line(about).child(rich_text(("own", place), &own.text))
    });
    let talks = found.own_talks.iter().enumerate().map(|(place, said)| {
        let talk = div()
            .id(("talk", place))
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(talk(said, &[]));
        beside_line(format!("Bij bewijsstuk \"{}\"", said.name)).child(talk)
    });
    Some(shown.children(own).children(talks))
}

fn beside_line(about: String) -> Div {
    div()
        .pl(px(14.))
        .border_l_2()
        .border_color(theme::mint())
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(muted(about).text_size(px(13.)))
}

fn evidence_head(place: usize, found: &EvidenceCard, cx: &Context<QuestionsPage>) -> Div {
    let (student, evidence) = (found.student, found.evidence);
    let open = text_link("Bewijsstuk openen").on_click(cx.listener(move |_, _, _, cx| {
        cx.emit(FromQuestions::Read(Read {
            student,
            what: Reading::Evidence(Chosen::Evidence(vec![evidence])),
        }));
    }));
    head(place, &found.student_name)
        .children(found.skills.iter().filter_map(|code| skill(code)))
        .child(at_right(open))
}

/// The user at the right and everyone else at the left.
fn talk(talk: &EvidenceTalk, found: &[i64]) -> Vec<Div> {
    let messages = talk.messages.iter().enumerate();
    let messages = messages.map(|(place, said)| {
        let Said {
            id,
            author,
            is_user,
            role,
            date,
            text,
        } = said;
        let author = if *is_user { "Jij" } else { author };
        let role = (!is_user && !role.is_empty()).then(|| (*role).to_string());
        let about = where_from([role, date.map(|date: Date| date_text(date))]);
        let colour = if *is_user {
            theme::chosen()
        } else {
            theme::page()
        };
        let edge = if found.contains(id) {
            theme::mint()
        } else {
            colour
        };
        let said = bubble(("said", place), author, about, None, text, None)
            .max_w(gpui::relative(0.82))
            .border_1()
            .border_color(edge)
            .bg(colour);
        div()
            .w_full()
            .flex()
            .when(*is_user, |line| line.justify_end())
            .child(said)
    });
    messages.collect()
}
