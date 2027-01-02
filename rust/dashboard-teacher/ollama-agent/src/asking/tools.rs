//! What the AI can look up (spec 088, F8 and F9): a fixed list of functions that only read. Their
//! names, values and results are Dutch, because the model reads them.

mod functions;
mod texts;

use std::collections::{HashMap, HashSet};

use domain::{
    Kind, Overview, Period, SearchStore, SearchedEvaluation, Skill, Source, Squad, StoreError,
    StudentRow, ThemeDraft, ThemeProposal, level_text, mentions, name_key, plain_text, rich_text,
};
use jiff::civil::Date;
use serde_json::{Map, Value, json};

use super::{Helper, Verdict};
use crate::OllamaError;
pub use texts::short_enough;
use texts::{cut, excerpt, first_letters, one_line};

/// So many results in one answer; the total is always there.
const PAGE: usize = 15;
/// So many results that are alike, next to those with the words in them.
const RELATED: usize = 5;
const MOST_STUDENTS: usize = 60;
/// With more texts to read one by one, the user is asked first (F7).
pub const MANY_TEXTS: usize = 20;
const ME: [&str; 7] = [
    "ik",
    "mij",
    "mijzelf",
    "me",
    "jou",
    "gebruiker",
    "de gebruiker",
];

/// Why a function has no result.
enum Refused {
    /// For the model, so that it can try again.
    Model(String),
    /// It makes no sense to go on.
    Broken(OllamaError),
}

impl From<String> for Refused {
    fn from(message: String) -> Self {
        Self::Model(message)
    }
}

impl From<&str> for Refused {
    fn from(message: &str) -> Self {
        Self::Model(message.into())
    }
}

impl From<StoreError> for Refused {
    fn from(_: StoreError) -> Self {
        Self::Broken(unreadable())
    }
}

impl From<OllamaError> for Refused {
    fn from(error: OllamaError) -> Self {
        Self::Broken(error)
    }
}

fn unreadable() -> OllamaError {
    OllamaError::new("De gegevens van het dashboard kunnen niet worden gelezen.")
}

type Found = Result<Value, Refused>;

/// A text that meets the criterion, or may do so (F7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Match {
    pub number: String,
    pub is_sure: bool,
    /// Literally from the text, or empty.
    pub quote: String,
    pub criterion: String,
}

/// An evaluation of one skill: what the student wrote, and the assessments.
struct Item {
    number: String,
    student: i64,
    student_name: String,
    skill: String,
    title: String,
    day: String,
    html: String,
    text: String,
    given: Vec<Given>,
    request: Option<i64>,
}

struct Given {
    assessor: String,
    level: Option<String>,
    day: String,
    text: String,
}

/// The values of a call, after the check.
struct Values(Map<String, Value>);

impl Values {
    fn text(&self, key: &str) -> Option<&str> {
        self.0.get(key)?.as_str()
    }

    fn number(&self, key: &str) -> Option<i64> {
        self.0.get(key)?.as_i64()
    }

    fn is_outside(&self, day: &str) -> bool {
        let (from, until) = (self.text("vanaf"), self.text("tot_en_met"));
        from.is_some_and(|from| day < from) || until.is_some_and(|until| day > until)
    }

    /// The alternatives to look for.
    fn words(&self) -> Vec<String> {
        let words = self.text("zoekwoorden").unwrap_or_default().split(',');
        let words = words.map(name_key).filter(|word| !word.is_empty());
        words
            .map(|word| {
                if word.contains(' ') {
                    word
                } else {
                    domain::stem(&word).into()
                }
            })
            .collect()
    }
}

/// Without words everything fits.
fn has_words(text: &str, words: &[String]) -> bool {
    let text = name_key(text);
    words.is_empty() || words.iter().any(|word| text.contains(word))
}

/// The functions for one question.
pub struct Tools<'a> {
    store: &'a dyn SearchStore,
    pub(super) helper: &'a dyn Helper,
    pub(super) skills: &'static [Skill],
    pub(super) today: Date,
    pub(super) semester: Period,
    me: Option<String>,
    students: Vec<StudentRow>,
    squads: Vec<Squad>,
    found: HashSet<String>,
    matches: Vec<Match>,
    proposals: Vec<ThemeProposal>,
}

impl<'a> Tools<'a> {
    pub fn new(
        store: &'a dyn SearchStore,
        helper: &'a dyn Helper,
        skills: &'static [Skill],
        today: Date,
    ) -> Result<Self, OllamaError> {
        let semester = store.period(today);
        let overview = store.overview(skills, semester);
        let Overview {
            students,
            squads,
            user,
            ..
        } = overview.map_err(|_| unreadable())?;
        Ok(Self {
            store,
            helper,
            skills,
            today,
            semester,
            me: user,
            students,
            squads,
            found: HashSet::new(),
            matches: Vec::new(),
            proposals: Vec::new(),
        })
    }

    pub fn functions(&self) -> Vec<Value> {
        functions::functions(self.skills)
    }

    /// Whether this is the number of something that a function gave.
    pub fn was_found(&self, number: &str) -> bool {
        self.found.contains(number)
    }

    /// What was found earlier in the conversation may be named again.
    pub fn remember(&mut self, numbers: impl IntoIterator<Item = String>) {
        self.found.extend(numbers);
    }

    pub fn matches(&self) -> &[Match] {
        &self.matches
    }

    /// Nothing of it is saved: only the user can do that (spec 089, F5).
    pub fn proposals(&self) -> &[ThemeProposal] {
        &self.proposals
    }

    /// A mistake of the model comes back as {"fout": ...}.
    pub fn call(&mut self, name: &str, values: &Value) -> Result<Value, OllamaError> {
        let found = self.checked(name, values).and_then(|values| match name {
            "zoek_studenten" => self.students(&values),
            "zoek_evaluaties" => self.evaluations(&values),
            "beoordeel_teksten" => self.judged(&values),
            "lees_evaluatie" => self.evaluation(&values),
            "zoek_feedback" => self.feedback(&values),
            "zoek_notities" => self.notes(&values),
            "zoek_bewijsstukken" => self.evidence(&values),
            "lees_bewijsstuk" => self.evidence_text(&values),
            "lees_voortgang" => self.progress(&values),
            "lees_lef" => lef(self.skills, &values),
            "lees_themas" => self.themes(),
            "stel_thema_voor" => self.propose_theme(&values),
            _ => self.drafts(&values),
        });
        match found {
            Ok(found) => Ok(found),
            Err(Refused::Model(message)) => Ok(json!({"fout": message})),
            Err(Refused::Broken(error)) => Err(error),
        }
    }

    fn checked(&self, name: &str, values: &Value) -> Result<Values, Refused> {
        let functions = self.functions();
        let mut functions = functions.iter().map(|function| &function["function"]);
        let Some(function) = functions.clone().find(|function| function["name"] == name) else {
            let names = functions
                .by_ref()
                .filter_map(|function| function["name"].as_str());
            let names = names.collect::<Vec<_>>().join(", ");
            return Err(format!("De functie {name} bestaat niet. Kies uit: {names}.").into());
        };
        let Some(values) = values.as_object() else {
            return Err("De waarden moeten een object zijn.".into());
        };
        let known = function["parameters"]["properties"].as_object();
        let known = known.expect("every function has them");
        let mut checked = Map::new();
        for (key, value) in values {
            let Some(rule) = known.get(key) else {
                let known = known.keys().map(|key| &**key);
                let known = known.collect::<Vec<_>>().join(", ");
                return Err(format!("{name} kent '{key}' niet. Wel: {known}.").into());
            };
            if !value.is_null() && value != "" {
                checked.insert(key.clone(), checked_value(key, value, rule)?);
            }
        }
        let required = function["parameters"]["required"].as_array().into_iter();
        let missing = required.flatten().filter_map(Value::as_str);
        let missing = missing.filter(|key| !checked.contains_key(*key));
        let missing: Vec<&str> = missing.collect();
        if !missing.is_empty() {
            return Err(format!("{name} heeft nog nodig: {}.", missing.join(", ")).into());
        }
        Ok(Values(checked))
    }

    /// A check on a name. "ik" is the user.
    fn person(&self, asked: Option<&str>) -> Result<impl Fn(&str) -> bool + use<>, Refused> {
        let asked = asked.map(name_key);
        let is_me = asked.as_deref().is_some_and(|asked| ME.contains(&asked));
        let wanted = match &self.me {
            Some(me) if is_me => Some(name_key(me)),
            None if is_me => {
                return Err(
                    "Het dashboard weet nog niet wie de gebruiker is: verbind eerst met \
                            Portflow."
                        .into(),
                );
            }
            _ => asked,
        };
        Ok(move |name: &str| {
            let name = name_key(name);
            match &wanted {
                None => true,
                Some(wanted) if is_me => name == *wanted,
                Some(wanted) => name.contains(wanted),
            }
        })
    }

    /// None for everyone. Nobody of that name is a mistake, and not an empty result.
    fn wanted(&self, name: Option<&str>) -> Result<Option<HashSet<i64>>, Refused> {
        let Some(name) = name else {
            return Ok(None);
        };
        let key = name_key(name);
        let fits = |row: &&StudentRow| name_key(&row.name).contains(&key);
        let wanted: HashSet<i64> = self
            .students
            .iter()
            .filter(fits)
            .map(|row| row.id)
            .collect();
        if wanted.is_empty() {
            return Err(format!("Geen student gevonden met de naam '{name}'.").into());
        }
        Ok(Some(wanted))
    }

    fn author(&self, name: &str) -> String {
        let is_me = |me: &String| name_key(me) == name_key(name);
        if self.me.as_ref().is_some_and(is_me) {
            "ik (de gebruiker)".into()
        } else if name.is_empty() {
            "onbekend".into()
        } else {
            name.into()
        }
    }

    fn remember_rows(&mut self, rows: &[Value]) {
        let numbers = rows.iter().filter_map(|row| row["nummer"].as_str());
        self.found.extend(numbers.map(Into::into));
    }

    fn listed(&mut self, rows: &[Value], page: Option<i64>) -> Map<String, Value> {
        let page = page.and_then(|page| usize::try_from(page).ok());
        let page = page.unwrap_or(1).max(1);
        let rest = rows
            .get((page - 1).saturating_mul(PAGE)..)
            .unwrap_or_default();
        let shown = &rest[..rest.len().min(PAGE)];
        self.remember_rows(shown);
        let mut result = Map::new();
        result.insert("totaal".into(), rows.len().into());
        result.insert("resultaten".into(), shown.into());
        if rest.len() > PAGE {
            let more = format!("Er zijn meer resultaten; vraag bladzijde {}.", page + 1);
            result.insert("let_op".into(), more.into());
        }
        if rows.is_empty() {
            let nothing = "Niets gevonden. Probeer andere woorden of minder voorwaarden voordat \
                           je zegt dat het er niet is.";
            result.insert("let_op".into(), nothing.into());
        }
        result
    }

    /// The place of every text in the index for this query, the best first (F13).
    fn order(
        &self,
        query: &str,
        vector: Option<&(String, Vec<f32>)>,
        sources: &[Source],
    ) -> Result<HashMap<String, usize>, Refused> {
        let vector = vector.map(|(model, vector)| (&**model, &**vector));
        let ranked = self.store.ranked(query, vector, sources)?;
        Ok(ranked.into_iter().zip(0..).collect())
    }

    /// With few results that have the words in them: also the nearest others, marked as such.
    fn add_related(
        &mut self,
        result: &mut Map<String, Value>,
        values: &Values,
        others: Vec<Value>,
        sources: &[Source],
    ) -> Result<(), Refused> {
        let query = values.text("zoekwoorden").unwrap_or_default();
        let total = result["totaal"].as_u64().unwrap_or_default();
        let is_first_page = values.number("bladzijde").is_none_or(|page| page <= 1);
        if query.is_empty() || total >= RELATED as u64 || !is_first_page {
            return Ok(());
        }
        // Without vectors there is nothing that has other words.
        let Some(vector) = self.helper.query_vector(query) else {
            return Ok(());
        };
        let order = self.order(query, Some(&vector), sources)?;
        let place = |row: &Value| order.get(row["nummer"].as_str()?).copied();
        let mut related: Vec<(usize, Value)> = others
            .into_iter()
            .filter_map(|row| Some((place(&row)?, row)))
            .collect();
        related.sort_by_key(|(place, _)| *place);
        let related = related.into_iter().take(RELATED).map(|(_, row)| row);
        let related: Vec<Value> = related.collect();
        if !related.is_empty() {
            self.remember_rows(&related);
            result.insert("verwant".into(), related.into());
            let hint = "De zoekwoorden staan niet letterlijk in de teksten onder 'verwant'; die \
                        lijken er qua betekenis op. Controleer of ze echt passen.";
            result.insert("let_op".into(), hint.into());
        }
        Ok(())
    }

    /// The newest first, with their whole texts.
    fn items(&self, values: &Values) -> Result<Vec<Item>, Refused> {
        let waits = values.text("status") == Some("wacht op mij");
        // Not assessed yet: an assessor (often "ik") or a level would exclude everything.
        let assessor = values.text("beoordelaar").filter(|_| !waits);
        let level = values.number("niveau").filter(|_| !waits);
        let (students, by) = (self.wanted(values.text("student"))?, self.person(assessor)?);
        let waiting = self.store.waiting()?;
        let skill = values.text("vaardigheid");
        let found = self.store.evaluations()?.into_iter().filter(|found| {
            skill.is_none_or(|skill| found.written.evaluation.skill == skill)
                && is_wanted(&students, found.student)
        });
        let mut items = grouped(found);
        items.retain(|item| {
            let mut given = item.given.iter().filter(|given| by(&given.assessor));
            let needs_assessment =
                assessor.is_some() || values.text("status") == Some("beoordeeld");
            if needs_assessment && given.clone().next().is_none() {
                return false;
            }
            let has_level =
                |level: i64| given.any(|given| given.level.as_deref() == Some(&level.to_string()));
            level.is_none_or(has_level)
                && (!waits || item.request.is_some_and(|id| waiting.contains(&id)))
                && !values.is_outside(&item.day)
        });
        items.sort_by(|one, other| other.day.cmp(&one.day));
        Ok(items)
    }

    fn short(&self, item: &Item, words: &[String]) -> Value {
        let given = item.given.iter().map(|given| {
            json!({
                "door": self.author(&given.assessor),
                "niveau": given.level,
                "tekst": excerpt(&given.text, words),
            })
        });
        json!({
            "nummer": item.number,
            "student": item.student_name,
            "vaardigheid": item.skill,
            "titel": item.title,
            "datum": item.day,
            "zelfevaluatie": excerpt(&item.text, words),
            "beoordelingen": given.collect::<Vec<_>>(),
        })
    }

    fn evaluations(&mut self, values: &Values) -> Found {
        let words = values.words();
        let items = self.items(values)?;
        let (fits, others): (Vec<&Item>, Vec<&Item>) = items.iter().partition(|item| {
            let given = item.given.iter().map(|given| &*given.text);
            let texts: Vec<&str> = [&*item.text, &item.title]
                .into_iter()
                .chain(given)
                .collect();
            has_words(&texts.join(" "), &words)
        });
        let rows = fits.iter().map(|item| self.short(item, &words));
        let rows: Vec<Value> = rows.collect();
        let others = others.iter().map(|item| self.short(item, &[])).collect();
        let mut result = self.listed(&rows, values.number("bladzijde"));
        let sources = [Source::SelfEvaluation, Source::Assessment];
        self.add_related(&mut result, values, others, &sources)?;
        Ok(result.into())
    }

    /// Every text apart (F7). A quote that is not in the text makes a "yes" a "maybe".
    fn judged(&mut self, values: &Values) -> Found {
        let criterion = values.text("criterium").unwrap_or_default();
        let items = self.items(values)?;
        let total = items.len();
        let mut texts: Vec<&Item> = items.iter().filter(|item| !item.text.is_empty()).collect();
        let vector = self.helper.query_vector(criterion);
        let order = self.order(criterion, vector.as_ref(), &[Source::SelfEvaluation])?;
        // The others still get their turn: the index only knows an order.
        texts.sort_by_key(|item| order.get(&item.number).copied().unwrap_or(usize::MAX));
        let best_first = !order.is_empty();
        let all = texts.len();
        let chosen = if all > MANY_TEXTS {
            self.helper.how_many(all, best_first)?.min(all)
        } else {
            all
        };
        let (mut sure, mut unsure) = (Vec::new(), Vec::new());
        let mut read = 0;
        self.helper.has_read(0, chosen, &self.matches);
        for item in &texts[..chosen] {
            if self.helper.is_stopped() {
                break;
            }
            let judgment = self.helper.judge(criterion, &item.text)?;
            read += 1;
            let quotes = |letter: char| letter.is_whitespace() || "\"“”".contains(letter);
            let quote = one_line(judgment.quote.trim_matches(quotes));
            let text = one_line(&item.text).to_lowercase();
            let is_literal = !quote.is_empty() && text.contains(&quote.to_lowercase());
            if judgment.verdict != Verdict::No {
                let is_sure = judgment.verdict == Verdict::Yes && is_literal;
                let quote = if is_literal { quote } else { String::new() };
                let mut row = self.short(item, &[]);
                row["uitkomst"] = if is_sure { "ja" } else { "mogelijk" }.into();
                row["citaat"] = quote.clone().into();
                self.found.insert(item.number.clone());
                self.matches.retain(|known| known.number != item.number);
                self.matches.push(Match {
                    number: item.number.clone(),
                    is_sure,
                    quote,
                    criterion: criterion.into(),
                });
                if is_sure { &mut sure } else { &mut unsure }.push(row);
            }
            self.helper.has_read(read, chosen, &self.matches);
        }
        let mut result = json!({
            "gelezen": read,
            "totaal": total,
            "voldoet": sure,
            "mogelijk": unsure,
        });
        if total > all {
            result["zonder_tekst"] = (total - all).into();
        }
        if read < chosen {
            result["let_op"] = format!("Gestopt na {read} van {chosen}.").into();
        } else if chosen < all {
            let which = if best_first {
                "beste kandidaten"
            } else {
                "nieuwste"
            };
            let best = format!("Alleen de {read} {which} van de {all} teksten zijn gelezen.");
            result["let_op"] = best.into();
        }
        Ok(result)
    }

    fn themes(&self) -> Found {
        let themes = self.store.themes()?;
        let rows = themes.iter().map(|theme| {
            json!({
                "nummer": theme.id,
                "titel": theme.title,
                "beschrijving": theme.description,
                "vaardigheden": theme.skills.join(","),
                "aan": theme.is_active,
            })
        });
        let rows: Vec<Value> = rows.collect();
        Ok(json!({"totaal": rows.len(), "resultaten": rows}))
    }

    /// Only a proposal: the user decides (spec 089, F5).
    fn propose_theme(&mut self, values: &Values) -> Found {
        let codes = values.text("vaardigheden").unwrap_or_default();
        let codes = codes.to_uppercase();
        let codes = codes.split(|letter: char| !letter.is_alphanumeric());
        let codes: Vec<&str> = codes.filter(|code| !code.is_empty()).collect();
        let known: Vec<&str> = self.skills.iter().map(|skill| skill.code).collect();
        let wrong: Vec<&str> = codes
            .iter()
            .copied()
            .filter(|code| !known.contains(code))
            .collect();
        if !wrong.is_empty() || codes.is_empty() {
            let wrong = if codes.is_empty() {
                "geen".into()
            } else {
                wrong.join(", ")
            };
            let known = known.join(", ");
            let problem = format!("Onbekende vaardigheden: {wrong}. Kies uit {known}.");
            return Err(problem.into());
        }
        let replaces = values.number("vervangt");
        if let Some(theme) = replaces
            && self.store.themes()?.iter().all(|known| known.id != theme)
        {
            let problem =
                format!("Er is geen thema met nummer {theme}. Gebruik een nummer uit lees_themas.");
            return Err(problem.into());
        }
        let is_removal = values.text("verwijderen") == Some("ja");
        if is_removal && replaces.is_none() {
            return Err("Geef bij verwijderen het nummer van het thema (vervangt).".into());
        }
        let text = |key| values.text(key).unwrap_or_default().to_string();
        let draft = ThemeDraft {
            title: text("titel"),
            description: text("beschrijving"),
            skills: codes.into_iter().map(Into::into).collect(),
            is_active: true,
        };
        self.proposals.push(ThemeProposal {
            draft: draft.checked(self.skills)?,
            replaces,
            is_removal,
            is_saved: false,
        });
        Ok(json!({
            "voorstel": self.proposals.len(),
            "let_op": "Het voorstel staat op een kaart onder je antwoord. Het is nog niet \
                       bewaard: de gebruiker klikt zelf op Opslaan.",
        }))
    }

    fn evaluation(&mut self, values: &Values) -> Found {
        let number = values.text("nummer").unwrap_or_default();
        let items = self.items(&Values(Map::new()))?;
        let item = items
            .iter()
            .find(|item| item.number.eq_ignore_ascii_case(number));
        let Some(item) = item else {
            return Err(format!(
                "Evaluatie {number} bestaat niet. Gebruik een nummer uit zoek_evaluaties."
            )
            .into());
        };
        self.found.insert(item.number.clone());
        let (note, general) = match item.request {
            Some(id) => (
                self.store.request_note(id)?,
                self.store.general_comments(id)?,
            ),
            None => (None, Vec::new()),
        };
        let general = general.iter().map(|comment| {
            json!({
                "door": self.author(&comment.author),
                "datum": first_letters(&comment.date, 10),
                "tekst": cut(&plain(&comment.text)),
            })
        });
        let evidence = mentions([&*item.html]).into_iter().map(|(id, name)| {
            let name = name.trim_start_matches('@');
            json!({"nummer": format!("B{}-{id}", item.student), "naam": name})
        });
        let given = item.given.iter().map(|given| {
            json!({
                "door": self.author(&given.assessor),
                "niveau": given.level,
                "datum": given.day,
                "tekst": cut(&given.text),
            })
        });
        Ok(json!({
            "nummer": item.number,
            "student": item.student_name,
            "vaardigheid": item.skill,
            "titel": item.title,
            "datum": item.day,
            "toelichting_bij_verzoek": cut(&plain(&note.unwrap_or_default())),
            "algemene_toelichtingen": general.collect::<Vec<_>>(),
            "zelfevaluatie": cut(&item.text),
            "genoemde_bewijsstukken": evidence.collect::<Vec<_>>(),
            "beoordelingen": given.collect::<Vec<_>>(),
        }))
    }

    fn feedback(&mut self, values: &Values) -> Found {
        let students = self.wanted(values.text("student"))?;
        let (by, words) = (self.person(values.text("schrijver"))?, values.words());
        let (mut rows, mut others) = (Vec::new(), Vec::new());
        for comment in self.store.comments()? {
            let text = plain(&comment.text);
            let day = first_letters(&comment.date, 10);
            if !is_wanted(&students, comment.student)
                || !by(&comment.author)
                || values.is_outside(day)
            {
                continue;
            }
            let mut row = json!({
                "nummer": format!("F{}", comment.id),
                "student": comment.student_name,
                "bewijsstuk": comment.evidence,
                "datum": day,
                "door": self.author(&comment.author),
                "tekst": texts::excerpt_of(&text, &words, 600),
            });
            if let Some(question) = comment.question.filter(|question| !question.is_empty()) {
                row["reactie_op"] = excerpt(&plain(&question), &[]).into();
            }
            if has_words(&text, &words) {
                rows.push(row);
            } else {
                others.push(row);
            }
        }
        let mut result = self.listed(&rows, values.number("bladzijde"));
        self.add_related(&mut result, values, others, &[Source::Feedback])?;
        if rows.is_empty() {
            add_hint(
                &mut result,
                "Dit is alleen de feedback bij bewijsstukken. Wat iemand bij een evaluatie \
                 schreef, staat in zoek_evaluaties.",
            );
        }
        Ok(result.into())
    }

    fn notes(&mut self, values: &Values) -> Found {
        if !self.store.uses_notes() {
            return Err(
                "De gebruiker heeft notities uitgezet in Instellingen. Zeg dat, en zoek \
                        verder in iets anders."
                    .into(),
            );
        }
        let about = values.text("over").unwrap_or_default();
        let (key, words) = (name_key(about), values.words());
        let squads = self.squads.iter();
        let squads = squads.flat_map(|squad| [&squad.full_name, &squad.display_name]);
        let names = self.students.iter().map(|row| &row.name).chain(squads);
        let is_known = names
            .map(|name| name_key(name))
            .any(|name| name.contains(&key));
        if !is_known && !key.is_empty() {
            return Err(format!(
                "Er is geen student of project dat '{about}' heet. Is het een onderwerp, zoek dan \
                 met zoekwoorden, zonder 'over'."
            )
            .into());
        }
        let found = self.store.notes()?.into_iter().filter(|note| {
            name_key(&note.names).contains(&key)
                && has_words(&note.text, &words)
                && !values.is_outside(first_letters(&note.date, 10))
        });
        let rows = found.map(|note| {
            json!({
                "nummer": format!("N{}", note.id),
                "over": note.about,
                "datum": first_letters(&note.date, 10),
                "tekst": texts::excerpt_of(&note.text, &words, 1200),
            })
        });
        let rows: Vec<Value> = rows.collect();
        let mut result = self.listed(&rows, values.number("bladzijde"));
        if rows.is_empty() {
            add_hint(
                &mut result,
                "Dit zijn alleen de losse notities. Wat de gebruiker bij een evaluatie schreef, \
                 staat in zoek_evaluaties, en bij een bewijsstuk in zoek_feedback.",
            );
        }
        Ok(result.into())
    }

    fn evidence(&mut self, values: &Values) -> Found {
        let students = self.wanted(values.text("student"))?;
        let (skill, words) = (values.text("vaardigheid"), values.words());
        let found = self.store.evidence()?.into_iter().filter(|found| {
            is_wanted(&students, found.student)
                && skill.is_none_or(|skill| found.skills.split(',').any(|code| code == skill))
        });
        let (mut rows, mut others) = (Vec::new(), Vec::new());
        for found in found {
            let fits = has_words(&format!("{} {}", found.name, found.collections), &words);
            let row = json!({
                "nummer": format!("B{}-{}", found.student, found.id),
                "student": found.student_name,
                "naam": found.name,
                "soort": found.kind,
                "vaardigheden": found.skills,
                "toegevoegd": first_letters(&found.date, 10),
            });
            if fits { &mut rows } else { &mut others }.push(row);
        }
        let mut result = self.listed(&rows, values.number("bladzijde"));
        self.add_related(&mut result, values, others, &[Source::Evidence])?;
        // The evidence of a student is only known after their page was opened once (F6).
        let known = self.store.with_evidence()?;
        let all = self.students.iter().map(|row| row.id);
        let all: Vec<i64> = all.filter(|id| is_wanted(&students, *id)).collect();
        let missing = all.iter().filter(|id| !known.contains(id)).count();
        if missing > 0 {
            let count = all.len();
            let not_looked_at = format!(
                "Van {missing} van de {count} studenten zijn de bewijsstukken nog nooit opgehaald."
            );
            result.insert("niet_bekeken".into(), not_looked_at.into());
        }
        Ok(result.into())
    }

    fn evidence_text(&mut self, values: &Values) -> Found {
        let number = values.text("nummer").unwrap_or_default().to_uppercase();
        let found = self.store.evidence()?.into_iter();
        let mut found = found.filter(|found| format!("B{}-{}", found.student, found.id) == number);
        let Some(found) = found.next() else {
            return Err(format!(
                "Bewijsstuk {number} bestaat niet. Gebruik een nummer uit zoek_bewijsstukken."
            )
            .into());
        };
        let text = self.helper.evidence_text(found.student, found.id);
        let Some(text) = text.filter(|text| !text.is_empty()) else {
            return Err("De inhoud van dit bewijsstuk kan niet worden gelezen.".into());
        };
        self.found.insert(number.clone());
        Ok(json!({
            "nummer": number,
            "student": found.student_name,
            "naam": found.name,
            "tekst": cut(&text),
        }))
    }

    fn students(&mut self, values: &Values) -> Found {
        let by = self.person(values.text("coach"))?;
        let key = |name| values.text(name).map(name_key);
        let (name, squad, guild) = (key("naam"), key("squad"), key("gilde"));
        let (semester, needs_coach) = (values.number("semester"), values.text("coach").is_some());
        let found = self.students.iter().filter(|row| {
            let squads = row.squad.as_ref().map_or(String::new(), |squad| {
                name_key(&format!(
                    "{} {} {}",
                    squad.full_name, squad.name, squad.display_name
                ))
            });
            let in_guild = |key: &String| {
                let mut guilds = row.guilds.iter().map(|member| &member.guild);
                guilds.any(|guild| {
                    name_key(&guild.code) == *key || name_key(&guild.name).contains(key)
                })
            };
            name.as_ref()
                .is_none_or(|key| name_key(&row.name).contains(key))
                && squad.as_ref().is_none_or(|key| squads.contains(key))
                && semester.is_none_or(|semester| row.semester.map(i64::from) == Some(semester))
                && (!needs_coach || row.coach.as_ref().is_some_and(|coach| by(&coach.name)))
                && guild.as_ref().is_none_or(in_guild)
        });
        let rows = found.map(|row| {
            let guilds = row.guilds.iter().map(|member| &*member.guild.code);
            json!({
                "nummer": format!("S{}", row.id),
                "naam": row.name,
                "squad": row.squad.as_ref().map(|squad| &squad.full_name),
                "semester": row.semester,
                "gildes": guilds.collect::<Vec<_>>().join(", "),
                "coach": row.coach.as_ref().map(|coach| &coach.name),
            })
        });
        let mut rows: Vec<Value> = rows.collect();
        let total = rows.len();
        rows.truncate(MOST_STUDENTS);
        self.remember_rows(&rows);
        Ok(json!({"totaal": total, "resultaten": rows}))
    }

    fn progress(&mut self, values: &Values) -> Found {
        let wanted = self.wanted(values.text("student"))?;
        if wanted.as_ref().is_some_and(|wanted| wanted.len() > 10) {
            return Err("Dat zijn te veel studenten tegelijk; geef een volledige naam.".into());
        }
        let rows = self
            .students
            .iter()
            .filter(|row| is_wanted(&wanted, row.id));
        let rows = rows.map(|row| {
            let cells = &row.progress.cells;
            let levels = cells.iter().map(|cell| {
                let levels = cell.evaluations.iter();
                // "1/2" was read as "1 of 2".
                let levels = levels.map(|evaluation| format!("niveau {}", evaluation.level));
                let levels = levels.collect::<Vec<_>>().join(", daarna ");
                let levels = if levels.is_empty() {
                    "nog geen"
                } else {
                    &levels
                };
                (cell.skill.code.to_string(), Value::from(levels))
            });
            let open = cells.iter().filter_map(|cell| {
                let pending = cell.pending.as_ref()?;
                Some(format!("{}: {}", cell.skill.code, pending.submitted_to()))
            });
            json!({
                "nummer": format!("S{}", row.id),
                "naam": row.name,
                "semester": row.semester,
                "behaald": levels.collect::<Map<_, _>>(),
                "open": open.collect::<Vec<_>>(),
            })
        });
        let rows: Vec<Value> = rows.collect();
        self.remember_rows(&rows);
        Ok(json!({"totaal": rows.len(), "resultaten": rows}))
    }

    fn drafts(&mut self, values: &Values) -> Found {
        let students = self.wanted(values.text("student"))?;
        let found = self
            .store
            .drafts()?
            .into_iter()
            .filter(|draft| match &draft.student {
                Some((id, _)) => is_wanted(&students, *id),
                None => students.is_none(),
            });
        let rows = found.map(|draft| {
            let student = draft.student.map_or("onbekend".into(), |(_, name)| name);
            json!({
                "nummer": format!("E{}-{}", draft.request, draft.skill),
                "student": student,
                "vaardigheid": draft.skill,
                "niveau": draft.level,
                "tekst": texts::excerpt_of(&draft.text, &[], 600),
            })
        });
        let rows: Vec<Value> = rows.collect();
        Ok(self.listed(&rows, None).into())
    }
}

fn lef(skills: &[Skill], values: &Values) -> Found {
    let code = values.text("vaardigheid").unwrap_or_default();
    let level = values
        .number("niveau")
        .and_then(|level| u8::try_from(level).ok());
    let Some(text) = level.and_then(|level| level_text(code, level)) else {
        return Err("Er zijn alleen LEF-teksten voor niveau 1 tot en met 4.".into());
    };
    let skill = skills.iter().find(|skill| skill.code == code);
    let name = skill.map_or("", |skill| skill.name);
    Ok(json!({
        "vaardigheid": format!("{code} ({name})"),
        "niveau": level,
        "tekst": cut(&format!("{}\n{}", text.title, plain_text(&text.text))),
    }))
}

fn checked_value(key: &str, value: &Value, rule: &Value) -> Result<Value, Refused> {
    let text = match value {
        Value::String(text) => text.trim().into(),
        value => value.to_string(),
    };
    if rule["type"] == "integer" {
        #[expect(clippy::cast_possible_truncation, reason = "2.0 is 2")]
        let number = value.as_f64().map(|number| number as i64);
        let number = number.or_else(|| text.parse().ok());
        return Ok(number
            .ok_or(format!("'{key}' moet een getal zijn."))?
            .into());
    }
    if let Some(choices) = rule["enum"].as_array()
        && !choices.contains(&text.as_str().into())
    {
        let choices = choices.iter().filter_map(Value::as_str);
        let choices = choices.collect::<Vec<_>>().join(", ");
        return Err(format!("'{key}' moet een van deze zijn: {choices}.").into());
    }
    if matches!(key, "vanaf" | "tot_en_met") {
        let day: Result<Date, _> = text.parse();
        let day = day.map_err(|_| format!("'{key}' moet een datum zijn als JJJJ-MM-DD."))?;
        return Ok(day.to_string().into());
    }
    Ok(text.into())
}

fn is_wanted(students: &Option<HashSet<i64>>, student: i64) -> bool {
    students
        .as_ref()
        .is_none_or(|wanted| wanted.contains(&student))
}

fn add_hint(result: &mut Map<String, Value>, hint: &str) {
    let known = result
        .get("let_op")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let hint = format!("{known} {hint}");
    result.insert("let_op".into(), hint.trim().into());
}

fn plain(html: &str) -> String {
    plain_text(&rich_text(html))
}

/// One item per request and skill.
fn grouped(found: impl Iterator<Item = SearchedEvaluation>) -> Vec<Item> {
    let mut items: Vec<Item> = Vec::new();
    let mut places = HashMap::new();
    for found in found {
        let (evaluation, html) = (found.written.evaluation, found.written.text);
        let number = match evaluation.request_id {
            Some(request) => format!("E{request}-{}", evaluation.skill),
            None => format!("L{}", evaluation.id),
        };
        let place = *places.entry(number.clone()).or_insert_with(|| {
            items.push(Item {
                number,
                student: found.student,
                student_name: found.student_name,
                skill: evaluation.skill,
                title: evaluation.request_title.unwrap_or_default(),
                day: String::new(),
                html: String::new(),
                text: String::new(),
                given: Vec::new(),
                request: evaluation.request_id,
            });
            items.len() - 1
        });
        let item = &mut items[place];
        let (day, text) = (first_letters(&evaluation.date, 10), plain(&html));
        if evaluation.kind == Kind::SelfEvaluation {
            (item.text, item.html) = (text, html);
            if item.day.is_empty() {
                item.day = day.into();
            }
        } else {
            item.day = day.into();
            item.given.push(Given {
                assessor: evaluation.assessor.unwrap_or_default(),
                level: evaluation.level,
                day: day.into(),
                text,
            });
        }
    }
    items
}
