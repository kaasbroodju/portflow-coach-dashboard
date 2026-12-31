//! Translated from tests/test_overview_pages.py (TestGuilds, TestSemesters, TestProjects),
//! test_management_bar.py and test_guild_colors.py. All names are invented.

use super::*;

const LEF_COLOURS: [(&str, &str); 9] = [
    ("UX", "#880E4F"),
    ("BIT", "#9A7300"),
    ("CS", "#085308"),
    ("CI", "#59C759"),
    ("FE", "#D35400"),
    ("BE", "#B71C1C"),
    ("AI", "#4B0082"),
    ("GD", "#8950C7"),
    ("TI", "#001F3F"),
];

fn student(semester: Option<i64>, squad: Option<i64>, guilds: &[i64]) -> ListedStudent {
    ListedStudent {
        name: "Sem Bakker".into(),
        semester,
        squad,
        guilds: guilds.into(),
    }
}

fn guild(code: &str, name: &str, role: &str) -> GuildDetails {
    GuildDetails {
        code: code.into(),
        name: name.into(),
        role_name: role.into(),
        description: String::new(),
        colour: DEFAULT_GUILD_COLOUR.into(),
    }
}

fn stored<T>(id: i64, item: T) -> Stored<T> {
    Stored { id, item }
}

/// Five students: two without a squad, one without a guild and one without a semester.
fn lists() -> Lists {
    let empty = Lists::default();
    let semester = empty.check_semester(None, "3", [""; 4]).unwrap();
    let squad = empty.check_squad(None, "1", "Verzonnen project", "", "");
    Lists {
        students: vec![
            student(Some(3), Some(1), &[1]),
            student(Some(3), Some(1), &[1]),
            student(Some(4), Some(1), &[1]),
            student(Some(3), None, &[1, 2]),
            student(None, None, &[]),
        ],
        semesters: vec![stored(1, semester)],
        guilds: vec![
            stored(1, guild("FE", "Front-end gilde", "Front-end developer")),
            stored(2, guild("UX", "UX gilde", "UX designer")),
        ],
        squads: vec![stored(1, squad.unwrap())],
        ..Lists::default()
    }
}

/// Number, label and whether it needs attention.
fn shown(counts: [Count; 3]) -> [(usize, &'static str, bool); 3] {
    counts.map(|count| (count.value, count.label, count.needs_attention))
}

#[test]
fn counts_per_page() {
    let lists = lists();
    let semesters = lists.counts(ListKind::Semesters);
    assert_eq!(semesters[0].active, Some(2));
    assert_eq!(
        shown(semesters),
        [
            (1, "semester", false),
            (4, "studenten", false),
            (1, "zonder semester", true)
        ]
    );
    assert_eq!(
        shown(lists.counts(ListKind::Guilds)),
        [
            (2, "gildes", false),
            (4, "studenten", false),
            (1, "zonder gilde", true)
        ]
    );
    assert_eq!(
        shown(lists.counts(ListKind::Squads)),
        [
            (1, "actief project", false),
            (3, "studenten", false),
            (2, "zonder project", true)
        ]
    );
}

#[test]
fn attention_only_above_zero() {
    let mut lists = lists();
    lists.students.truncate(3);
    let missing = &lists.counts(ListKind::Squads)[2];
    assert_eq!((missing.value, missing.needs_attention), (0, false));
}

#[test]
fn open_ict_guilds_have_their_lef_colour() {
    let guilds = open_ict(ListKind::Guilds);
    let colours: Vec<_> = guilds
        .iter()
        .map(|item| match item {
            ListItem::Guild(guild) => (&*guild.code, &*guild.colour),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(colours, LEF_COLOURS);
    let ListItem::Guild(front_end) = &guilds[4] else {
        panic!()
    };
    assert_eq!(front_end.name, "Front-end gilde");
    assert_eq!(front_end.role_name, "Front-end developer");
}

#[test]
fn open_ict_semesters() {
    let semesters = open_ict(ListKind::Semesters);
    assert_eq!(semesters.len(), 8);
    let semester = |number: usize| match &semesters[number - 1] {
        ListItem::Semester(semester) => semester,
        other => panic!("{other:?}"),
    };
    let three = Semester {
        number: 3,
        osiris_code: "TICT-OV2SE3-26".into(),
        min_level: "4 op 2, 6 op 1".into(),
        kpm_level: "Minimaal KPM op 1".into(),
        mastery: "Probleemgericht".into(),
    };
    assert_eq!(*semester(3), three);
    assert_eq!(semester(6).osiris_code, "TICT-OV3SE6-26");
    let last = semester(8);
    assert_eq!((&*last.min_level, &*last.kpm_level), ("", "BOKSA"));
    let phases = [2, 3, 7, 8].map(|number| semester(number).phase().name());
    assert_eq!(
        phases,
        ["Propedeuse", "Hoofdfase", "Hoofdfase", "Afstudeerfase"]
    );
}

#[test]
fn open_ict_squads() {
    let squads = open_ict(ListKind::Squads);
    let squads: Vec<_> = squads
        .iter()
        .map(|item| match item {
            ListItem::Squad(squad) => squad,
            other => panic!("{other:?}"),
        })
        .collect();
    let numbers: Vec<_> = squads.iter().filter_map(|s| s.number.as_deref()).collect();
    assert_eq!((numbers.len(), numbers[0], numbers[18]), (19, "01", "20"));
    assert!(!numbers.contains(&"09"));
    let two = squads[1];
    assert_eq!(two.full_name(), "02 Gamified Learning");
    assert_eq!(two.client, "Condor Arnhem OT");
    assert_eq!(two.display_name, "Condor - Gamified learning (02)");
    assert_eq!(two.initials(), "GL");
    // One word: "Beheerteam".
    assert_eq!(squads[3].initials(), "BE");
}

#[test]
fn checks_a_semester() {
    let lists = lists();
    for number in ["0", "9", "drie", "", "-3", "+4"] {
        let error = lists.check_semester(None, number, [""; 4]).unwrap_err();
        assert!(error.contains("1 tot en met 8"), "{number}");
    }
    let error = lists.check_semester(None, "3", [""; 4]).unwrap_err();
    assert_eq!(error, "Semester 3 bestaat al.");
    assert!(lists.check_semester(Some(1), "3", [""; 4]).is_ok());
    let semester = lists.check_semester(None, " 4 ", ["", "8 op 2,\n 2 op 1 ", "", ""]);
    assert_eq!(semester.unwrap().min_level, "8 op 2, 2 op 1");
}

#[test]
fn checks_a_guild() {
    let lists = lists();
    let error = |guild| lists.check_guild(None, &guild).unwrap_err();
    for code in ["F", "FRON", "F1", "", "É"] {
        assert!(
            error(guild(code, "X", "Y")).contains("2 of 3 letters"),
            "{code}"
        );
    }
    assert_eq!(error(guild("BE", " ", "Y")), "Vul een naam in.");
    assert_eq!(error(guild("BE", "X", " ")), "Vul een beroepsrol in.");
    assert_eq!(
        error(guild("fe", "Ander", "X")),
        "Er is al een gilde met de code FE."
    );
    let red = GuildDetails {
        colour: "rood".into(),
        ..guild("BE", "X", "Y")
    };
    assert!(error(red).contains("kleur"));

    let new = GuildDetails {
        colour: "#12ab56".into(),
        ..guild("be", "Back-end  gilde ", "Back-end developer")
    };
    let new = lists.check_guild(None, &new).unwrap();
    assert_eq!(
        (&*new.code, &*new.name, &*new.colour),
        ("BE", "Back-end gilde", "#12AB56")
    );
    assert!(
        lists
            .check_guild(Some(1), &guild("FE", "Gilde front-end", "Y"))
            .is_ok()
    );
}

#[test]
fn checks_a_squad() {
    let lists = lists();
    let check = |number, name, client| lists.check_squad(None, number, name, client, "");
    for number in ["123", "a1"] {
        let error = check(number, "X", "").unwrap_err();
        assert!(error.contains("1 of 2 cijfers"), "{number}");
    }
    assert_eq!(check("", " ", "").unwrap_err(), "Vul een naam in.");
    assert_eq!(
        check("1", "Ander", "").unwrap_err(),
        "Er is al een project met nummer 01."
    );
    let game = check("21", "Spel", "Acme").unwrap();
    assert_eq!(game.display_name, "Acme - Spel (21)");
    let stage = check("", "Stage", "").unwrap();
    assert_eq!(
        (stage.number, &*stage.display_name),
        (None, "Stage"),
        "no number is fine"
    );
    let own = lists.check_squad(Some(1), "1", "Spel", "Acme", " Condor  (spel)");
    assert_eq!(own.unwrap().display_name, "Condor (spel)");
}

#[test]
fn guild_masters_of_open_ict() {
    let masters = open_ict_guild_masters();
    assert_eq!(masters.len(), 16);
    let rosa = GuildMasterPreset {
        first_name: "Rosa",
        last_name: "van Ree",
        guild: "AI",
    };
    assert!(masters.contains(&rosa));
    let known = LEF_COLOURS.map(|(code, _)| code);
    assert!(masters.iter().all(|master| known.contains(&master.guild)));
}
