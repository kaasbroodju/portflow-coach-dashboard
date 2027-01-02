//! Translated from tests/test_ask.py: `TestFunctions`, `TestJudging` and `TestHarness`, with a fake
//! model. All names are invented.

pub(super) mod data;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use domain::{LEF, ThemeProposal};
use serde_json::{Value, json};

use super::tools::short_enough;
use super::*;
use data::{FakeStore, TODAY};

type Judge = dyn Fn(&str, &str) -> Judgment;

/// A model that gives these messages one by one, and the last one again and again.
struct FakeHelper {
    answers: Vec<Value>,
    turns: RefCell<Vec<(Vec<Value>, usize)>>,
    judge: Box<Judge>,
    evidence: Option<&'static str>,
    has_vectors: bool,
    most_texts: usize,
    stops_after: Option<usize>,
    read: Cell<usize>,
    steps: RefCell<Vec<SearchStep>>,
}

impl Default for FakeHelper {
    fn default() -> Self {
        Self {
            answers: Vec::new(),
            turns: RefCell::default(),
            judge: Box::new(|_, _| judgment(Verdict::No, "")),
            evidence: None,
            has_vectors: false,
            most_texts: usize::MAX,
            stops_after: None,
            read: Cell::new(0),
            steps: RefCell::default(),
        }
    }
}

fn judgment(verdict: Verdict, quote: &str) -> Judgment {
    Judgment {
        verdict,
        quote: quote.into(),
    }
}

impl Helper for FakeHelper {
    fn next(&self, messages: &[Value], functions: &[Value]) -> Result<Value, OllamaError> {
        let mut turns = self.turns.borrow_mut();
        turns.push((messages.to_vec(), functions.len()));
        let place = turns.len().min(self.answers.len()) - 1;
        Ok(self.answers[place].clone())
    }
    fn judge(&self, criterion: &str, text: &str) -> Result<Judgment, OllamaError> {
        Ok((self.judge)(criterion, text))
    }
    fn evidence_text(&self, student: i64, evidence: i64) -> Option<String> {
        let text = self.evidence?;
        Some(format!("{text} {student}-{evidence}"))
    }
    fn query_vector(&self, _: &str) -> Option<(String, Vec<f32>)> {
        self.has_vectors.then(|| ("m".into(), vec![1.]))
    }
    fn how_many(&self, texts: usize, _: bool) -> Result<usize, OllamaError> {
        Ok(texts.min(self.most_texts))
    }
    fn is_stopped(&self) -> bool {
        self.stops_after == Some(self.read.get())
    }
    fn looks_up(&self, _: &str) {}
    fn looked_up(&self, step: SearchStep) {
        self.steps.borrow_mut().push(step);
    }
    fn has_read(&self, read: usize, _: usize, _: &[Match]) {
        self.read.set(read);
    }
}

fn call_with(store: &FakeStore, helper: &FakeHelper, name: &str, values: &Value) -> Value {
    let mut tools = Tools::new(store, helper, &LEF, TODAY).unwrap();
    tools.call(name, values).unwrap()
}

fn call(name: &str, values: &Value) -> Value {
    call_with(&FakeStore::new(), &FakeHelper::default(), name, values)
}

fn numbers_in<'a>(result: &'a Value, list: &str) -> Vec<&'a str> {
    let rows = result[list].as_array().expect(list);
    rows.iter()
        .map(|row| row["nummer"].as_str().unwrap())
        .collect()
}

fn found(name: &str, values: &Value) -> Vec<String> {
    let result = call(name, values);
    let numbers = numbers_in(&result, "resultaten").into_iter();
    numbers.map(Into::into).collect()
}

fn contains(result: &Value, key: &str, part: &str) {
    let text = result[key].as_str().unwrap_or_default();
    assert!(text.contains(part), "{part} in {result}");
}

#[test]
fn own_assessments_of_a_skill() {
    let result = call(
        "zoek_evaluaties",
        &json!({"vaardigheid": "RE", "beoordelaar": "ik"}),
    );
    let numbers = numbers_in(&result, "resultaten");
    assert_eq!(
        numbers,
        ["E104-RE", "E101-RE", "E103-RE", "E102-RE"],
        "newest first"
    );
    assert_eq!(result["totaal"], 4);
}

#[test]
fn words_period_level_and_status() {
    let found = |values: Value| found("zoek_evaluaties", &values);
    assert_eq!(
        found(json!({"zoekwoorden": "korthagen, starr"})),
        ["E105-RE", "E101-RE", "E103-RE"]
    );
    assert_eq!(
        found(json!({"student": "sem", "vanaf": "2026-11-01"})),
        ["E120-KPM"]
    );
    assert_eq!(
        found(json!({"student": "sem", "tot_en_met": "2026-09-30"})),
        ["E119-KPM"]
    );
    assert_eq!(found(json!({"student": "daan", "niveau": 2})), ["E107-PL"]);
    assert_eq!(
        found(json!({"student": "daan", "niveau": "2"})),
        ["E107-PL"]
    );
    for status in [
        json!({"status": "wacht op mij"}),
        json!({"status": "wacht op mij", "beoordelaar": "ik"}),
    ] {
        assert_eq!(found(status), ["E111-SW", "E110-PL"]);
    }
}

#[test]
fn one_evaluation_completely() {
    let result = call("lees_evaluatie", &json!({"nummer": "e101-re"}));
    let given = &result["beoordelingen"][0];
    assert_eq!(given["tekst"], "Ga dieper in op wat dit over jou zegt.");
    assert_eq!(given["door"], "ik (de gebruiker)");
    let general = &result["algemene_toelichtingen"][0];
    assert_eq!(general["tekst"], "Een duidelijke stap vooruit.");
    let evidence = json!([{"nummer": "B1-501", "naam": "Retro sprint 3"}]);
    assert_eq!(result["genoemde_bewijsstukken"], evidence);
}

#[test]
fn feedback() {
    let result = call(
        "zoek_feedback",
        &json!({"schrijver": "ik", "zoekwoorden": "testen"}),
    );
    assert_eq!(numbers_in(&result, "resultaten"), ["F302"]);
    let question = &result["resultaten"][0]["reactie_op"];
    assert_eq!(question, "Zijn mijn tests zo voldoende?");
    let nothing = call("zoek_feedback", &json!({"zoekwoorden": "paard"}));
    contains(&nothing, "let_op", "Niets gevonden");
    contains(&nothing, "let_op", "zoek_evaluaties");
}

#[test]
fn notes() {
    assert_eq!(
        found("zoek_notities", &json!({"over": "horizon"})),
        ["N1", "N2"]
    );
    let elsewhere = call("zoek_notities", &json!({"over": "Sem"}));
    contains(&elsewhere, "let_op", "zoek_feedback");
    let mut off = FakeStore::new();
    off.uses_notes = false;
    let off = call_with(&off, &FakeHelper::default(), "zoek_notities", &json!({}));
    contains(&off, "fout", "uitgezet");
}

#[test]
fn evidence() {
    let result = call("zoek_bewijsstukken", &json!({"zoekwoorden": "database"}));
    assert_eq!(numbers_in(&result, "resultaten"), ["B2-502"]);
    contains(&result, "niet_bekeken", "3 van de 6");

    let read = json!({"nummer": "b2-502"});
    contains(
        &call("lees_bewijsstuk", &read),
        "fout",
        "kan niet worden gelezen",
    );
    let helper = FakeHelper {
        evidence: Some("inhoud van"),
        ..FakeHelper::default()
    };
    let result = call_with(&FakeStore::new(), &helper, "lees_bewijsstuk", &read);
    assert_eq!(result["tekst"], "inhoud van 2-502");
    let other = call("lees_bewijsstuk", &json!({"nummer": "B1-502"}));
    contains(&other, "fout", "bestaat niet");
}

#[test]
fn students_levels_lef_and_drafts() {
    let squad = json!({"squad": "lantaarn"});
    assert_eq!(found("zoek_studenten", &squad), ["S6", "S4", "S5"]);
    let of_me = json!({"coach": "ik", "semester": 3});
    assert_eq!(found("zoek_studenten", &of_me), ["S1", "S2", "S3"]);
    let result = call("lees_voortgang", &json!({"student": "Daan Mol"}));
    let levels = &result["resultaten"][0]["behaald"];
    assert_eq!(levels["PL"], "niveau 1, daarna niveau 2");
    assert_eq!(levels["BD"], "nog geen");
    let result = call("lees_voortgang", &json!({"student": "Bram"}));
    let open = json!(["PL: ingediend bij jou"]);
    assert_eq!(result["resultaten"][0]["open"], open);
    let lef = call("lees_lef", &json!({"vaardigheid": "RE", "niveau": 2}));
    assert_eq!(lef["vaardigheid"], "RE (Reflecteren)");
    assert!(lef["tekst"].as_str().unwrap().len() > 100);
    let start = call("lees_lef", &json!({"vaardigheid": "RE", "niveau": 0}));
    contains(&start, "fout", "niveau 1 tot en met 4");
    assert_eq!(found("zoek_concepten", &json!({})), ["E110-PL"]);
}

#[test]
fn a_mistake_gives_a_message() {
    for (name, values, expected) in [
        ("verwijder_notitie", json!({}), "bestaat niet"),
        (
            "zoek_evaluaties",
            json!({"vaardigheid": "XX"}),
            "een van deze",
        ),
        (
            "zoek_evaluaties",
            json!({"kleur": "rood"}),
            "kent 'kleur' niet",
        ),
        (
            "zoek_evaluaties",
            json!({"student": "Piet"}),
            "Geen student",
        ),
        ("zoek_evaluaties", json!({"niveau": "twee"}), "een getal"),
        ("zoek_notities", json!({"vanaf": "gisteren"}), "JJJJ-MM-DD"),
        (
            "zoek_notities",
            json!({"over": "opdrachtgever"}),
            "zoekwoorden",
        ),
        ("lees_evaluatie", json!({}), "heeft nog nodig: nummer"),
        ("zoek_evaluaties", json!("geen object"), "object"),
    ] {
        contains(&call(name, &values), "fout", expected);
    }
    let empty = json!({"student": "", "niveau": null});
    assert_eq!(
        call("zoek_evaluaties", &empty)["totaal"],
        13,
        "as if they were not there"
    );
}

#[test]
fn a_page_at_a_time() {
    let mut store = FakeStore::new();
    store.add_notes(17);
    let page = |page| {
        let values = json!({"over": "horizon", "bladzijde": page});
        call_with(&store, &FakeHelper::default(), "zoek_notities", &values)
    };
    let (first, second) = (page(1), page(2));
    assert_eq!(first["totaal"], 19);
    assert_eq!(numbers_in(&first, "resultaten").len(), 15);
    contains(&first, "let_op", "bladzijde 2");
    assert_eq!(numbers_in(&second, "resultaten").len(), 4);
    assert!(second["let_op"].is_null());
    assert!(numbers_in(&page(3), "resultaten").is_empty());
}

#[test]
fn a_shortened_result_says_so() {
    let rows = (0..50).map(|id| json!({"nummer": format!("N{id}"), "tekst": "é".repeat(100)}));
    let rows: Vec<Value> = rows.collect();
    let text = short_enough(json!({"totaal": 50, "resultaten": rows}), 2000);
    assert!(text.chars().count() <= 2000);
    let result: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(result["totaal"], 50);
    assert!((1..20).contains(&numbers_in(&result, "resultaten").len()));
    contains(&result, "ingekort", "weggelaten");
    let text = short_enough(json!({"tekst": "é".repeat(3000)}), 2000);
    assert!(text.ends_with("… (ingekort)"));
}

fn reflections(helper: &FakeHelper) -> Value {
    let values = json!({"criterium": "Korthagen", "vaardigheid": "RE", "beoordelaar": "ik"});
    call_with(&FakeStore::new(), helper, "beoordeel_teksten", &values)
}

#[test]
fn a_yes_needs_a_literal_quote() {
    let helper = FakeHelper {
        judge: Box::new(|criterion, text| {
            assert_eq!(criterion, "Korthagen");
            if text.contains("Korthagen") {
                judgment(Verdict::Yes, "\"volgens de  cirkel van Korthagen\"")
            } else if text.contains("vijf fasen") {
                judgment(Verdict::Yes, "dit staat er niet")
            } else {
                judgment(Verdict::No, "")
            }
        }),
        ..FakeHelper::default()
    };
    let result = reflections(&helper);
    assert_eq!(numbers_in(&result, "voldoet"), ["E101-RE"]);
    assert_eq!(
        result["voldoet"][0]["citaat"],
        "volgens de cirkel van Korthagen"
    );
    assert_eq!(numbers_in(&result, "mogelijk"), ["E102-RE"]);
    assert_eq!(result["mogelijk"][0]["citaat"], "");
    assert_eq!(
        (&result["gelezen"], &result["totaal"]),
        (&json!(4), &json!(4))
    );
}

#[test]
fn stopping_keeps_what_was_read() {
    let helper = FakeHelper {
        stops_after: Some(2),
        ..FakeHelper::default()
    };
    let result = reflections(&helper);
    assert_eq!(result["gelezen"], 2);
    assert_eq!(result["let_op"], "Gestopt na 2 van 4.");
}

#[test]
fn the_user_chooses_when_there_are_many_texts() {
    let mut store = FakeStore::new();
    store.add_evaluations(25);
    let read = |store: &FakeStore, most_texts| {
        let helper = FakeHelper {
            most_texts,
            ..FakeHelper::default()
        };
        let values = json!({"criterium": "x", "vaardigheid": "FO"});
        call_with(store, &helper, "beoordeel_teksten", &values)
    };
    assert_eq!(read(&store, usize::MAX)["gelezen"], 25);
    let best = read(&store, MANY_TEXTS);
    assert_eq!(best["gelezen"], 20);
    contains(&best, "let_op", "20 nieuwste van de 25");
    store.order = vec!["E101-RE"];
    let best = read(&store, MANY_TEXTS);
    contains(&best, "let_op", "20 beste kandidaten van de 25");
}

fn asks(name: &str, values: &Value) -> Value {
    let call = json!({"function": {"name": name, "arguments": values}});
    json!({"role": "assistant", "content": "", "tool_calls": [call]})
}

fn says(text: &str) -> Value {
    json!({"role": "assistant", "content": text})
}

fn run_with(
    store: &FakeStore,
    mut helper: FakeHelper,
    answers: Vec<Value>,
    tokens: usize,
) -> (Answer, FakeHelper) {
    helper.answers = answers;
    let mut tools = Tools::new(store, &helper, &LEF, TODAY).unwrap();
    let answer = answer("vraag", &mut tools, &[], tokens).unwrap();
    drop(tools);
    (answer, helper)
}

fn run(answers: Vec<Value>) -> (Answer, FakeHelper) {
    run_with(&FakeStore::new(), FakeHelper::default(), answers, 16384)
}

fn about_horizon() -> Value {
    asks("zoek_notities", &json!({"over": "Horizon"}))
}

fn last_message(helper: &FakeHelper, turn: usize) -> String {
    let turns = helper.turns.borrow();
    let message = turns[turn].0.last().unwrap();
    message["content"].as_str().unwrap().into()
}

#[test]
fn searches_and_then_answers() {
    let text = "Er zijn twee notities [N1] en [N2].";
    let (answer, helper) = run(vec![about_horizon(), says(text)]);
    let expected = Answer {
        text: text.into(),
        numbers: vec!["N1".into(), "N2".into()],
        ended_itself: true,
    };
    assert_eq!(answer, expected);
    let step = &helper.steps.borrow()[0];
    assert_eq!((&*step.function, step.total), ("zoek_notities", Some(2)));
    assert_eq!(step.values, [("over".into(), "Horizon".into())]);
    assert!(last_message(&helper, 1).contains("Standup liep uit"));
}

#[test]
fn the_instruction_has_the_day_and_the_semester() {
    let (_, helper) = run(vec![says("ok")]);
    let turns = helper.turns.borrow();
    let (messages, functions) = &turns[0];
    assert_eq!(*functions, 13);
    let text = messages[0]["content"].as_str().unwrap();
    assert!(text.contains(
        "Vandaag is het 2026-12-17. Dit semester loopt van 2026-09-01 tot en met 2027-01-31."
    ));
    assert!(text.contains("OC = Overzicht creëren, KO = Kritisch oordelen"));
}

#[test]
fn numbers_that_were_made_up_are_left_out() {
    let (answer, _) = run(vec![
        about_horizon(),
        says("Zie [N1], [N99], [N1] en [E101-RE]."),
    ]);
    assert_eq!(answer.numbers, ["N1"]);
}

#[test]
fn a_mistake_goes_back_to_the_model() {
    let unknown = asks("zoek_alles", &json!({}));
    let (answer, helper) = run(vec![unknown, about_horizon(), says("[N1]")]);
    assert!(last_message(&helper, 1).contains("bestaat niet"));
    assert!(helper.steps.borrow()[0].has_failed);
    assert_eq!(answer.numbers, ["N1"]);
}

#[test]
fn values_as_text() {
    let call = asks("zoek_notities", &json!("{\"over\": \"Horizon\"}"));
    assert_eq!(run(vec![call, says("[N2]")]).0.numbers, ["N2"]);
}

#[test]
fn the_same_call_twice_ends_the_search() {
    let (answer, helper) = run(vec![about_horizon(), about_horizon(), says("[N1]")]);
    assert!(!answer.ended_itself);
    assert_eq!(answer.text, "[N1]");
    assert_eq!(
        helper.turns.borrow().last().unwrap().1,
        0,
        "no functions any more"
    );
    assert!(last_message(&helper, 2).starts_with("Zoek niet verder."));
}

#[test]
fn at_most_so_many_steps() {
    let calls = (0..30).map(|id| asks("zoek_notities", &json!({"zoekwoorden": format!("w{id}")})));
    let (answer, helper) = run(calls.collect());
    assert_eq!(helper.turns.borrow().len(), MOST_STEPS + 1);
    assert_eq!(helper.steps.borrow().len(), MOST_STEPS);
    assert!(!answer.ended_itself);
}

#[test]
fn an_empty_answer_is_asked_again() {
    let (answer, helper) = run(vec![says(""), says("Niets gevonden.")]);
    assert_eq!(answer.text, "Niets gevonden.");
    assert_eq!(
        last_message(&helper, 1),
        "Geef nu je antwoord in het Nederlands."
    );
}

#[test]
fn the_results_fit_in_the_model() {
    let mut store = FakeStore::new();
    store.add_notes(60);
    let page = |page| {
        asks(
            "zoek_notities",
            &json!({"over": "Horizon", "bladzijde": page}),
        )
    };
    let answers = vec![page(1), page(2), page(3), page(4), says("klaar")];
    let (_, helper) = run_with(&store, FakeHelper::default(), answers, 4096);
    let turns = helper.turns.borrow();
    let results = turns
        .last()
        .unwrap()
        .0
        .iter()
        .filter(|message| message["role"] == "tool");
    let letters = results.map(|message| message["content"].as_str().unwrap().chars().count());
    assert!(letters.sum::<usize>() < 4096 * LETTERS_PER_TOKEN);
}

#[test]
fn texts_that_fit_are_in_the_answer() {
    let helper = FakeHelper {
        judge: Box::new(|_, text| {
            let fits = text.contains("Korthagen");
            judgment(
                if fits { Verdict::Yes } else { Verdict::No },
                "cirkel van Korthagen",
            )
        }),
        ..FakeHelper::default()
    };
    let call = asks(
        "beoordeel_teksten",
        &json!({"criterium": "K", "beoordelaar": "ik"}),
    );
    let answers = vec![call, says("Eén reflectie.")];
    let (answer, helper) = run_with(&FakeStore::new(), helper, answers, 16384);
    assert_eq!(answer.numbers, ["E101-RE"]);
    assert_eq!(helper.steps.borrow()[0].read, Some(10));
}

#[test]
fn the_conversation_goes_along() {
    let helper = FakeHelper {
        answers: vec![says("Zie [N4].")],
        ..FakeHelper::default()
    };
    let store = FakeStore::new();
    let mut tools = Tools::new(&store, &helper, &LEF, TODAY).unwrap();
    tools.remember(["N4".to_string()]);
    let message = |is_ai, text: &str| AiMessage {
        is_ai,
        text: text.into(),
    };
    let earlier = [message(false, "eerder"), message(true, "antwoord")];
    let found = answer("vraag", &mut tools, &earlier, 16384).unwrap();
    assert_eq!(found.numbers, ["N4"]);
    let turns = helper.turns.borrow();
    let said = turns[0].0.iter().skip(1);
    let said: Vec<Value> = said.cloned().collect();
    let expected = [
        json!({"role": "user", "content": "eerder"}),
        json!({"role": "assistant", "content": "antwoord"}),
        json!({"role": "user", "content": "vraag"}),
    ];
    assert_eq!(said, expected);
}

#[test]
fn the_answer_about_one_text() {
    let question = JudgeQuestion::new("STARR", "Mijn situatie");
    assert!(question.question.ends_with("Zelfevaluatie:\nMijn situatie"));
    let order: Vec<&String> = question.format["properties"]
        .as_object()
        .unwrap()
        .keys()
        .collect();
    assert_eq!(
        order,
        ["citaat", "uitkomst"],
        "the quote before the verdict"
    );
    let read = |answer| JudgeQuestion::read(answer);
    let yes = read("{\"citaat\": \"Mijn\", \"uitkomst\": \"ja\"}");
    assert_eq!(yes, Ok(judgment(Verdict::Yes, "Mijn")));
    assert_eq!(read("{}"), Ok(judgment(Verdict::No, "")));
    assert!(read("geen json").is_err());
}

#[test]
fn the_best_are_read_first_and_none_is_skipped() {
    let mut store = FakeStore::new();
    store.order = vec!["E103-RE", "E102-RE"];
    let read = Rc::new(RefCell::new(Vec::new()));
    let reading = read.clone();
    let judge = move |_: &str, text: &str| {
        reading.borrow_mut().push(text.to_string());
        Judgment {
            verdict: Verdict::No,
            quote: String::new(),
        }
    };
    let helper = FakeHelper {
        judge: Box::new(judge),
        ..FakeHelper::default()
    };
    let values = json!({"criterium": "STARR-methode", "vaardigheid": "RE"});
    let result = call_with(&store, &helper, "beoordeel_teksten", &values);
    assert_eq!(result["gelezen"], result["totaal"]);
    assert!(read.borrow()[0].contains("STARR"));
}

#[test]
fn related_results_are_marked_and_keep_to_the_filters() {
    let mut store = FakeStore::new();
    store.order = vec!["F303", "F302", "E101-RE"];
    let helper = FakeHelper {
        has_vectors: true,
        ..FakeHelper::default()
    };
    let values = json!({"zoekwoorden": "foute gegevens", "schrijver": "ik"});
    let result = call_with(&store, &helper, "zoek_feedback", &values);
    assert_eq!(result["totaal"], 0);
    // F303 is of a colleague.
    assert_eq!(numbers_in(&result, "verwant"), ["F302"]);
    contains(&result, "let_op", "niet letterlijk");
}

#[test]
fn without_vectors_there_are_no_related_results() {
    let mut store = FakeStore::new();
    store.order = vec!["F302"];
    let values = json!({"zoekwoorden": "bestaat niet"});
    let result = call_with(&store, &FakeHelper::default(), "zoek_feedback", &values);
    assert!(result.get("verwant").is_none());
}

fn proposes(values: &Value) -> (Value, Vec<ThemeProposal>) {
    let (store, helper) = (FakeStore::new(), FakeHelper::default());
    let mut tools = Tools::new(&store, &helper, &LEF, TODAY).unwrap();
    let result = tools.call("stel_thema_voor", values).unwrap();
    (result, tools.proposals().to_vec())
}

#[test]
fn proposes_a_theme_without_saving_it() {
    let themes = call("lees_themas", &json!({}));
    assert_eq!(themes["resultaten"][0]["nummer"], 3);
    let values = json!({"titel": "APA", "beschrijving": "Bronnen", "vaardigheden": "jko, oc",
                        "vervangt": 3});
    let (result, proposals) = proposes(&values);
    contains(&result, "let_op", "nog niet");
    assert_eq!(proposals[0].draft.skills, ["OC", "JKO"]);
    assert_eq!(proposals[0].replaces, Some(3));
    assert!(!proposals[0].is_saved);
}

#[test]
fn a_wrong_proposal_goes_back_to_the_model() {
    for (key, value, problem) in [
        ("vaardigheden", json!("XX"), "XX"),
        ("vervangt", json!(9), "nummer 9"),
        ("verwijderen", json!("ja"), "vervangt"),
    ] {
        let mut values = json!({"titel": "t", "beschrijving": "b", "vaardigheden": "OC"});
        values[key] = value;
        let (result, proposals) = proposes(&values);
        contains(&result, "fout", problem);
        assert!(proposals.is_empty());
    }
}
