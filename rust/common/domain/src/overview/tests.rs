//! Translated from tests/test_overview_pages.py (`TestStudentTable`), test_simple_start.py,
//! test_filters_remembered.py, test_own_guilds.py and test_student_guilds.py, as far as they are
//! about what the overview shows. All names are invented.

use std::collections::HashMap;

use jiff::civil::date;

use super::*;
use crate::{ColumnDetails, ColumnKind, Direction, Evaluation, Kind, LEF, Rules, Student};

const USER: &str = "Marieke Ploeg";

fn person(name: &str) -> Person {
    let first_name = name.split(' ').next().unwrap().into();
    let name = name.into();
    Person {
        id: 0,
        name,
        first_name,
    }
}

fn guild(id: i64, code: &str, name: &str) -> Guild {
    let (code, name) = (code.into(), name.into());
    let colour = "#123456".into();
    Guild {
        id,
        code,
        name,
        colour,
    }
}

fn front_end() -> Guild {
    guild(1, "FE", "Front-end gilde")
}

fn security() -> Guild {
    guild(2, "CS", "Cyber security gilde")
}

fn squad(id: i64, number: &str, name: &str, display_name: &str) -> Squad {
    Squad {
        id,
        name: name.into(),
        full_name: format!("{number} {name}").trim().into(),
        display_name: display_name.into(),
    }
}

fn track(id: i64, code: &str, position: i64) -> Choice {
    Choice {
        id,
        code: code.into(),
        description: String::new(),
        position,
    }
}

fn own_column(id: i64, code: &str, name: &str, kind: ColumnKind) -> CustomColumn {
    let details = ColumnDetails {
        code: code.into(),
        name: name.into(),
        description: String::new(),
        kind,
    };
    CustomColumn {
        id,
        details,
        choices: vec![],
    }
}

/// `levels` holds the skill and the level of every evaluation that counts.
fn student(id: i64, name: &str, semester: Option<u8>, levels: &[(&str, &str)]) -> StudentRow {
    let period = Period::running_semester(date(2026, 11, 9));
    let evaluations: Vec<Evaluation> = levels
        .iter()
        .map(|(skill, level)| Evaluation {
            id: 0,
            skill: (*skill).into(),
            kind: Kind::Assessed,
            level: Some((*level).into()),
            date: "2026-10-01".into(),
            assessor: Some("Gerrit Gilde".into()),
            request_id: None,
            request_title: None,
            request_status: None,
            open_reviewers: vec![],
        })
        .collect();
    let about = Student {
        semester,
        start_date: None,
        end_date: None,
        has_access: true,
    };
    let rules = Rules::new(&LEF, period, [], None, None);
    StudentRow {
        id,
        name: name.into(),
        semester,
        squad: None,
        squad_role: None,
        track: None,
        tribe: None,
        guilds: vec![],
        coach: None,
        is_linked: true,
        has_access: true,
        is_hidden: false,
        progress: rules.progress(about, &evaluations),
        custom: HashMap::new(),
    }
}

fn member(guild: Guild, master: Option<&str>) -> StudentGuild {
    let master = master.map(person);
    StudentGuild { guild, master }
}

/// Six students: in two projects, on internship, without a project, unassigned and stopped.
fn overview() -> Overview {
    let horizon = squad(4, "04", "Horizon", "Zorg - Horizon (04)");
    let compass = squad(5, "05", "Kompas", "");
    let stopped = squad(6, "", "(Gestopt)", "");
    let internship = track(8, "Stage", 1);
    let open = track(9, "OP", 0);
    let mut students = vec![
        student(1, "anna de Boer", Some(3), &[("OC", "1")]),
        student(2, "Bram Visser", Some(3), &[("OC", "1"), ("OC", "2")]),
        student(3, "Çelik Aydin", Some(5), &[("OC", "2")]),
        student(4, "Daan Smit", Some(4), &[]),
        student(5, "Eva Bos", None, &[]),
        student(6, "Fem Kuiper", Some(2), &[]),
    ];
    students[0].squad = Some(compass.clone());
    students[1].squad = Some(horizon.clone());
    students[5].squad = Some(stopped.clone());
    students[2].track = Some(internship.clone());
    students[1].track = Some(open.clone());
    students[0].coach = Some(person(USER));
    students[1].coach = Some(person("Carla Coach"));
    students[0].guilds = vec![
        member(security(), Some("Gerrit Gilde")),
        member(front_end(), Some("marieke  ploeg")),
    ];
    for row in &mut students[1..4] {
        row.guilds = vec![member(front_end(), Some("Gerrit Gilde"))];
    }
    students[5].guilds = vec![member(security(), None)];
    Overview {
        students,
        user: Some(USER.into()),
        own_guilds: vec![front_end()],
        guilds: vec![security(), front_end()],
        squads: vec![stopped, horizon, compass],
        tracks: vec![open, internship],
        tribes: vec![],
        custom_columns: vec![own_column(3, "AW", "Aanwezigheid", ColumnKind::Percentage)],
    }
}

fn names(overview: &Overview, filters: Filters, search: &str) -> Vec<String> {
    let students = overview.shown(&filters, search).into_iter();
    students
        .map(|row| row.name.split(' ').next().unwrap().into())
        .collect()
}

fn titles(overview: &Overview, grouping: Grouping) -> Vec<(String, usize)> {
    let students = overview.students.iter().collect();
    let groups = overview.groups(students, grouping, Sort::default());
    let groups = groups.into_iter();
    groups
        .map(|group| (group.title.unwrap_or_default(), group.students.len()))
        .collect()
}

fn sorted(overview: &Overview, sort: Sort) -> Vec<i64> {
    let students = overview.students.iter().collect();
    let groups = overview.groups(students, Grouping::None, sort);
    groups[0].students.iter().map(|row| row.id).collect()
}

fn by(key: SortKey) -> Sort {
    Sort::default().clicked(key)
}

#[test]
fn filters_on_who() {
    let mut overview = overview();
    overview.students[1].is_hidden = true;
    let names = |who| {
        let filters = Filters {
            who,
            ..Filters::default()
        };
        names(&overview, filters, "").join(" ")
    };
    assert_eq!(names(Who::NotHidden), "anna Çelik Daan Eva Fem");
    assert_eq!(names(Who::Everyone), "anna Bram Çelik Daan Eva Fem");
    assert_eq!(names(Who::Shared), names(Who::Everyone));
    assert_eq!(names(Who::Coached), "anna");
    assert_eq!(names(Who::GuildMastered), "anna");
    assert_eq!(names(Who::OwnGuild(1)), "anna Bram Çelik Daan");
    assert!(!overview.is_all_hidden());
    overview
        .students
        .iter_mut()
        .for_each(|row| row.is_hidden = true);
    assert!(overview.is_all_hidden());
}

#[test]
fn an_unknown_user_coaches_nobody() {
    for user in [None, Some(" ".to_string())] {
        let mut overview = overview();
        overview.user = user;
        overview.students[3].coach = Some(person(" "));
        let filters = Filters {
            who: Who::Coached,
            ..Filters::default()
        };
        assert!(overview.shown(&filters, "").is_empty());
    }
}

#[test]
fn the_choices_of_who() {
    let overview = overview();
    let labels: Vec<_> = overview
        .who_choices(StudentTable::Overview)
        .into_iter()
        .map(|choice| choice.1)
        .collect();
    assert_eq!(
        labels,
        [
            "Alle studenten",
            "Alle studenten die ik niet heb verborgen",
            "Mijn coachstudenten",
            "Studenten van wie ik gildemeester ben",
            "Alle studenten in mijn Front-end gilde",
            "Alle studenten van wie ik het portfolio kan zien",
        ]
    );
}

#[test]
fn the_other_filters_go_together() {
    let overview = overview();
    let all = Filters::default;
    let semester = Some(3);
    assert_eq!(
        names(&overview, Filters { semester, ..all() }, ""),
        ["anna", "Bram"]
    );
    let (squad, track, guild) = (Some(5), Some(8), Some(2));
    assert_eq!(names(&overview, Filters { squad, ..all() }, ""), ["anna"]);
    assert_eq!(names(&overview, Filters { track, ..all() }, ""), ["Çelik"]);
    assert_eq!(
        names(&overview, Filters { guild, ..all() }, ""),
        ["anna", "Fem"]
    );
    let both = Filters {
        semester,
        guild,
        ..all()
    };
    assert_eq!(names(&overview, both, ""), ["anna"]);
    let with_signal = Filters {
        with_signal: true,
        ..all()
    };
    let expected = overview
        .students
        .iter()
        .filter(|row| !row.progress.signals.is_empty());
    assert_eq!(overview.shown(&with_signal, "").len(), expected.count());
    assert!(overview.shown(&with_signal, "").len() < overview.students.len());
}

#[test]
fn searches_on_name_project_and_guild() {
    let overview = overview();
    let found = |search| names(&overview, Filters::default(), search).join(" ");
    assert_eq!(found(" VISSER "), "Bram");
    assert_eq!(found("çelik"), "Çelik");
    assert_eq!(found("zorg - hor"), "Bram");
    assert_eq!(found("cyber"), "anna Fem");
    assert_eq!(found("bestaat niet"), "");
}

#[test]
fn groups_by_project_with_the_special_ones_last() {
    let overview = overview();
    let expected = [
        ("Zorg - Horizon (04)", 1),
        ("Kompas", 1),
        ("(Gestopt)", 1),
        ("(Stage)", 1),
        ("Zonder project", 1),
        ("Nog in te delen", 1),
    ];
    let expected = expected.map(|(title, count)| (title.to_string(), count));
    assert_eq!(titles(&overview, Grouping::Squad), expected);
}

#[test]
fn groups_by_the_other_values() {
    let overview = overview();
    let titles = |grouping| {
        let groups = titles(&overview, grouping).into_iter();
        let groups = groups.map(|(title, count)| format!("{title}: {count}"));
        groups.collect::<Vec<_>>().join(", ")
    };
    assert_eq!(
        titles(Grouping::Track),
        "OP: 1, Stage: 1, Zonder invulling: 3, Nog in te delen: 1"
    );
    assert_eq!(
        titles(Grouping::Semester),
        "Semester 2: 1, Semester 3: 2, Semester 4: 1, Semester 5: 1, Nog in te delen: 1"
    );
    // Anna is in both of her guilds.
    assert_eq!(titles(Grouping::Guild), "CS: 2, FE: 4, Nog in te delen: 1");
    assert_eq!(titles(Grouping::None), ": 6");
}

#[test]
fn a_group_has_its_own_colour_and_full_name() {
    let overview = overview();
    let groups = overview.groups(
        overview.students.iter().collect(),
        Grouping::Guild,
        Sort::default(),
    );
    assert_eq!(groups[0].subtitle, "Cyber security gilde");
    assert_eq!(groups[0].colour.as_deref(), Some("#123456"));
    assert_eq!(groups[2].subtitle, "Semester of gilde nog invullen");
    assert_eq!(groups[2].colour, None);
}

#[test]
fn does_not_group_as_long_as_nobody_is_assigned() {
    let mut overview = Overview {
        students: vec![student(1, "Anna de Boer", None, &[])],
        ..Overview::default()
    };
    assert_eq!(overview.standard_grouping(), Grouping::None);
    overview.students[0].semester = Some(2);
    assert_eq!(overview.standard_grouping(), Grouping::Squad);
}

#[test]
fn sorts_on_any_column() {
    let overview = overview();
    assert_eq!(sorted(&overview, Sort::default()), [1, 2, 3, 4, 5, 6]);
    // The number of evaluations, then the highest level, then the name.
    let skill = by(SortKey::Skill(0));
    assert_eq!(sorted(&overview, skill), [4, 5, 6, 1, 3, 2]);
    let again = skill.clicked(SortKey::Skill(0));
    assert_eq!(sorted(&overview, again), [2, 3, 1, 4, 5, 6]);
    assert_eq!(again.clicked(SortKey::Skill(0)), skill);
    // Without a value comes last.
    let semester = by(SortKey::Column(Column::Semester));
    assert_eq!(sorted(&overview, semester), [6, 1, 2, 4, 3, 5]);
    assert!(by(SortKey::Name).is_descending);
}

#[test]
fn numbers_in_an_own_column_sort_by_size() {
    let mut overview = overview();
    for (row, value) in overview.students.iter_mut().zip(["100", "9", "75"]) {
        row.custom.insert(3, CustomValue::Text(value.into()));
    }
    let sort = by(SortKey::Column(Column::Custom(3)));
    assert_eq!(sorted(&overview, sort), [2, 3, 1, 4, 5, 6]);
}

#[test]
fn an_empty_column_shows_only_when_the_user_wants_it() {
    let mut overview = overview();
    let none = HashMap::new();
    let standard = [
        Column::Levels,
        Column::Custom(3),
        Column::Guild,
        Column::Squad,
        Column::GuildMaster,
    ];
    assert_eq!(
        overview.columns(StudentTable::Overview, &none, &[]),
        standard
    );
    let choices = HashMap::from([
        ("semester".to_string(), true),
        ("role".to_string(), true),
        ("coach".to_string(), true),
        ("guild".to_string(), false),
        ("custom:3".to_string(), false),
    ]);
    let chosen = [
        Column::Levels,
        Column::Squad,
        Column::Semester,
        Column::Role,
        Column::Coach,
        Column::GuildMaster,
    ];
    assert_eq!(
        overview.columns(StudentTable::Overview, &choices, &[]),
        chosen
    );
    overview.students.retain(|row| row.id == 5);
    assert_eq!(
        overview.columns(StudentTable::Overview, &none, &[]),
        [Column::Levels, Column::Custom(3)]
    );
}

/// Spec 087.
#[test]
fn the_project_has_no_column_when_it_is_the_header_of_the_group() {
    let overview = overview();
    let has_project = |table, choices: &HashMap<String, bool>, grouping| {
        let columns = overview.columns_in_groups(table, choices, &[], grouping);
        columns.contains(&Column::Squad) || columns.contains(&Column::SquadFull)
    };
    let none = HashMap::new();
    let table = StudentTable::Overview;
    assert!(!has_project(table, &none, Grouping::Squad));
    assert!(has_project(table, &none, Grouping::None));
    assert!(has_project(table, &none, Grouping::Semester));
    let chosen = HashMap::from([("squad".to_string(), true)]);
    assert!(has_project(table, &chosen, Grouping::Squad));
    // There the project is changed in its cell.
    assert!(has_project(StudentTable::List, &none, Grouping::Squad));
}

/// Translated from tests/test_table_columns.py (specs 068 and 082).
#[test]
fn the_user_decides_the_order_of_the_columns() {
    let overview = overview();
    let table = StudentTable::Evaluations;
    let keys = |columns: Vec<Column>| -> Vec<String> {
        columns
            .into_iter()
            .map(|column| column.key(table))
            .collect()
    };
    let standard = [
        "levels",
        "custom:3",
        "guild",
        "squad",
        "semester",
        "role",
        "coach",
        "coach_full",
        "guild_master",
        "guild_master_full",
        "track",
        "tribe",
    ];
    assert_eq!(keys(overview.all_columns(table)), standard);

    let order = overview.moved_column(Column::Levels, Direction::Down, &[]);
    let order = overview.moved_column(Column::Levels, Direction::Down, &order);
    assert_eq!(order[..4], ["custom:3", "guild", "levels", "squad"]);
    let up = overview.moved_column(Column::Custom(3), Direction::Up, &order);
    assert_eq!(up, order, "it is the first one");

    let off = |key: &str| (key.to_string(), false);
    let choices = HashMap::from([off("levels"), off("guild"), off("semester")]);
    let shown = keys(overview.columns(table, &choices, &order));
    assert_eq!(shown, ["custom:3", "levels", "squad", "guild_master"]);

    let without_own: Vec<String> = order.into_iter().skip(1).collect();
    let columns = overview.ordered_columns(table, &without_own);
    assert_eq!(columns.last(), Some(&Column::Custom(3)), "a new column");
}

#[test]
fn what_the_columns_show() {
    let overview = overview();
    let text = |row: usize, column| overview.students[row].text(column).unwrap_or_default();
    assert_eq!(text(0, Column::Guild), "CS, FE");
    assert_eq!(text(0, Column::GuildMaster), "Gerrit, marieke");
    assert_eq!(
        text(0, Column::GuildMasterFull),
        "Gerrit Gilde, marieke  ploeg"
    );
    assert_eq!(text(0, Column::Coach), "Marieke");
    assert_eq!(text(1, Column::Squad), "Zorg - Horizon (04)");
    assert_eq!(text(2, Column::Squad), "(Stage)");
    assert_eq!(text(3, Column::Squad), "");
    assert_eq!(overview.column_title(Column::Custom(3)), "AW");
}

#[test]
fn keeps_only_the_choices_that_differ() {
    let overview = overview();
    let filters = Filters {
        who: Who::OwnGuild(1),
        semester: Some(3),
        guild: Some(2),
        with_signal: true,
        grouping: Some(Grouping::None),
        ..Filters::default()
    };
    let saved = filters.changed();
    assert_eq!(saved.len(), 5);
    assert_eq!(Filters::from_saved(&saved, &overview), filters);
    assert!(Filters::default().changed().is_empty());
    // The standard grouping is not a choice, so it changes along with the students.
    let grouping = Some(Grouping::Squad);
    let standard = Filters {
        grouping,
        ..Filters::default()
    };
    assert_eq!(standard.valid(&overview), Filters::default());
}

#[test]
fn a_choice_that_is_gone_becomes_the_standard() {
    let overview = overview();
    let saved = [
        ("wie", "gilde-7"),
        ("semester", "9"),
        ("project", "77"),
        ("gilde", "2"),
        ("groep", "beroepsrol"),
        ("aansporen", "nee"),
        ("onbekend", "1"),
    ];
    let saved = saved.map(|(key, value)| (key.to_string(), value.to_string()));
    let filters = Filters::from_saved(&saved.into(), &overview);
    let guild = Some(2);
    let expected = Filters {
        guild,
        ..Filters::default()
    };
    assert_eq!(filters, expected);
}

#[test]
fn columns_of_the_student_list() {
    let mut overview = overview();
    overview.students[1].is_linked = false;
    overview.students[2].has_access = false;
    let columns = overview.columns(StudentTable::List, &HashMap::new(), &[]);
    assert_eq!(columns[..2], [Column::Semester, Column::SquadFull]);
    assert_eq!(columns.last(), Some(&Column::Custom(3)));
    let off = HashMap::from([("squadrole".to_string(), false)]);
    assert!(
        !overview
            .columns(StudentTable::List, &off, &[])
            .contains(&Column::Role)
    );
    let text = |row: usize, column| overview.students[row].text(column).unwrap_or_default();
    assert_eq!(text(0, Column::SquadFull), "05 Kompas");
    assert_eq!(text(2, Column::SquadFull), "(Stage)");
    let portflow = [0, 1, 2].map(|row| text(row, Column::Portflow));
    assert_eq!(
        portflow,
        ["Gekoppeld", "Niet gekoppeld", "Portfolio niet gedeeld"]
    );
}

#[test]
fn only_hidden_students_and_the_counts() {
    let mut overview = overview();
    overview.students[4].is_hidden = true;
    let filters = Filters {
        who: Who::OnlyHidden,
        ..Filters::default()
    };
    let shown = overview.shown(&filters, "");
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].name, "Eva Bos");
    assert_eq!(Filters::from_saved(&filters.changed(), &overview), filters);
    let counts = overview
        .counts()
        .map(|count| (count.value, count.needs_attention));
    assert_eq!(counts, [(6, false), (1, false), (3, true)]);
}

/// Translated from tests/test_make_me.py.
#[test]
fn offers_to_become_guild_master_without_replacing_anyone() {
    let mut overview = overview();
    let mut offer = |own: &[Guild], guilds: &[(Guild, Option<&str>)]| {
        overview.own_guilds = own.to_vec();
        let mut row = overview.students[4].clone();
        let guilds = guilds.iter();
        row.guilds = guilds
            .map(|(guild, master)| member(guild.clone(), *master))
            .collect();
        overview.guild_master_offer(&row).map(|offer| offer.text())
    };
    let (own, other) = (front_end(), security());
    let becomes = Some("Maak mij gildemeester van FE".to_string());
    let joins = Some("Koppel aan FE, met mij als gildemeester".to_string());
    let taken = (other.clone(), Some("X"));
    let one = [own.clone()];
    assert_eq!(offer(&one, &[taken.clone(), (own.clone(), None)]), becomes);
    assert_eq!(offer(&one, std::slice::from_ref(&taken)), joins);
    assert_eq!(offer(&one, &[]), joins);
    assert_eq!(offer(&one, &[(own.clone(), Some("Y"))]), None);
    assert_eq!(offer(&[], &[(own.clone(), None)]), None);
    let both = [other, own.clone()];
    assert_eq!(offer(&both, &[]), None);
    assert_eq!(offer(&both, &[(own.clone(), None)]), becomes);
    overview.user = None;
    overview.own_guilds = vec![own];
    assert_eq!(overview.guild_master_offer(&overview.students[4]), None);
}

/// With a choice column "Werkplek": Bram is at the office, Daan at home. Anna and Bram are in the
/// tribe of the user, Çelik in another one.
fn with_choices() -> Overview {
    let mut overview = overview();
    let (home, office) = (track(21, "Thuis", 1), track(22, "Kantoor", 0));
    let mut workplace = own_column(4, "WP", "Werkplek", ColumnKind::Choice);
    workplace.choices = vec![office.clone(), home.clone()];
    overview.custom_columns.push(workplace);
    let mut north = track(31, "Noord", 1);
    north.description = "Tribe Noord".into();
    let south = track(32, "Zuid", 0);
    let students = &mut overview.students;
    students[1].custom.insert(4, CustomValue::Choice(office));
    students[3].custom.insert(4, CustomValue::Choice(home));
    students[0].tribe = Some(north.clone());
    students[1].tribe = Some(north.clone());
    students[2].tribe = Some(south.clone());
    overview.tribes = vec![south, north];
    overview
}

#[test]
fn filters_and_groups_on_an_own_choice_column() {
    let overview = with_choices();
    let grouping = Some(Grouping::Custom(4));
    let filters = Filters {
        custom: [(4, 21)].into(),
        grouping,
        ..Filters::default()
    };
    assert_eq!(names(&overview, filters.clone(), ""), ["Daan"]);
    let saved = filters.changed();
    assert_eq!(saved["kolom4"], "21");
    assert_eq!(saved["groep"], "kolom4");
    assert_eq!(Filters::from_saved(&saved, &overview), filters);
    let labels: Vec<_> = overview
        .groupings()
        .into_iter()
        .map(|choice| choice.1)
        .collect();
    let expected = [
        "Niet groeperen",
        "Project",
        "Tribe",
        "Invulling",
        "Semester",
        "Gilde",
        "Werkplek",
    ];
    assert_eq!(labels, expected);
    let expected = [
        ("Kantoor", 1),
        ("Thuis", 1),
        ("Niet ingevuld", 3),
        ("Nog in te delen", 1),
    ];
    let expected = expected.map(|(title, count)| (title.to_string(), count));
    assert_eq!(titles(&overview, Grouping::Custom(4)), expected);

    // The column is gone.
    let mut without = overview;
    without.custom_columns.pop();
    assert_eq!(filters.valid(&without), Filters::default());
}

#[test]
fn filters_and_groups_on_tribe() {
    let overview = with_choices();
    let filters = Filters {
        tribe: Some(32),
        ..Filters::default()
    };
    assert_eq!(filters.changed()["tribe"], "32");
    assert_eq!(names(&overview, filters, ""), ["Çelik"]);
    let expected = [
        ("Zuid", 1),
        ("Noord", 2),
        ("Zonder tribe", 2),
        ("Nog in te delen", 1),
    ];
    let expected = expected.map(|(title, count)| (title.to_string(), count));
    assert_eq!(titles(&overview, Grouping::Tribe), expected);
    let none = HashMap::new();
    let standard = overview.columns(StudentTable::Overview, &none, &[]);
    assert!(!standard.contains(&Column::Tribe));
    let all = overview.all_columns(StudentTable::Overview);
    assert_eq!(all.last(), Some(&Column::Tribe));
}

#[test]
fn everyone_in_the_tribe_of_the_user() {
    let mut overview = with_choices();
    let tribes = |overview: &Overview| {
        let choices = overview.who_choices(StudentTable::Overview);
        let coached = choices.iter().position(|choice| choice.0 == Who::Coached);
        let tribes = choices.into_iter().enumerate().skip(coached.unwrap() + 1);
        let tribes = tribes.take_while(|(_, (who, _))| matches!(who, Who::OwnTribe(_)));
        tribes.map(|(_, choice)| choice).collect::<Vec<_>>()
    };
    let label = |text: &str| text.to_string();
    let own = Who::OwnTribe(31);
    let expected = [(own, label("Alle studenten in mijn tribe"))];
    assert_eq!(tribes(&overview), expected);
    let filters = Filters {
        who: own,
        ..Filters::default()
    };
    assert_eq!(names(&overview, filters.clone(), ""), ["anna", "Bram"]);
    assert_eq!(Filters::from_saved(&filters.changed(), &overview), filters);

    overview.students[2].coach = Some(person(USER));
    let expected = [
        (
            Who::OwnTribe(32),
            label("Alle studenten in mijn tribe Zuid"),
        ),
        (own, label("Alle studenten in mijn tribe Noord")),
    ];
    assert_eq!(tribes(&overview), expected);
    for row in &mut overview.students {
        row.tribe = None;
    }
    assert_eq!(tribes(&overview), []);
}
