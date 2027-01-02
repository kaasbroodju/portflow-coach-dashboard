use super::*;
use crate::LEF;

const USER: i64 = 500;
const COLLEAGUE: i64 = 600;
const STUDENT: i64 = 11;

fn said(id: i64, day: &str, author: (i64, &str, &str), is_reply: bool) -> FeedbackComment {
    let (author_id, name, role) = author;
    FeedbackComment {
        is_reply,
        comment: EvidenceComment {
            id,
            text: "<p>Sterk begin</p>".into(),
            created_at: format!("{day}T11:00:00Z"),
            author_id: Some(author_id),
            author_name: name.into(),
            author_role: role.into(),
            ..EvidenceComment::default()
        },
    }
}

fn person(id: i64, name: &str, role: &str, is_completed: bool) -> Invitee {
    Invitee {
        id,
        name: name.into(),
        role: role.into(),
        is_completed,
    }
}

fn details() -> FeedbackDetails {
    let goal = |id, name: &str, sub_goals: &[i64]| AskedGoal {
        id,
        name: name.into(),
        sub_goals: sub_goals.to_vec(),
    };
    let colleague = (COLLEAGUE, "Ruud Collega", "assessor");
    let mut answer = said(
        901,
        "2026-12-13",
        (STUDENT, "Sanne de Vries", "student"),
        false,
    );
    answer.comment.parent_id = Some(800);
    FeedbackDetails {
        question: "<p>Hoe vind je mijn pitch?</p>".into(),
        evidence: Some(77),
        version: Some(2),
        goals: vec![
            goal(6, "Iets anders", &[]),
            goal(5, "Boodschap Delen", &[]),
            goal(4, "Overzicht creëren", &[41]),
        ],
        invitees: vec![
            person(COLLEAGUE, "Ruud Collega", "assessor", true),
            person(USER, "Pim Docent", "coach", false),
        ],
        comments: vec![
            said(900, "2026-12-12", colleague, true),
            said(800, "2026-12-11", colleague, false),
            answer,
        ],
    }
}

fn request(id: i64, day: &str, is_completed: bool) -> FeedbackRequest {
    FeedbackRequest {
        invitation: FeedbackInvitation {
            id,
            request: 70 + id,
            portfolio: 101,
            recipient: Some(USER),
            student_portflow_id: Some(STUDENT),
            student_name: "Sanne de Vries".into(),
            resource_type: "EvidenceVersion".into(),
            resource_name: "Pitch opdrachtgever".into(),
            is_completed,
            created_at: format!("{day}T10:00:00Z"),
            ..FeedbackInvitation::default()
        },
        fetched: Some(Ok(())),
        details: details(),
        ..FeedbackRequest::default()
    }
}

fn requests() -> FeedbackRequests {
    FeedbackRequests {
        requests: vec![
            request(1, "2026-12-10", false),
            request(3, "2026-12-06", true),
            request(2, "2026-12-01", false),
        ],
        were_fetched: true,
        ..FeedbackRequests::default()
    }
}

fn page(requests: &FeedbackRequests, id: i64) -> FeedbackPage {
    requests.page(id, &LEF, &TimeZone::UTC).unwrap()
}

#[test]
fn a_line_in_the_list() {
    let requests = requests();
    let lines = requests.lines(false, &LEF, &TimeZone::UTC);
    let ids: Vec<i64> = lines.iter().map(|line| line.id).collect();
    assert_eq!(ids, [1, 2]);
    let codes: Vec<&str> = lines[0].skills.iter().map(|skill| skill.code).collect();
    assert_eq!(codes, ["OC", "BD"], "in the order of the skills");
    assert_eq!(
        lines[0].with(),
        "ook aan Ruud Collega (beantwoord) · 1 reactie"
    );
    let today = "2026-12-16".parse().unwrap();
    assert_eq!(lines[0].when(false, today), "6 dagen geleden");
    assert_eq!(requests.lines(true, &LEF, &TimeZone::UTC)[0].id, 3);
}

#[test]
fn the_wished_date_counts_until_it_is_completed() {
    let mut line = requests().lines(false, &LEF, &TimeZone::UTC).remove(0);
    line.due = Some("2026-12-20".parse().unwrap());
    let when = |day: &str| line.when(false, day.parse().unwrap());
    assert_eq!(when("2026-12-14"), "nog 6 dagen");
    assert_eq!(when("2026-12-19"), "nog 1 dag");
    assert_eq!(when("2026-12-20"), "uiterlijk vandaag");
    assert_eq!(when("2026-12-21"), "1 dag over de datum");
    assert_eq!(when("2026-12-23"), "3 dagen over de datum");
    let completed = line.when(true, "2026-12-14".parse().unwrap());
    assert_eq!(completed, "4 dagen geleden");
    assert_eq!(
        line.days(),
        ["Gevraagd op 10-12-2026", "Graag vóór 20-12-2026"]
    );
}

#[test]
fn who_else_was_asked() {
    let mut request = request(1, "2026-12-10", false);
    let details = &mut request.details;
    details.comments.clear();
    assert_eq!(request.others(), "ook aan Ruud Collega (afgerond)");
    let details = &mut request.details;
    details.invitees.push(person(601, "", "student", false));
    let two = "ook aan Ruud Collega (afgerond) en onbekend (open)";
    assert_eq!(request.others(), two);
    let details = &mut request.details;
    details.invitees.push(person(602, "Mo", "student", false));
    let three = "ook aan 3 anderen (1 beantwoord of afgerond)";
    assert_eq!(request.others(), three);
    let details = &mut request.details;
    details.invitees.retain(|person| person.id == USER);
    assert_eq!(request.others(), "alleen aan jou");
    request.fetched = Some(Err("Niet te openen.".into()));
    assert_eq!(request.others(), "", "it is not known");
}

#[test]
fn the_page_of_a_request() {
    let page = page(&requests(), 1);
    let Some(Ok(details)) = &page.details else {
        panic!("no details")
    };
    assert_eq!(details.question[0].text(), "Hoe vind je mijn pitch?");
    let invitees: Vec<_> = details
        .invitees
        .iter()
        .map(|person| (&*person.name, person.role, person.status.text()))
        .collect();
    let expected = [
        ("jij", "", "open"),
        ("Ruud Collega", "docent", "beantwoord"),
    ];
    assert_eq!(invitees, expected);
    assert_eq!(details.replies.len(), 1);
    assert_eq!(details.replies[0].about(), "coach · 12-12-2026");
    let (remark, below) = &details.remarks[0];
    assert_eq!(remark.author, "Ruud Collega");
    assert_eq!(below[0].role, "de student zelf");
    assert!(!details.has_own_answer);
    let goals: Vec<_> = page
        .goals
        .iter()
        .map(|goal| (goal.id, &*goal.name))
        .collect();
    let expected = [
        (4, "Overzicht creëren"),
        (5, "Boodschap delen"),
        (6, "Iets anders"),
    ];
    assert_eq!(goals, expected);
}

#[test]
fn the_requests_before_and_after_it() {
    let requests = requests();
    let around = |id| {
        let page = page(&requests, id);
        (page.previous, page.next)
    };
    assert_eq!(around(1), (None, Some(2)));
    assert_eq!(around(2), (Some(1), None));
    assert_eq!(around(3), (None, None), "it is completed");
    assert!(requests.page(9, &LEF, &TimeZone::UTC).is_none());
}

#[test]
fn an_own_answer_is_recognised() {
    let mut requests = requests();
    let details = &mut requests.requests[0].details;
    let own = said(910, "2026-12-14", (USER, "Pim Docent", "coach"), true);
    details.comments.push(own);
    let page = page(&requests, 1);
    let details = page.details.unwrap().unwrap();
    assert!(details.has_own_answer);
    assert_eq!(details.replies[1].role, "jij");
    assert_eq!(details.invitees[0].status, InviteeStatus::Answered);
}

#[test]
fn a_coach_answers_as_coach_and_others_as_assessor() {
    let mut requests = requests();
    assert_eq!(page(&requests, 1).role, SubmitRole::Assessor);
    requests.requests[0].coach = Some("Pim Docent".into());
    assert_eq!(page(&requests, 1).role, SubmitRole::Assessor);
    requests.user = Some("pim docent".into());
    assert_eq!(page(&requests, 1).role, SubmitRole::Coach);
}

#[test]
fn the_answer_has_every_goal() {
    let draft = [(GENERAL, "Goed verhaal\n\nNog een alinea"), ("5", "Helder")];
    let draft = draft.map(|(part, text)| (part.to_string(), text.to_string()));
    let request = request(1, "2026-12-10", false);
    let answer = request.answer(&draft.into(), SubmitRole::Coach);
    assert_eq!((answer.portfolio, answer.request), (101, 71));
    assert_eq!(answer.text, "<p>Goed verhaal</p><p>Nog een alinea</p>");
    let goals = answer.goals.iter();
    let goals: Vec<_> = goals
        .map(|goal| (goal.goal, &*goal.text, &*goal.sub_goals))
        .collect();
    let expected: [(i64, &str, &[i64]); 3] =
        [(6, "", &[]), (5, "<p>Helder</p>", &[]), (4, "", &[41])];
    assert_eq!(goals, expected);
}

#[test]
fn an_answer_as_html() {
    let html = answer_html("a <b>\nregel 2\n\n\nb & \"c\"");
    assert_eq!(html, "<p>a &lt;b&gt;<br>regel 2</p><p>b &amp; \"c\"</p>");
    assert_eq!(answer_html("   "), "");
}

#[test]
fn completed_requests_stay_for_a_month() {
    let now = "2026-12-16T12:00:00Z".parse().unwrap();
    let asked = |day| is_recent(&request(1, day, true).invitation, now);
    assert!(asked("2026-12-06"));
    assert!(!asked("2026-11-06"));
    assert!(!is_recent(&FeedbackInvitation::default(), now));
}
