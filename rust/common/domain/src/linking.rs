//! Which Portflow student belongs to which student in the dashboard (specs 004 and 015).

use crate::{KnownStudent, SharedStudent, name_key, normalize_name};

/// Whether a student who shares a portfolio is in the dashboard already (spec 004, F10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Followed {
    No,
    /// By name only: adding them links the student who is there.
    SameName,
    Yes,
}

/// How many students were added, and how many who were there are now linked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Added {
    pub added: usize,
    pub linked: usize,
}

pub fn followed(shared: &SharedStudent, students: &[KnownStudent]) -> Followed {
    if is_linked(shared, students) {
        Followed::Yes
    } else if same_name(shared, students).is_some() {
        Followed::SameName
    } else {
        Followed::No
    }
}

/// The first one with this name who is not linked yet. Demo students do not count.
pub fn same_name<'a>(
    shared: &SharedStudent,
    students: &'a [KnownStudent],
) -> Option<&'a KnownStudent> {
    let key = normalize_name(&shared.name);
    let mut students = students.iter();
    students.find(|student| can_be_linked(student) && normalize_name(&student.name) == key)
}

/// Who can be linked to this student: whoever is not linked to another one (spec 015, F5).
pub fn link_choices<'a>(
    shared: &'a [SharedStudent],
    students: &[KnownStudent],
    student: i64,
) -> Vec<&'a SharedStudent> {
    let linked = |shared: &SharedStudent| {
        let mut others = students.iter().filter(|other| other.id != student);
        others.any(|other| other.portflow_id == Some(shared.portflow_id))
    };
    let mut choices: Vec<_> = shared.iter().filter(|shared| !linked(shared)).collect();
    choices.sort_by_key(|shared| shared.name.to_lowercase());
    choices
}

/// The one who surely is this student, by name (spec 015, F1).
pub fn sure_match<'a>(
    student: i64,
    shared: &'a [SharedStudent],
    students: &[KnownStudent],
) -> Option<&'a SharedStudent> {
    let own = students.iter().find(|known| known.id == student)?;
    let key = name_key(&own.name);
    let mut others = students.iter().filter(|other| other.id != student);
    if others.any(|other| can_be_linked(other) && name_key(&other.name) == key) {
        return None;
    }
    let is_match =
        |shared: &&SharedStudent| name_key(&shared.name) == key && !is_linked(shared, students);
    let mut matches = shared.iter().filter(is_match);
    matches.next().filter(|_| matches.next().is_none())
}

fn is_linked(shared: &SharedStudent, students: &[KnownStudent]) -> bool {
    let mut students = students.iter();
    students.any(|student| student.portflow_id == Some(shared.portflow_id))
}

fn can_be_linked(student: &KnownStudent) -> bool {
    student.portflow_id.is_none() && !student.is_demo
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shared(portflow_id: i64, name: &str) -> SharedStudent {
        SharedStudent {
            portflow_id,
            name: name.into(),
            portfolios: vec![portflow_id * 10],
        }
    }

    fn known(id: i64, name: &str, portflow_id: Option<i64>) -> KnownStudent {
        KnownStudent {
            id,
            name: name.into(),
            portflow_id,
            ..KnownStudent::default()
        }
    }

    #[test]
    fn tells_who_is_followed_already() {
        let students = [
            known(1, "Sem Bakker", Some(11)),
            known(2, "lisa  jansen", None),
            KnownStudent {
                is_demo: true,
                ..known(3, "Noor Peters", None)
            },
        ];
        let state = |id, name| followed(&shared(id, name), &students);
        assert_eq!(state(11, "Sem Bakker"), Followed::Yes);
        assert_eq!(state(12, "Lisa Jansen"), Followed::SameName);
        assert_eq!(state(13, "Sem Bakker"), Followed::No, "someone else");
        assert_eq!(state(14, "Noor Peters"), Followed::No);
    }

    #[test]
    fn whoever_is_linked_to_another_student_cannot_be_chosen() {
        let all = [shared(13, "cas"), shared(11, "Anna"), shared(12, "Bram")];
        let students = [known(1, "Anna", Some(11)), known(2, "Bram", Some(12))];
        let choices = link_choices(&all, &students, 1);
        let names: Vec<_> = choices.iter().map(|shared| &*shared.name).collect();
        assert_eq!(names, ["Anna", "cas"]);
    }

    #[test]
    fn is_only_sure_with_one_of_each() {
        let students = [
            known(1, "anna  de boer", None),
            known(2, "Cas Jansen", None),
            known(3, "Bram Visser", Some(12)),
            known(4, "Bram Visser", None),
            known(5, "Eva Kok", None),
            known(6, "Eva Kok", None),
        ];
        let all = [
            shared(11, "Anna de Böer"),
            shared(12, "Bram Visser"),
            shared(13, "Cas Jansen"),
            shared(14, "Cas Jansen"),
            shared(15, "Eva Kok"),
        ];
        let found = |id| sure_match(id, &all, &students).map(|shared| shared.portflow_id);
        assert_eq!(found(1), Some(11));
        assert_eq!([2, 4, 5].map(found), [None; 3]);
    }
}
