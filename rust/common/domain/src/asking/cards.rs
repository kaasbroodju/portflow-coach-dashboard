//! What the page shows of the results (F5, F14 and F15). The model only gave numbers and quotes;
//! every text comes from the database here.

use jiff::civil::Date;
use jiff::tz::TimeZone;

use super::{AskedQuestion, CardStore, Fit, FoundResult, StudentLine, shown_answer};
use crate::{
    EvidenceKind, FeedbackRole, GeneralComment, Kind, SearchedNote, Span, StoreError,
    StudentEvidence, TextBlock, WrittenEvaluation, local_day, mentions, name_key, plain_text,
    rich_text,
};

/// Letters of a text on a card. The fold-out has the whole text.
const SHOWN: usize = 320;

/// A question with everything that the page needs for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub question: AskedQuestion,
    /// A span with `evidence` is a link to the card at that place.
    pub answer: Vec<TextBlock>,
    /// The texts that meet the criterion, what the answer only names, and the doubtful ones.
    pub sure: Vec<Card>,
    pub named: Vec<Card>,
    pub unsure: Vec<Card>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    /// From 1, over all cards of the question.
    pub place: usize,
    pub number: String,
    pub content: CardContent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardContent {
    /// It is not in the dashboard any more. What it was.
    Gone(&'static str),
    /// Notes are turned off (spec 058, F17).
    NotesOff,
    Evaluation(Box<EvaluationCard>),
    Evidence(Box<EvidenceCard>),
    Note(SearchedNote),
    Student(i64, StudentLine),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvaluationCard {
    pub student: i64,
    pub student_name: String,
    pub request: Option<i64>,
    /// The code.
    pub skill: String,
    pub level: Option<String>,
    pub title: String,
    pub date: Option<Date>,
    /// The names of the evidence in the self-evaluation.
    pub evidence: Vec<String>,
    /// From the self-evaluation, with the quote marked. Empty when the student wrote nothing.
    pub quote: Vec<TextBlock>,
    pub is_assessed: bool,
    /// None when it is of the user.
    pub assessor: Option<String>,
    pub feedback: String,
    pub fit: Option<Fit>,
    /// Everything that the user wrote with it (F14).
    pub own_texts: Vec<OwnText>,
    /// The talks at the evidence in which the user said something.
    pub own_talks: Vec<EvidenceTalk>,
    /// How many texts the user wrote, and how many words.
    pub own_count: (usize, usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnText {
    pub label: String,
    pub date: Option<Date>,
    /// The part that is on the card is marked.
    pub text: Vec<TextBlock>,
}

/// One message in the conversation about a piece of evidence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub id: i64,
    pub author: String,
    pub is_user: bool,
    /// Empty when the author is the student, or it is not known.
    pub role: &'static str,
    pub date: Option<Date>,
    pub text: Vec<TextBlock>,
}

/// Everything that was said about a piece of evidence: each question with its replies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvidenceTalk {
    pub name: String,
    pub messages: Vec<Said>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvidenceCard {
    pub student: i64,
    pub student_name: String,
    pub evidence: i64,
    /// None when it is not stored (any more).
    pub kind: Option<EvidenceKind>,
    pub skills: Vec<String>,
    pub date: Option<Date>,
    pub talk: EvidenceTalk,
    /// The messages that were found.
    pub found: Vec<i64>,
}

/// With the store of the window hidden names stay hidden.
pub fn show<S: CardStore + ?Sized>(
    store: &S,
    zone: &TimeZone,
    question: AskedQuestion,
) -> Result<Shown, StoreError> {
    let cards = Cards { store, zone };
    let mut groups: [Vec<Card>; 3] = Default::default();
    // Every number with the number of its card: two remarks at one piece of evidence are one card.
    let mut numbers: Vec<(String, String)> = Vec::new();
    for found in &question.found {
        let card = cards.card(found)?;
        numbers.push((found.number.clone(), card.number.clone()));
        let mut shown = groups.iter_mut().flatten();
        if let Some(known) = shown.find(|known| known.number == card.number) {
            known.also_found(&card);
        } else {
            let group = match &found.fit {
                Some(fit) if fit.is_sure => 0,
                None => 1,
                Some(_) => 2,
            };
            groups[group].push(card);
        }
    }
    let mut places = Vec::new();
    for (place, card) in groups.iter_mut().flatten().enumerate() {
        card.place = place + 1;
        places.push((card.number.clone(), card.place));
    }
    let answer = shown_answer(&question.answer, |number| {
        let (_, card) = numbers.iter().find(|(found, _)| found == number)?;
        let (_, place) = places.iter().find(|(number, _)| number == card)?;
        Some(*place)
    });
    let [sure, named, unsure] = groups;
    Ok(Shown {
        question,
        answer,
        sure,
        named,
        unsure,
    })
}

impl Card {
    fn also_found(&mut self, other: &Self) {
        if let CardContent::Evidence(card) = &mut self.content
            && let CardContent::Evidence(other) = &other.content
        {
            card.found.extend(&other.found);
        }
    }

    /// For the model, as it comes with the next question: "Lina Post · Reflectie · 2026-11-02".
    fn line(&self) -> Option<String> {
        let day = |date: Option<Date>| date.map(|date| date.to_string()).unwrap_or_default();
        let (student, title, date) = match &self.content {
            CardContent::Gone(_) | CardContent::NotesOff => return None,
            CardContent::Evaluation(card) => {
                (&card.student_name, card.title.clone(), day(card.date))
            }
            CardContent::Evidence(card) => {
                (&card.student_name, card.talk.name.clone(), day(card.date))
            }
            CardContent::Note(note) => {
                let date = note.date.get(..10).unwrap_or_default();
                (&note.about, "Notitie".into(), date.into())
            }
            CardContent::Student(_, line) => (&line.name, line.about(), String::new()),
        };
        Some(format!("{student} · {title} · {date}"))
    }
}

/// What was found earlier in a conversation, a line for each number that still exists.
pub fn found_lines<S: CardStore + ?Sized>(
    store: &S,
    zone: &TimeZone,
    numbers: &[String],
) -> Result<Vec<String>, StoreError> {
    let cards = Cards { store, zone };
    let mut lines = Vec::new();
    for number in numbers {
        let found = FoundResult {
            number: number.clone(),
            fit: None,
        };
        let line = cards.card(&found)?.line();
        lines.extend(line.map(|line| format!("[{number}] {line}")));
    }
    Ok(lines)
}

struct Cards<'a, S: ?Sized> {
    store: &'a S,
    zone: &'a TimeZone,
}

impl<S: CardStore + ?Sized> Cards<'_, S> {
    fn card(&self, found: &FoundResult) -> Result<Card, StoreError> {
        let number = &found.number;
        let kind = number.chars().next().unwrap_or_default();
        let rest = number.get(kind.len_utf8()..).unwrap_or_default();
        let (first, second) = rest.split_once('-').unwrap_or((rest, ""));
        let first: i64 = first.parse().unwrap_or_default();
        let second_id = || second.parse().unwrap_or_default();
        let (content, gone) = match kind {
            'E' => (self.evaluation(first, second, found)?, "Deze evaluatie"),
            'L' => (self.loose(first, found)?, "Deze evaluatie"),
            'B' => (self.evidence(first, second_id(), None)?, "Dit bewijsstuk"),
            'F' => {
                let place = self.store.place_of_comment(first)?;
                let Some((student, evidence)) = place else {
                    return Ok(new_card(number, CardContent::Gone("Deze feedback")));
                };
                let content = self.evidence(student, evidence, Some(first))?;
                let content = content.unwrap_or(CardContent::Gone("Dit bewijsstuk"));
                return Ok(new_card(&format!("B{student}-{evidence}"), content));
            }
            'N' if self.store.setting("notes_enabled").as_deref() == Some("0") => {
                (Some(CardContent::NotesOff), "")
            }
            'N' => (
                self.store.note(first)?.map(CardContent::Note),
                "Deze notitie",
            ),
            _ => {
                let line = self.store.student_line(first)?;
                (
                    line.map(|line| CardContent::Student(first, line)),
                    "Deze student",
                )
            }
        };
        Ok(new_card(number, content.unwrap_or(CardContent::Gone(gone))))
    }

    fn student_name(&self, student: i64) -> Result<String, StoreError> {
        let line = self.store.student_line(student)?;
        Ok(line.map_or("onbekend".into(), |line| line.name))
    }

    fn user(&self) -> Option<String> {
        let user = self.store.setting("portflow_user_name");
        user.map(|user| name_key(&user))
            .filter(|user| !user.is_empty())
    }

    fn talk(&self, stored: &StudentEvidence, student_name: &str, evidence: i64) -> EvidenceTalk {
        let user = self.user();
        let about = stored.comments.iter();
        let about: Vec<_> = about.filter(|said| said.evidence_id == evidence).collect();
        let place = |id| about.iter().position(|said| said.id == id);
        let mut messages: Vec<_> = about.iter().enumerate().collect();
        // A reply comes after its question.
        messages.sort_by_key(|(own, said)| (said.parent_id.and_then(place).unwrap_or(*own), *own));
        let messages = messages.into_iter().map(|(_, said)| {
            let author = name_key(&said.author_name);
            let role = stored.role(said);
            Said {
                id: said.id,
                author: if author.is_empty() {
                    "Onbekend".into()
                } else {
                    said.author_name.clone()
                },
                is_user: user.as_ref() == Some(&author),
                role: match role {
                    FeedbackRole::Student | FeedbackRole::Other => "",
                    _ if author == name_key(student_name) => "",
                    role => role.text(),
                },
                date: local_day(&said.created_at, self.zone),
                text: rich_text(&said.text),
            }
        });
        let item = stored.item(evidence);
        EvidenceTalk {
            name: item.map_or("Bewijsstuk", |item| item.shown_name()).into(),
            messages: messages.collect(),
        }
    }

    fn evidence(
        &self,
        student: i64,
        evidence: i64,
        found: Option<i64>,
    ) -> Result<Option<CardContent>, StoreError> {
        let stored = self.store.evidence(student)?;
        let student_name = self.student_name(student)?;
        let talk = self.talk(&stored, &student_name, evidence);
        let item = stored.item(evidence);
        if item.is_none() && talk.messages.is_empty() {
            return Ok(None);
        }
        Ok(Some(CardContent::Evidence(Box::new(EvidenceCard {
            student,
            student_name,
            evidence,
            kind: item.map(|item| item.kind()),
            skills: item.map(|item| item.skills.clone()).unwrap_or_default(),
            date: item.and_then(|item| local_day(&item.created_at, self.zone)),
            talk,
            found: found.into_iter().collect(),
        }))))
    }

    fn loose(&self, id: i64, found: &FoundResult) -> Result<Option<CardContent>, StoreError> {
        let Some((student, written)) = self.store.loose_evaluation(id)? else {
            return Ok(None);
        };
        self.evaluation_card(student, &[&written], &[], found)
            .map(Some)
    }

    fn evaluation(
        &self,
        request: i64,
        skill: &str,
        found: &FoundResult,
    ) -> Result<Option<CardContent>, StoreError> {
        let Some(stored) = self.store.stored_request(request)? else {
            return Ok(None);
        };
        let written = stored.texts.evaluations.iter();
        let written = written.filter(|written| written.evaluation.skill == skill);
        let mut written: Vec<&WrittenEvaluation> = written.collect();
        written.sort_by_key(|written| (&written.evaluation.date, written.evaluation.id));
        match stored.student {
            Some(student) if !written.is_empty() => self
                .evaluation_card(student, &written, &stored.texts.comments, found)
                .map(Some),
            _ => Ok(None),
        }
    }

    fn evaluation_card(
        &self,
        student: i64,
        written: &[&WrittenEvaluation],
        general: &[GeneralComment],
        found: &FoundResult,
    ) -> Result<CardContent, StoreError> {
        let user = self.store.setting("portflow_user_name");
        let user = user
            .map(|user| name_key(&user))
            .filter(|user| !user.is_empty());
        let is_user = |name: &str| user.as_ref().is_some_and(|user| *user == name_key(name));
        let assessor =
            |written: &WrittenEvaluation| written.evaluation.assessor.clone().unwrap_or_default();
        let is_own = |written: &&WrittenEvaluation| written.evaluation.kind == Kind::SelfEvaluation;
        let (own, given): (Vec<_>, Vec<_>) = written.iter().copied().partition(is_own);
        let of_user = given
            .iter()
            .copied()
            .filter(|given| is_user(&assessor(given)));
        let of_user: Vec<&WrittenEvaluation> = of_user.collect();
        // The last one, and of the user if there is one.
        let shown = of_user.last().or(given.last()).copied();
        let about = &written[0].evaluation;
        let html = own.first().map_or("", |own| &own.text);
        let evidence = mentions([html]);

        let quote = found.fit.as_ref().map_or("", |fit| &fit.quote);
        let size = SHOWN.max(2 * quote.chars().count());
        let around = excerpt(&plain(html), quote, size);
        let feedback = shown.map_or(String::new(), |shown| plain(&shown.text));
        let short = excerpt(&feedback, "", SHOWN);

        let mut own_texts: Vec<(OwnText, String)> = Vec::new();
        for given in &of_user {
            let evaluation = &given.evaluation;
            let level = evaluation
                .level
                .as_ref()
                .map(|level| format!(" · niveau {level}"));
            let label = format!(
                "Beoordeling {}{}",
                evaluation.skill,
                level.unwrap_or_default()
            );
            own_texts.extend(self.own_text(label, &evaluation.date, &given.text, &short));
        }
        for comment in general {
            if !comment.is_student && is_user(&comment.author) {
                let label = "Algemene toelichting bij de evaluatie".into();
                own_texts.extend(self.own_text(label, &comment.date, &comment.text, ""));
            }
        }
        let student_name = self.student_name(student)?;
        let stored = self.store.evidence(student)?;
        let talks = evidence
            .iter()
            .map(|(id, _)| self.talk(&stored, &student_name, *id));
        let has_own = |talk: &EvidenceTalk| talk.messages.iter().any(|said| said.is_user);
        let own_talks: Vec<EvidenceTalk> = talks.filter(has_own).collect();
        let said = own_talks.iter().flat_map(|talk| &talk.messages);
        let said = said
            .filter(|said| said.is_user)
            .map(|said| plain_text(&said.text));
        let all: Vec<String> = own_texts
            .iter()
            .map(|(_, text)| text.clone())
            .chain(said)
            .collect();
        let words = all.iter().map(|text| text.split_whitespace().count()).sum();

        let names = evidence.into_iter().map(|(_, name)| {
            let name = name.trim_start_matches('@');
            name.to_string()
        });
        Ok(CardContent::Evaluation(Box::new(EvaluationCard {
            student,
            student_name,
            request: about.request_id,
            skill: about.skill.clone(),
            level: shown.and_then(|shown| shown.evaluation.level.clone()),
            title: about.request_title.clone().unwrap_or("Evaluatie".into()),
            date: local_day(
                &shown.map_or(about, |shown| &shown.evaluation).date,
                self.zone,
            ),
            evidence: names.collect(),
            quote: if around.is_empty() {
                Vec::new()
            } else {
                marked(&around, quote)
            },
            is_assessed: shown.is_some(),
            assessor: shown.map(assessor).filter(|name| !is_user(name)),
            feedback: short,
            fit: found.fit.clone(),
            own_texts: own_texts.into_iter().map(|(text, _)| text).collect(),
            own_talks,
            own_count: (all.len(), words),
        })))
    }

    /// With the plain text. None without a text.
    fn own_text(
        &self,
        label: String,
        date: &str,
        html: &str,
        on_card: &str,
    ) -> Option<(OwnText, String)> {
        let text = plain(html);
        let own = OwnText {
            label,
            date: local_day(date, self.zone),
            // A text that is on the card completely needs no mark.
            text: if on_card.contains('…') {
                marked(&text, on_card)
            } else {
                rich_text(html)
            },
        };
        (!text.trim().is_empty()).then_some((own, text))
    }
}

fn new_card(number: &str, content: CardContent) -> Card {
    Card {
        place: 0,
        number: number.into(),
        content,
    }
}

fn plain(html: &str) -> String {
    plain_text(&rich_text(html))
}

/// The beginning of a text on one line, or the part around `piece`.
fn excerpt(text: &str, piece: &str, size: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let count = text.chars().count();
    if count <= size {
        return text;
    }
    let place = find(&text, piece).map_or(0, |(start, _)| text[..start].chars().count());
    let start = place.saturating_sub(size / 3).min(count - size);
    let part: String = text.chars().skip(start).take(size).collect();
    let before = if start > 0 { "…" } else { "" };
    let after = if start + size < count { "…" } else { "" };
    format!("{before}{}{after}", part.trim())
}

/// Where a piece is, without looking at capitals and spaces.
fn find(text: &str, piece: &str) -> Option<(usize, usize)> {
    let lower = |letter: char| letter.to_lowercase().next().unwrap_or(letter);
    let wanted = piece
        .chars()
        .filter(|letter| !letter.is_whitespace())
        .map(lower);
    let wanted: Vec<char> = wanted.collect();
    let letters = text
        .char_indices()
        .filter(|(_, letter)| !letter.is_whitespace());
    let letters: Vec<(usize, char)> = letters.collect();
    if wanted.is_empty() {
        return None;
    }
    let fits = |window: &&[(usize, char)]| {
        let letters = window.iter().map(|(_, letter)| lower(*letter));
        letters.eq(wanted.iter().copied())
    };
    let window = letters.windows(wanted.len()).find(fits)?;
    let (end, last) = window.last()?;
    Some((window[0].0, end + last.len_utf8()))
}

fn marked(text: &str, piece: &str) -> Vec<TextBlock> {
    let span = |text: &str, is_marked| Span {
        text: text.into(),
        is_marked,
        ..Span::default()
    };
    let spans = match find(text, piece.trim_matches('…')) {
        Some((start, end)) => vec![
            span(&text[..start], false),
            span(&text[start..end], true),
            span(&text[end..], false),
        ],
        None => vec![span(text, false)],
    };
    let spans = spans.into_iter().filter(|span| !span.text.is_empty());
    vec![TextBlock {
        spans: spans.collect(),
        ..TextBlock::default()
    }]
}

#[cfg(test)]
pub(super) fn marked_part(text: &str, piece: &str) -> Option<String> {
    let mut spans = marked(text, piece)
        .into_iter()
        .flat_map(|block| block.spans);
    spans.find(|span| span.is_marked).map(|span| span.text)
}

#[cfg(test)]
pub(super) fn part_of(text: &str, piece: &str, size: usize) -> String {
    excerpt(text, piece, size)
}
