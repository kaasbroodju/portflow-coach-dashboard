//! The parts of the overview and of the page with evaluations, and the settings about them.
//! Translated from tests/test_overview_parts.py, test_evaluations_parts.py, test_beeswarm.py,
//! test_workload.py, test_table_columns.py and test_settings_sections.py.

use domain::{LaidOutPage, PageLayout, PagePart};

use super::*;

const ALL: [&str; 4] = ["compact", "table", "swarm", "week_chart"];
pub const LISTS: [&str; 2] = ["to_review", "colleague"];
const PERIOD: &str = "1 september 2026 – 31 januari 2027";

pub fn show_parts(database: &Database, setting: &str, parts: &[&str]) {
    database.save_list(setting, parts).unwrap();
}

fn top(cx: &mut VisualTestContext, selector: &'static str) -> gpui::Pixels {
    let place = cx.debug_bounds(selector);
    place.unwrap_or_else(|| panic!("no {selector}")).top()
}

fn tall(cx: &mut VisualTestContext) {
    cx.simulate_resize(size(px(1500.), px(2600.)));
    cx.run_until_parked();
}

#[gpui::test]
fn the_overview_shows_its_parts(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (database, ..) = with_requests(data.path());
    show_parts(&database, "overview_parts", &ALL);
    let (_, cx) = open(data.path(), false, cx);
    tall(cx);
    all_there(
        cx,
        &[
            "filterbalk",
            "kaart Voortgang",
            "compact Lotte Bakker",
            "compact 2 studenten",
            "naam Lotte Bakker",
            "kaart Evaluaties per dag",
            "kaart Evaluaties per week",
            PERIOD,
        ],
    );
    assert!(top(cx, "compact Lotte Bakker") < top(cx, "naam Lotte Bakker"));
    assert!(top(cx, "kaart Evaluaties per dag") < top(cx, "kaart Evaluaties per week"));

    // The name in the compact table is a link too.
    click(cx, "compact Lotte Bakker");
    assert!(is_there(cx, "niveau OC"));
}

#[gpui::test]
fn the_filters_are_about_every_part(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (database, ..) = with_requests(data.path());
    show_parts(&database, "overview_parts", &ALL);
    let (_, cx) = open(data.path(), false, cx);
    tall(cx);
    // Searching is only for the detailed table.
    cx.simulate_keystrokes("secondary-k");
    cx.simulate_input("sem");
    cx.run_until_parked();
    assert!(!is_there(cx, "naam Lotte Bakker"));
    assert!(is_there(cx, "compact Lotte Bakker") && is_there(cx, "compact 2 studenten"));
}

#[gpui::test]
fn a_kind_can_be_left_out_of_the_charts(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (database, ..) = with_requests(data.path());
    show_parts(&database, "overview_parts", &["week_chart"]);
    {
        let (_, cx) = open(data.path(), false, cx);
        tall(cx);
        assert!(
            is_there(cx, "staaf W6 2"),
            "one to me and one to a colleague"
        );
        click(cx, "soort ingediend bij collega (?)");
        assert!(is_there(cx, "staaf W6 1"));
    }
    let hidden = own_database(data.path()).setting("week_chart_hidden");
    assert!(hidden.is_some(), "remembered");
}

#[gpui::test]
fn everything_can_be_off(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (database, ..) = with_requests(data.path());
    show_parts(&database, "overview_parts", &[]);
    show_parts(&database, "evaluations_parts", &[]);
    let (_, cx) = open(data.path(), false, cx);
    assert!(is_there(cx, "alles uit") && !is_there(cx, "filterbalk"));
    click(cx, "Instellingen › Overzicht");
    assert!(is_there(cx, "Evaluaties per dag (beeswarm)"), "unfolded");
    click(cx, "Evaluaties");
    assert!(is_there(cx, "alles uit") && !is_there(cx, "wie"));
    assert!(is_there(cx, "2 te beoordelen"), "the number in the menu");
}

#[gpui::test]
fn the_page_with_evaluations_shows_its_parts(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (database, ..) = with_requests(data.path());
    {
        let (_, cx) = open(data.path(), false, cx);
        tall(cx);
        click(cx, "Evaluaties");
        all_there(
            cx,
            &[
                PERIOD,
                "wie",
                "kaart Evaluaties per week",
                "kaart Mijn werkvoorraad",
                "Te beoordelen door mij · 2",
            ],
        );
        assert!(!is_there(cx, "kaart Voortgang"), "off by itself");
    }
    show_parts(&database, "evaluations_parts", &["workload", "to_review"]);
    let (_, cx) = open(data.path(), false, cx);
    click(cx, "Evaluaties");
    assert!(!is_there(cx, "wie"), "nothing uses it");
}

#[gpui::test]
fn the_parts_are_chosen_and_moved_in_the_settings(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    with_requests(data.path());
    let (_, cx) = open(data.path(), false, cx);
    tall(cx);
    click(cx, "Instellingen");
    click(cx, "sectie Overzicht");
    click(cx, PagePart::CompactTable.label());
    click(cx, "omhoog Evaluaties per week");
    click(cx, "omhoog Evaluaties per week");
    click(cx, "omhoog Evaluaties per week");
    let layout = PageLayout::load(&own_database(data.path()), LaidOutPage::Overview);
    let expected = [
        PagePart::WeekChart,
        PagePart::CompactTable,
        PagePart::DetailedTable,
    ];
    assert_eq!(layout.shown(), expected);
    click(cx, "Overzicht");
    assert!(top(cx, "kaart Evaluaties per week") < top(cx, "kaart Voortgang"));
}

#[gpui::test]
fn the_columns_have_one_order_everywhere(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (database, ..) = with_requests(data.path());
    show_parts(&database, "overview_parts", &["table"]);
    let (_, cx) = open(data.path(), false, cx);
    tall(cx);
    click(cx, "Instellingen");
    click(cx, "sectie Evaluaties");
    click(cx, "kolom Semester");
    let left = |cx: &mut VisualTestContext, selector| {
        let place: Option<gpui::Bounds<gpui::Pixels>> = cx.debug_bounds(selector);
        place.unwrap_or_else(|| panic!("no {selector}")).left()
    };
    click(cx, "Overzicht");
    click(cx, "naam Lotte Bakker");
    assert!(left(cx, "niveau RE") < left(cx, "kolomkop Sem"));

    // Before the levels, also above the self-assessment.
    let mut order = own_database(data.path()).column_order();
    order.retain(|key| key != "semester");
    order.insert(0, "semester".into());
    database.save_column_order(&order).unwrap();
    click(cx, "Overzicht");
    click(cx, "naam Lotte Bakker");
    assert!(left(cx, "kolomkop Sem") < left(cx, "niveau OC"));
}

#[gpui::test]
fn the_settings_fold(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    with_requests(data.path());
    let (_, cx) = open(data.path(), false, cx);
    tall(cx);
    click(cx, "Instellingen");
    assert!(is_there(cx, PERIOD), "a summary");
    assert!(!is_there(cx, "begindatum") && !is_there(cx, "Actie nodig"));
    click(cx, "sectie Semesterperiode");
    assert!(is_there(cx, "begindatum") && !is_there(cx, PERIOD));
    click(cx, "sectie Automatisch verversen");
    assert!(is_there(cx, "begindatum") && is_there(cx, "interval"));
    click(cx, "Alles dichtklappen");
    assert!(!is_there(cx, "begindatum") && !is_there(cx, "interval"));
    click(cx, "Alles openklappen");
    assert!(is_there(cx, "begindatum") && is_there(cx, "interval"));
    // Opens with everything folded again.
    click(cx, "Overzicht");
    click(cx, "Instellingen");
    assert!(!is_there(cx, "begindatum"));

    click(cx, "Overzicht");
    click(cx, "semesterperiode aanpassen");
    assert!(is_there(cx, "begindatum"));
}

#[gpui::test]
fn a_missing_browser_needs_action(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (database, ..) = with_requests(data.path());
    database.set_setting("login_browser", "edge").unwrap();
    let (_, cx) = open(data.path(), false, cx);
    click(cx, "Instellingen");
    assert!(is_there(cx, "Actie nodig") && is_there(cx, "inlogbrowser"));
    click(cx, "sectie Inloggen bij Portflow");
    assert!(is_there(cx, "Edge is niet gevonden"));
}

/// Translated from tests/test_colour_scheme.py and tests/test_submitted_to.py.
#[gpui::test]
fn the_colours_of_the_tables_are_chosen(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (database, ..) = with_requests(data.path());
    show_parts(&database, "overview_parts", &["table"]);
    let (_, cx) = open(data.path(), false, cx);
    tall(cx);
    click(cx, "Filters");
    all_there(cx, &["0 evaluaties", "ingediend bij collega"]);
    let width = |cx: &mut VisualTestContext| cx.debug_bounds("cel 0 OC").unwrap().size.width;
    let before = width(cx);

    click(cx, "Instellingen");
    click(cx, "sectie Kleuren in de tabellen");
    click(cx, "HCAI: peilmomenten");
    click(cx, "Overzicht");
    all_there(cx, &["1e peilmoment", "ingediend bij mij"]);
    assert!(!is_there(cx, "0 evaluaties"));
    assert!(width(cx) > before, "a place per moment");
    // The choice for another scheme stays.
    database.save_colours_off(&["n0".into()]).unwrap();
    click(cx, "Instellingen");
    click(cx, "Overzicht");
    click(cx, "1e peilmoment");
    assert_eq!(database.colours_off(), ["n0", "pm1"]);

    click(cx, "Instellingen");
    click(cx, "sectie Kleuren in de tabellen");
    click(cx, "Geen kleuren");
    click(cx, "Kleuren voor ingediend");
    click(cx, "achtergrond van ingediend bij mij");
    click(cx, "kleur #ebebeb");
    let colours = domain::SubmittedColours::load(&database);
    assert_eq!(colours.me.background, "#ebebeb");
    click(cx, "Standaardkleuren");
    assert_eq!(
        domain::SubmittedColours::load(&database),
        Default::default()
    );
    click(cx, "Overzicht");
    assert!(!is_there(cx, "ingediend bij mij"), "no legend");
}

/// Translated from tests/test_my_assessments.py.
#[gpui::test]
fn what_the_user_gave(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (database, _, sem) = with_requests(data.path());
    {
        let (_, cx) = open(data.path(), false, cx);
        tall(cx);
        click(cx, "Mijn beoordelingen");
        all_there(cx, &["totaal 1", "geweigerd 0", "blok OC · 1"]);
        // The mouse on the flow from the skill to the asked level.
        let chart = cx.debug_bounds("diagram").unwrap();
        let node = cx.debug_bounds("blok OC · 1").unwrap();
        let on_flow = point(chart.left() + chart.size.width * 0.3, node.center().y);
        cx.simulate_mouse_move(on_flow, None, Modifiers::none());
        assert!(is_there(cx, "OC · gevraagd 2: 1"));
        click(cx, "naar semesterperiode");
        assert!(is_there(cx, "begindatum"));
    }
    // Of an earlier semester.
    let evaluation = evaluation(
        "BD",
        "2020-03-01",
        3,
        "Lang geleden",
        Some(("1", "Marieke Ploeg")),
    );
    fetched(&database, sem, vec![evaluation]);
    let (_, cx) = open(data.path(), false, cx);
    click(cx, "Mijn beoordelingen");
    assert!(is_there(cx, "totaal 1"));
    click(cx, "Alles");
    assert!(is_there(cx, "totaal 2"));
    assert!(domain::shows_all_assessments(&database), "remembered");
}
