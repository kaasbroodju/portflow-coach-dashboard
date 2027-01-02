//! The parts of the overview and of the page with evaluations, and the settings about them.
//! Translated from tests/test_overview_parts.py, test_evaluations_parts.py, test_beeswarm.py,
//! test_workload.py, test_table_columns.py and test_settings_sections.py.

use domain::{LaidOutPage, PageLayout, PagePart, ShownNames};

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
                "Te beoordelen door mij",
            ],
        );
        assert!(!is_there(cx, "kaart Voortgang"), "off by itself");
        let (to_me, who) = (top(cx, "Te beoordelen door mij"), top(cx, "wie"));
        assert!(to_me < who && who < top(cx, "kaart Evaluaties per week"));
    }
    show_parts(&database, "evaluations_parts", &["workload", "to_review"]);
    let (_, cx) = open(data.path(), false, cx);
    click(cx, "Evaluaties");
    assert!(!is_there(cx, "wie"), "nothing uses it");
    // In the card with the chart.
    let icon = cx.debug_bounds("semesterperiode aanpassen").unwrap();
    let title = cx.debug_bounds("kaart Mijn werkvoorraad").unwrap();
    assert!(icon.left() > title.right() && icon.center().y < title.bottom());
    assert!(is_there(cx, PERIOD));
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
        click(cx, "gebruikersmenu");
        click(cx, "Statistieken");
        all_there(
            cx,
            &["1 niveau gegeven · 1 lager", "OC 2 → 1: 1", "blok OC · 1"],
        );
        // The mouse on the flow from the skill to the asked level.
        let chart = cx.debug_bounds("diagram").unwrap();
        let node = cx.debug_bounds("blok OC · 1").unwrap();
        let on_flow = point(chart.left() + chart.size.width * 0.3, node.center().y);
        cx.simulate_mouse_move(on_flow, None, Modifiers::none());
        assert!(is_there(cx, "OC · gevraagd 2: 1"));
        click(cx, "semesterperiode aanpassen");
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
    click(cx, "gebruikersmenu");
    click(cx, "Statistieken");
    assert!(is_there(cx, "1 niveau gegeven · 1 lager"));
    click(cx, "Alles");
    assert!(is_there(
        cx,
        "2 niveaus gegeven · 1 lager · 1 zonder gevraagd niveau"
    ));
    assert!(domain::shows_all_assessments(&database), "remembered");
}

/// Translated from tests/test_hide_names.py.
#[gpui::test]
fn hides_the_names_until_the_end(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (database, ..) = with_requests(data.path());
    {
        let (_, cx) = open(data.path(), false, cx);
        tall(cx);
        assert!(is_there(cx, "naam Sem de Wit"));
        click(cx, "gebruikersmenu");
        click(cx, "Namen verbergen");
        assert!(is_there(cx, "Namen zijn verborgen"));
        assert!(!is_there(cx, "naam Sem de Wit"));
        assert!(is_there(cx, "naam Student 2"));
        // What the user writes about someone has the real name in the database.
        click(cx, "Evaluaties");
        click(cx, "verzoek BD voor mij");
        cx.run_until_parked();
        click(cx, "Namen tonen");
        assert!(!is_there(cx, "Namen zijn verborgen"));
        click(cx, "Overzicht");
        assert!(is_there(cx, "naam Sem de Wit"));
        click(cx, "gebruikersmenu");
        click(cx, "Namen verbergen");
    }
    drop(database);
    let (_, cx) = open(data.path(), false, cx);
    assert!(!is_there(cx, "Namen zijn verborgen"), "not remembered");
}

fn pass(cx: &mut VisualTestContext, milliseconds: u64) {
    let time = std::time::Duration::from_millis(milliseconds);
    cx.executor().advance_clock(time);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

/// Translated from tests/test_sidebar_collapse.py.
#[gpui::test]
fn folds_the_sidebar(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    {
        let (_, cx) = open(data.path(), false, cx);
        let width = |cx: &mut VisualTestContext| cx.debug_bounds("zijbalk").unwrap().size.width;
        assert_eq!(width(cx), px(260.));
        click(cx, "Inklappen");
        cx.simulate_mouse_move(point(px(600.), px(400.)), None, Modifiers::none());
        let is_on_its_way = |cx: &mut VisualTestContext| {
            pass(cx, 75);
            assert!(width(cx) > px(72.) && width(cx) < px(260.));
            pass(cx, 80);
        };
        is_on_its_way(cx);
        assert_eq!(width(cx), px(72.));
        let icon = cx.debug_bounds("Evaluaties").unwrap().origin;
        // Only after a moment, and on top of the page.
        cx.simulate_mouse_move(point(px(30.), px(400.)), None, Modifiers::none());
        assert_eq!(width(cx), px(72.));
        pass(cx, 210);
        is_on_its_way(cx);
        assert_eq!(width(cx), px(260.));
        assert_eq!(cx.debug_bounds("Evaluaties").unwrap().origin, icon);
        cx.simulate_mouse_move(point(px(600.), px(400.)), None, Modifiers::none());
        is_on_its_way(cx);
        assert_eq!(width(cx), px(72.));
    }
    let (_, cx) = open(data.path(), false, cx);
    let sidebar = cx.debug_bounds("zijbalk").unwrap();
    assert_eq!(sidebar.size.width, px(72.), "remembered");
    click(cx, "Uitklappen");
    pass(cx, 160);
    assert_eq!(cx.debug_bounds("zijbalk").unwrap().size.width, px(260.));
}

/// Translated from tests/test_settings_place.py.
#[gpui::test]
fn chooses_where_the_settings_are(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (_, cx) = open(data.path(), false, cx);
    tall(cx);
    let summary = "Instellingen in het gebruikersmenu rechtsboven";
    // In the sidebar, and in the menu of the user.
    let places = |cx: &mut VisualTestContext| {
        let in_sidebar = is_there(cx, "Instellingen");
        let near = |cx: &mut VisualTestContext| {
            let place = cx.debug_bounds("Instellingen");
            place.is_some_and(|place| place.left() > px(260.))
        };
        click(cx, "gebruikersmenu");
        let in_menu = near(cx);
        click(cx, "gebruikersmenu");
        (in_sidebar, in_menu)
    };
    assert_eq!(places(cx), (false, true));
    click(cx, "Instellingen");
    assert!(is_there(cx, summary));
    click(cx, "sectie Menu");
    click(cx, "in de linker navigatiekolom");
    assert_eq!(places(cx), (true, false));
    click(cx, "allebei");
    assert_eq!(places(cx), (true, true));
    click(cx, "in het gebruikersmenu rechtsboven");
    assert_eq!(places(cx), (false, true));
}

/// What goes to Portflow never has "Student 3" in it (spec 033, F7).
#[gpui::test]
fn sends_the_real_names_while_they_are_hidden(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let portflow = with_feedback();
    let (_, cx) = open_with(data.path(), true, portflow.clone(), cx);
    heighten(cx);
    let names = own_database(data.path()).for_window().unwrap();
    names.hide(true).unwrap();
    let hidden = names.shown("Sem Bakker");
    assert!(hidden.starts_with("Student "));
    click(cx, "gebruikersmenu");
    click(cx, "Namen verbergen");
    click(cx, "Feedback");
    click(cx, "feedbackverzoek Pitch");
    write_in_field_below(cx, "Kopiëren algemeen", &format!("Vraag het {hidden}"));
    click(cx, "Versturen…");
    click(cx, "Versturen");
    let sent = portflow.sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].contains("Vraag het Sem Bakker"), "{sent:?}");
}

#[gpui::test]
fn a_review_has_the_real_names_too(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (portflow, _, cx) = ready_to_send(data.path(), cx);
    click(cx, "gebruikersmenu");
    click(cx, "Namen verbergen");
    // The page starts again.
    cx.run_until_parked();
    click(cx, "niveau BD 2");
    write_in_field_below(cx, "Kopiëren BD", "Samen met Student 1");
    click(cx, DRAFT);
    click(cx, "Versturen als concept");
    let sent = sent(&portflow);
    let saved = sent.iter().find(|sent| sent.starts_with("save")).unwrap();
    assert!(!saved.contains("Student 1"), "{saved}");
    assert!(saved.contains("Samen met"), "{saved}");
}

/// The page scrolls, not the table: asked by the user on 2027-01-02.
#[gpui::test]
fn the_tables_grow_with_the_students(cx: &mut TestAppContext) {
    const COUNT: i64 = 60;
    let data = TempDir::new().unwrap();
    std::fs::create_dir_all(data.path().join("rust")).unwrap();
    let database = own_database(data.path());
    let shared = (1..=COUNT).map(|id| SharedStudent {
        portflow_id: id,
        name: format!("Verzonnen {id:02}"),
        portfolios: vec![id],
    });
    database.link_shared(&shared.collect::<Vec<_>>()).unwrap();
    show_parts(&database, "overview_parts", &["table", "compact"]);
    let (_, cx) = open(data.path(), false, cx);
    cx.simulate_resize(size(px(1280.), px(800.)));
    cx.run_until_parked();
    let compact = top(cx, "compact 60 studenten");
    assert!(compact >= px(28.) * COUNT as f32, "{compact}");
    let table = cx.debug_bounds("scrollbar-sideways").unwrap().bottom();
    let head = top(cx, "kolommen kiezen");
    assert!(table - head >= px(36.) * COUNT as f32, "{head} {table}");
    cx.simulate_event(gpui::ScrollEvent {
        position: point(px(700.), px(600.)),
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-500.))),
        ..Default::default()
    });
    cx.run_until_parked();
    assert_eq!(top(cx, "compact 60 studenten"), compact - px(500.));
}

/// Spec 087, R16: lines stay short on a large screen.
#[gpui::test]
fn lists_are_not_wider_than_needed(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    with_requests(data.path());
    let (_, cx) = open(data.path(), false, cx);
    cx.simulate_resize(size(px(2000.), px(1400.)));
    click(cx, "Feedback");
    let line = cx.debug_bounds("Afgerond").unwrap().size.width;
    assert!(line <= px(1120.), "{line}");
    assert!(line > px(1000.), "{line}");
}

/// Spec 047, F7.
#[gpui::test]
fn the_arrow_turns_as_long_as_a_round_runs(cx: &mut TestAppContext) {
    let data = TempDir::new().unwrap();
    let (database, ..) = with_requests(data.path());
    let token = "e30.eyJleHAiOjQxMDI0NDQ4MDB9.x";
    database.set_setting("portflow_token", token).unwrap();
    let (held, cx) = super::ai::open_ai(data.path(), super::ai::with_models(&[]), cx);
    assert!(!is_there(cx, "pijl draait") && !is_there(cx, "voortgang 0%"));
    let before = cx.debug_bounds("Verversen").unwrap();
    held.hold();
    click(cx, "Verversen");
    assert!(is_there(cx, "pijl draait") && is_there(cx, "voortgang 0%"));
    let during = cx.debug_bounds("Verversen").unwrap();
    assert_eq!(during, before, "nothing moves");
    held.do_it(cx);
    assert!(!is_there(cx, "pijl draait"));
}
