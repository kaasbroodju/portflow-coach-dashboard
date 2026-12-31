//! The fields of one student (spec 011, F2, F3; spec 016, F4; spec 017, F2; spec 083, F1).

use domain::{
    Choice, KnownStudent, Person, StoreError, StudentChoices, StudentDetails, StudentDetailsStore,
    StudentExtras,
};
use gpui::prelude::*;
use gpui::{App, Context, Div, Entity, FontWeight, SharedString, div, px};
use ui::{Emphasis, Select, TextField, button, checkbox, theme};

use super::StudentsPage;
use crate::parts::{card, muted};

/// What is known about a student who is already there.
struct Existing {
    id: i64,
    name: String,
    is_hidden: bool,
    portflow: String,
    notes: String,
}

pub(super) struct Form {
    student: Option<Existing>,
    name: Entity<TextField>,
    number: Entity<TextField>,
    start: Entity<TextField>,
    end: Entity<TextField>,
    /// The texts in here are those of the start; the fields above have the current ones.
    details: StudentDetails,
    choices: StudentChoices,
    /// Someone with the same name, and whether to add this student anyway (spec 017, F3).
    duplicate: Option<KnownStudent>,
    adds_anyway: bool,
}

type Options<T> = Vec<(Option<T>, SharedString)>;

/// The first option is the empty one.
fn options<T>(empty: &'static str, items: impl IntoIterator<Item = (T, String)>) -> Options<T> {
    let items = items.into_iter();
    let items = items.map(|(value, label)| (Some(value), label.into()));
    [(None, empty.into())].into_iter().chain(items).collect()
}

/// "PO · product owner".
fn with_description(items: &[Choice]) -> impl Iterator<Item = (i64, String)> {
    items.iter().map(|item| {
        let label = match item.description.as_str() {
            "" => item.code.clone(),
            description => format!("{} · {description}", item.code),
        };
        (item.id, label)
    })
}

fn names(people: &[Person]) -> impl Iterator<Item = (i64, String)> {
    people.iter().map(|person| (person.id, person.name.clone()))
}

fn labelled(label: &'static str, field: impl IntoElement) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(4.))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(label))
        .child(field)
}

fn pair(first: Div, second: Div) -> Div {
    div().flex().gap(px(20.)).child(first).child(second)
}

impl Form {
    pub(super) fn new(
        store: &dyn StudentDetailsStore,
        cx: &mut Context<StudentsPage>,
    ) -> Result<Self, StoreError> {
        let choices = store.student_choices()?;
        Ok(Self::with(None, StudentDetails::default(), choices, cx))
    }

    /// None when the student is gone.
    pub(super) fn edit(
        id: i64,
        store: &dyn StudentDetailsStore,
        cx: &mut Context<StudentsPage>,
    ) -> Result<Option<Self>, StoreError> {
        let choices = store.student_choices()?;
        let Some((details, extras)) = store.student_details(id)? else {
            return Ok(None);
        };
        let StudentExtras {
            notes,
            portfolios,
            is_hidden,
            link,
        } = extras;
        let portfolios: Vec<String> = portfolios.iter().map(i64::to_string).collect();
        let portflow = if portfolios.is_empty() {
            link
        } else {
            format!("{link} · portfolio {}", portfolios.join(", "))
        };
        let student = Existing {
            id,
            name: details.name.clone(),
            is_hidden,
            portflow,
            notes,
        };
        Ok(Some(Self::with(Some(student), details, choices, cx)))
    }

    fn with(
        student: Option<Existing>,
        details: StudentDetails,
        choices: StudentChoices,
        cx: &mut Context<StudentsPage>,
    ) -> Self {
        let mut field = |hint: &'static str, text: String| {
            cx.new(|cx| {
                let mut field = TextField::new(hint, cx);
                field.set_text(text, cx);
                field
            })
        };
        let day = |day: Option<jiff::civil::Date>| {
            day.map(|day| day.strftime("%d-%m-%Y").to_string())
                .unwrap_or_default()
        };
        Self {
            name: field("voor- en achternaam", details.name.clone()),
            number: field(
                "het OV-nummer, niet verplicht",
                details.number.clone().unwrap_or_default(),
            ),
            start: field("startdatum, zoals 01-09-2026", day(details.start)),
            end: field("einddatum, zoals 31-01-2027", day(details.end)),
            student,
            details,
            choices,
            duplicate: None,
            adds_anyway: false,
        }
    }

    pub(super) fn is_new(&self) -> bool {
        self.student.is_none()
    }

    pub(super) fn id(&self) -> Option<i64> {
        self.student.as_ref().map(|student| student.id)
    }

    /// The id and the name of a student who is already there.
    pub(super) fn student(&self) -> Option<(i64, String)> {
        let student = self.student.as_ref()?;
        Some((student.id, student.name.clone()))
    }

    pub(super) fn check(&self, cx: &App) -> Result<StudentDetails, String> {
        let text = |field: &Entity<TextField>| field.read(cx).text().to_string();
        let mut details = StudentDetails {
            name: text(&self.name),
            number: Some(text(&self.number)),
            ..self.details.clone()
        };
        // A line without a guild does not count.
        details.guilds.retain(|(guild, _)| *guild != NO_GUILD);
        self.choices
            .check(self.id(), &details, &text(&self.start), &text(&self.end))
    }

    /// Asks whether to add a new student with the name of another one.
    pub(super) fn has_unanswered_duplicate(&mut self, name: &str) -> bool {
        if !self.is_new() {
            return false;
        }
        let found = self.choices.same_name(name).cloned();
        if found != self.duplicate {
            self.adds_anyway = false;
        }
        self.duplicate = found;
        self.duplicate.is_some() && !self.adds_anyway
    }

    fn select<T: Copy + PartialEq + 'static>(
        &self,
        name: impl Into<SharedString>,
        options: Options<T>,
        chosen: Option<T>,
        cx: &mut Context<StudentsPage>,
        set: impl Fn(&mut StudentDetails, Option<T>) + 'static,
    ) -> Select {
        let place = options.iter().position(|(value, _)| *value == chosen);
        let (values, labels): (Vec<_>, Vec<_>) = options.into_iter().unzip();
        let page = cx.entity();
        Select::new(
            name,
            labels,
            place.unwrap_or_default(),
            move |place, _, cx| {
                page.update(cx, |page, cx| {
                    if let Some(form) = &mut page.form {
                        set(&mut form.details, values[place]);
                    }
                    cx.notify();
                });
            },
        )
    }

    pub(super) fn fields(&self, cx: &mut Context<StudentsPage>) -> Div {
        let (choices, details) = (&self.choices, &self.details);
        let mut semesters = choices.semesters.clone();
        // One that is not in the list of semesters (any more) has to stay.
        if let Some(own) = details.semester
            && !semesters.iter().any(|(number, _)| *number == own)
        {
            semesters.push((own, String::new()));
        }
        let semesters = semesters.into_iter().map(|(number, osiris)| {
            let label = match osiris.as_str() {
                "" => format!("Semester {number}"),
                osiris => format!("Semester {number} · {osiris}"),
            };
            (number, label)
        });
        let semester = self.select(
            "semester",
            options("Geen (Nog in te delen)", semesters),
            details.semester,
            cx,
            |details, semester| details.semester = semester,
        );
        let squads = choices.squads.iter();
        let squads = squads.map(|squad| (squad.id, squad.long_name().to_string()));
        let squad = self.select(
            "project",
            options("Zonder project", squads),
            details.squad,
            cx,
            |details, squad| details.squad = squad,
        );
        let tracks = choices.tracks.iter();
        let tracks = tracks.map(|track| (track.id, track.label().to_string()));
        let track = self.select(
            "invulling",
            options("–", tracks),
            details.track,
            cx,
            |details, track| details.track = track,
        );
        let tribe = self.select(
            "tribe",
            options("Geen", with_description(&choices.tribes)),
            details.tribe,
            cx,
            |details, tribe| details.tribe = tribe,
        );
        let coach = self.select(
            "coach",
            options("Geen", names(&choices.coaches)),
            details.coach,
            cx,
            |details, coach| details.coach = coach,
        );
        let squad_role = self.select(
            "teamrol",
            options("Geen", with_description(&choices.squad_roles)),
            details.squad_role,
            cx,
            |details, role| details.squad_role = role,
        );
        card()
            .max_w(px(820.))
            .p(px(28.))
            .flex()
            .flex_col()
            .gap(px(18.))
            .children(self.duplicate_question(cx))
            .child(pair(
                labelled("Naam", self.name.clone()),
                labelled("Studentnummer", self.number.clone()),
            ))
            .child(pair(
                labelled("Semester", semester),
                labelled("Project", squad),
            ))
            .child(pair(
                labelled("Afwijkende semester startdatum", self.start.clone()),
                labelled("Afwijkende semester einddatum", self.end.clone()),
            ))
            .child(pair(labelled("Invulling", track), labelled("Tribe", tribe)))
            .child(pair(
                labelled("Teamrol", squad_role),
                labelled("Coach", coach),
            ))
            .child(self.guilds(cx))
            .children(self.about())
            .child(self.buttons(cx))
    }

    /// Spec 016, F4.
    fn guilds(&self, cx: &mut Context<StudentsPage>) -> Div {
        let mut lines = Vec::new();
        for (place, (guild, master)) in self.details.guilds.iter().enumerate() {
            let guilds = self.choices.guilds.iter();
            let guilds = guilds.map(|guild| (guild.id, format!("{} · {}", guild.code, guild.name)));
            let guild = self.select(
                format!("gilde {}", place + 1),
                options("–", guilds),
                Some(*guild).filter(|guild| *guild != NO_GUILD),
                cx,
                move |details, guild| details.guilds[place].0 = guild.unwrap_or(NO_GUILD),
            );
            let master = self.select(
                format!("gildemeester {}", place + 1),
                options("Geen gildemeester", names(&self.choices.guild_masters)),
                *master,
                cx,
                move |details, master| details.guilds[place].1 = master,
            );
            let remove = button("Verwijderen", Emphasis::Plain).on_click(cx.listener(
                move |this, _, _, cx| {
                    if let Some(form) = &mut this.form {
                        form.details.guilds.remove(place);
                    }
                    cx.notify();
                },
            ));
            lines.push(
                div()
                    .id(("guild", place))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(guild)
                    .child(master)
                    .child(remove),
            );
        }
        let add =
            button("+ Gilde toevoegen", Emphasis::Plain).on_click(cx.listener(|this, _, _, cx| {
                if let Some(form) = &mut this.form {
                    form.details.guilds.push((NO_GUILD, None));
                }
                cx.notify();
            }));
        let add = if self.choices.guilds.is_empty() {
            muted("Er zijn nog geen gildes. Voeg ze eerst toe bij Beheer › Gildes.")
        } else {
            div().flex().child(add)
        };
        labelled(
            "Gildes",
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .children(lines)
                .child(add),
        )
    }

    /// What cannot be changed here: the link to Portflow and the notes.
    fn about(&self) -> Option<Div> {
        let student = self.student.as_ref()?;
        let portflow = labelled("Portflow", muted(student.portflow.clone()));
        let notes = (!student.notes.is_empty()).then(|| {
            labelled(
                "Notities (hier alleen te lezen)",
                muted(student.notes.clone()),
            )
        });
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(18.))
                .child(portflow)
                .children(notes),
        )
    }

    fn duplicate_question(&self, cx: &mut Context<StudentsPage>) -> Option<Div> {
        let duplicate = self.duplicate.as_ref()?;
        let id = duplicate.id;
        let open = div()
            .id("open-duplicate")
            .underline()
            .cursor_pointer()
            .child(duplicate.name.clone())
            .on_click(cx.listener(move |this, _, _, cx| this.edit(id, cx)));
        let anyway =
            checkbox("Toch toevoegen", self.adds_anyway).on_click(cx.listener(|this, _, _, cx| {
                if let Some(form) = &mut this.form {
                    form.adds_anyway = !form.adds_anyway;
                }
                cx.notify();
            }));
        Some(
            div()
                .debug_selector(|| "duplicate".into())
                .p(px(14.))
                .rounded(px(8.))
                .bg(theme::chosen())
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .gap(px(5.))
                        .child("Er is al een student met deze naam:")
                        .child(open),
                )
                .child(anyway),
        )
    }

    fn buttons(&self, cx: &mut Context<StudentsPage>) -> Div {
        let cancel = button("Annuleren", Emphasis::Plain)
            .on_click(cx.listener(|this, _, _, cx| this.show(None, cx)));
        let save = button("Opslaan", Emphasis::Primary)
            .on_click(cx.listener(|this, _, _, cx| this.save(cx)));
        let hide = self.student.as_ref().map(|student| {
            if student.is_hidden {
                return button("Weer tonen", Emphasis::Plain)
                    .on_click(cx.listener(|this, _, _, cx| this.set_hidden(false, cx)));
            }
            button("Student verbergen", Emphasis::Plain).on_click(cx.listener(|this, _, _, cx| {
                this.is_hiding = true;
                // The question is at the top.
                this.scroll.set_offset(gpui::Point::default());
                cx.notify();
            }))
        });
        div()
            .flex()
            .gap(px(8.))
            .child(cancel)
            .child(save)
            .child(div().flex_1())
            .children(hide)
    }
}

/// A line in which no guild is chosen yet.
const NO_GUILD: i64 = 0;
