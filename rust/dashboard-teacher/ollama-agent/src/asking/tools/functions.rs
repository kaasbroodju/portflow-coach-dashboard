//! The functions as the model sees them. Every change of a text here needs the whole trial of spec
//! 088 again.

use domain::Skill;
use serde_json::{Map, Value, json};

const WORDS: &str =
    "zoekwoorden die letterlijk in de tekst staan; meerdere mogelijkheden scheiden met een komma";

/// The names and types of the values of each function too: `tools` checks the calls with it.
pub fn functions(skills: &[Skill]) -> Vec<Value> {
    let codes: Vec<&str> = skills.iter().map(|skill| skill.code).collect();
    let any = json!({"type": "string"});
    let skill = json!({"type": "string", "enum": codes});
    let student = text("(deel van) de naam van de student");
    let day = text("datum JJJJ-MM-DD");
    let words = text(WORDS);
    let page = number("volgende bladzijde met resultaten, begint bij 1");
    let period = [("vanaf", &day), ("tot_en_met", &day)];
    let assessor = text("wie beoordeelde: 'ik' voor de gebruiker, of een naam");
    let level = number("behaald niveau 0-4 (0 = startniveau)");
    let status = json!({"type": "string", "enum": ["beoordeeld", "wacht op mij"]});
    let of_evaluations = [
        ("vaardigheid", &skill),
        ("student", &student),
        ("beoordelaar", &assessor),
        ("niveau", &level),
        ("status", &status),
        period[0],
        period[1],
    ];
    let criterion = text(
        "waar de tekst aan moet voldoen, in de eigen woorden van de gebruiker; leg begrippen niet uit en voeg niets toe",
    );
    let person = text("'ik' of een naam");
    let guild = text("code of naam");
    let plain_number = json!({"type": "integer"});
    let evaluation = text("het nummer uit een zoekresultaat, zoals E12-RE");
    let about = text("(deel van) de naam van de student of het project");
    let evidence = text("het nummer uit zoek_bewijsstukken, zoals B3-45");
    let lef_level = number("1-4");
    let removes = json!({
        "type": "string",
        "enum": ["ja", "nee"],
        "description": "'ja' als het voorstel is om het thema bij vervangt te verwijderen",
    });
    vec![
        function(
            "zoek_studenten",
            "Zoek studenten op naam, project (squad), semester, gilde of coach.",
            &[
                ("naam", &student),
                ("squad", &any),
                ("semester", &plain_number),
                ("gilde", &guild),
                ("coach", &person),
            ],
            &[],
        ),
        function(
            "zoek_evaluaties",
            "Zoek evaluaties. Geeft per vaardigheid een stukje van de zelfevaluatie van de student en van de beoordeling. Voor een kenmerk dat niet letterlijk in de tekst hoeft te staan (een model, aanpak of onderwerp): gebruik beoordeel_teksten.",
            &[
                &of_evaluations[..],
                &[("zoekwoorden", &words), ("bladzijde", &page)],
            ]
            .concat(),
            &[],
        ),
        function(
            "beoordeel_teksten",
            "Leest zelfevaluaties van studenten één voor één en bepaalt welke aan een criterium voldoen, ook als het woord er niet letterlijk staat. Geeft ook de beoordeling van de gebruiker.",
            &[&[("criterium", &criterion)], &of_evaluations[..]].concat(),
            &["criterium"],
        ),
        function(
            "lees_evaluatie",
            "Lees één evaluatie volledig: toelichting, zelfevaluatie en beoordelingen.",
            &[("nummer", &evaluation)],
            &["nummer"],
        ),
        function(
            "zoek_feedback",
            "Zoek feedbackvragen, opmerkingen en reacties bij bewijsstukken.",
            &[
                ("student", &student),
                ("schrijver", &person),
                ("zoekwoorden", &words),
                period[0],
                period[1],
                ("bladzijde", &page),
            ],
            &[],
        ),
        function(
            "zoek_notities",
            "Zoek de notities van de gebruiker over een student of project (squad).",
            &[
                ("over", &about),
                ("zoekwoorden", &words),
                period[0],
                period[1],
                ("bladzijde", &page),
            ],
            &[],
        ),
        function(
            "zoek_bewijsstukken",
            "Zoek bewijsstukken in het portfolio van studenten, op naam van het bewijsstuk.",
            &[
                ("student", &student),
                ("vaardigheid", &skill),
                ("zoekwoorden", &words),
                ("bladzijde", &page),
            ],
            &[],
        ),
        function(
            "lees_bewijsstuk",
            "Lees de inhoud van één bewijsstuk uit Portflow.",
            &[("nummer", &evidence)],
            &["nummer"],
        ),
        function(
            "lees_voortgang",
            "De behaalde niveaus per vaardigheid en de open evaluaties van een student.",
            &[("student", &student)],
            &["student"],
        ),
        function(
            "lees_lef",
            "De letterlijke LEF-tekst (de maatstaf) van een vaardigheid op een niveau.",
            &[("vaardigheid", &skill), ("niveau", &lef_level)],
            &["vaardigheid", "niveau"],
        ),
        function(
            "zoek_concepten",
            "De eigen beoordelingen van de gebruiker die nog niet ingediend zijn.",
            &[("student", &student)],
            &[],
        ),
        function(
            "lees_themas",
            "De thema's van de gebruiker: waar die bij een vaardigheid altijd naar kijkt.",
            &[],
            &[],
        ),
        function(
            "stel_thema_voor",
            "Doe de gebruiker een voorstel voor een thema: een nieuw thema, een verbeterd thema \
             (vervangt) of een thema om te verwijderen. Er wordt niets bewaard; de gebruiker \
             beslist. Onderbouw het voorstel in je antwoord met de feedback van de gebruiker die \
             je hebt gevonden.",
            &[
                ("titel", &text("kort")),
                (
                    "beschrijving",
                    &text("waar de gebruiker naar kijkt, in diens eigen woorden"),
                ),
                (
                    "vaardigheden",
                    &text("codes gescheiden door een komma, zoals OC,JKO"),
                ),
                (
                    "vervangt",
                    &number("het nummer van een bestaand thema dat dit voorstel vervangt"),
                ),
                ("verwijderen", &removes),
            ],
            &["titel", "beschrijving", "vaardigheden"],
        ),
    ]
}

fn text(about: &str) -> Value {
    json!({"type": "string", "description": about})
}

fn number(about: &str) -> Value {
    json!({"type": "integer", "description": about})
}

fn function(name: &str, about: &str, values: &[(&str, &Value)], required: &[&str]) -> Value {
    let values = values.iter();
    let values: Map<String, Value> = values
        .map(|(name, value)| ((*name).into(), (*value).clone()))
        .collect();
    json!({"type": "function", "function": {
        "name": name,
        "description": about,
        "parameters": {"type": "object", "properties": values, "required": required},
    }})
}
