//! The fields of one student (spec 011, F2, F3; spec 016, F4; spec 017, F2; spec 083, F1).

use domain::{
    Choice, ColumnKind, CustomColumn, KnownStudent, Person, SharedStudent, StoreError,
    StudentChoices, StudentDetails, StudentDetailsStore, StudentExtras, link_choices, name_key,
};
use gpui::prelude::*;
use gpui::{App, Context, Div, Entity, SharedString, div, px};
use ui::{Emphasis, Select, TextField, button, checkbox, theme};

use super::{Shared, StudentsPage, View};
use crate::parts::{card, heading, labelled, muted};

/// What is known about a student who is already there.
struct Existing {
    id: i64,
    name: String,
    is_hidden: bool,
    portflow: String,
    /// Who they are in Portflow, as it is stored.
    linked: Option<i64>,
}

pub(super) struct Form {
    student: Option<Existing>,
    name: Entity<TextField>,
    number: Entity<TextField>,
    start: Entity<TextField>,
    end: Entity<TextField>,
    notes: Entity<TextField>,
    /// Who they are in Portflow, as the user chose it.
    link: Option<i64>,
    /// For the user's own columns without a list, by the id of the column.
    custom: Vec<(i64, Entity<TextField>)>,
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

fn pair(first: Div, second: Div) -> Div {
    div().flex().gap(px(20.)).child(first).child(second)
}

fn set_custom(details: &mut StudentDetails, column: i64, value: String) {
    match details.custom.iter_mut().find(|(id, _)| *id == column) {
        Some((_, own)) => *own = value,
        None => details.custom.push((column, value)),
    }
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
            portfolios,
            is_hidden,
            link,
            portflow_id,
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
            linked: portflow_id,
        };
        Ok(Some(Self::with(Some(student), details, choices, cx)))
    }

    fn with(
        student: Option<Existing>,
        details: StudentDetails,
        choices: StudentChoices,
        cx: &mut Context<StudentsPage>,
    ) -> Self {
        let notes = cx.new(|cx| {
            let mut notes = TextField::new(NOTES_HINT, cx).rows(8);
            notes.set_text(details.notes.clone(), cx);
            notes
        });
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
        let own = |column: &CustomColumn| {
            let mut values = details.custom.iter();
            let value = values.find(|(id, _)| *id == column.id);
            value.map(|(_, value)| value.clone()).unwrap_or_default()
        };
        let custom = choices.columns.iter().filter_map(|column| {
            let hint = match column.details.kind {
                ColumnKind::Percentage => "0 tot en met 100",
                ColumnKind::Text => "vrije tekst",
                ColumnKind::Choice => return None,
            };
            Some((column.id, field(hint, own(column))))
        });
        let custom = custom.collect();
        Self {
            custom,
            notes,
            link: student.as_ref().and_then(|student| student.linked),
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
            notes: text(&self.notes),
            ..self.details.clone()
        };
        // A line without a guild does not count.
        details.guilds.retain(|(guild, _)| *guild != NO_GUILD);
        for (column, field) in &self.custom {
            set_custom(&mut details, *column, text(field));
        }
        self.choices
            .check(self.id(), &details, &text(&self.start), &text(&self.end))
    }

    /// The link to store, when the user chose another one (spec 015, F5).
    pub(super) fn changed_link(
        &self,
        shared: &Shared,
    ) -> Result<Option<Option<SharedStudent>>, String> {
        let student = self.student.as_ref();
        if student.is_none_or(|student| student.linked == self.link) {
            return Ok(None);
        }
        let Some(link) = self.link else {
            return Ok(Some(None));
        };
        let found = match shared {
            Shared::There(shared) => shared.iter().find(|shared| shared.portflow_id == link),
            _ => None,
        };
        match found {
            Some(shared) => Ok(Some(Some(shared.clone()))),
            None => Err("Kies een Portflow-student uit de lijst.".into()),
        }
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
        self.select_with(name, options, chosen, cx, move |form, value| {
            set(&mut form.details, value);
        })
    }

    fn select_with<T: Copy + PartialEq + 'static>(
        &self,
        name: impl Into<SharedString>,
        options: Options<T>,
        chosen: Option<T>,
        cx: &mut Context<StudentsPage>,
        set: impl Fn(&mut Self, Option<T>) + 'static,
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
                    if let Some(form) = page.form_mut() {
                        set(form, values[place]);
                    }
                    cx.notify();
                });
            },
        )
    }

    pub(super) fn fields(&self, shared: &Shared, cx: &mut Context<StudentsPage>) -> Div {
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
            .children(self.portflow(shared, cx))
            .children(self.own_columns(cx))
            .child(labelled("Notities", self.notes.clone()))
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
                    if let Some(form) = this.form_mut() {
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
                if let Some(form) = this.form_mut() {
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

    /// Spec 015, F5.
    fn portflow(&self, shared: &Shared, cx: &mut Context<StudentsPage>) -> Option<Div> {
        let student = self.student.as_ref()?;
        let message = match shared {
            Shared::There(shared) => {
                let choices = link_choices(shared, &self.choices.students, student.id);
                let field = div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(4.))
                    .child(self.link_select(student, &choices, cx))
                    .when(student.linked.is_some(), |field| {
                        field.child(muted(student.portflow.clone()))
                    });
                let is_replaced = student.linked.is_some() && student.linked != self.link;
                let field = field.when(is_replaced, |field| {
                    field.child(
                        "Bij opslaan vervallen de opgehaalde evaluaties van de oude koppeling.",
                    )
                });
                return Some(labelled("Portflow", field));
            }
            Shared::Loading => "Je gedeelde portfolio's worden opgehaald…",
            Shared::NotConnected => "Verbind met Portflow om te koppelen.",
            Shared::Unreachable => "Portflow is niet bereikbaar. Probeer het later opnieuw.",
        };
        let field = muted(format!("{} · {message}", student.portflow));
        Some(labelled("Portflow", field))
    }

    fn link_select(
        &self,
        student: &Existing,
        choices: &[&SharedStudent],
        cx: &mut Context<StudentsPage>,
    ) -> Select {
        let names: Vec<String> = choices.iter().map(|one| name_key(&one.name)).collect();
        let mut items: Vec<(i64, String)> = Vec::new();
        for (shared, key) in choices.iter().zip(&names) {
            // These are the ones that are not linked by themselves (F1), so tell them apart.
            let is_only_one = names.iter().filter(|name| *name == key).count() == 1;
            let label = match shared.portfolios.first() {
                Some(portfolio) if !is_only_one => {
                    format!("{} · portfolio {portfolio}", shared.name)
                }
                _ => shared.name.clone(),
            };
            items.push((shared.portflow_id, label));
        }
        if let Some(linked) = student.linked
            && !items.iter().any(|(id, _)| *id == linked)
        {
            items.push((linked, "Huidige koppeling (niet meer gedeeld)".into()));
        }
        let options = options("Niet gekoppeld", items);
        self.select_with("koppeling", options, self.link, cx, |form, link| {
            form.link = link;
        })
    }

    /// Spec 026, F1, F2.
    fn own_columns(&self, cx: &mut Context<StudentsPage>) -> Option<Div> {
        let fields = self.choices.columns.iter().map(|column| {
            let id = column.id;
            let mut texts = self.custom.iter();
            let field = match texts.find(|(own, _)| *own == id) {
                Some((_, field)) if column.details.kind == ColumnKind::Percentage => div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(div().w(px(150.)).child(field.clone()))
                    .child("%")
                    .into_any_element(),
                Some((_, field)) => field.clone().into_any_element(),
                None => {
                    let mut values = self.details.custom.iter();
                    let chosen = values.find(|(own, _)| *own == id);
                    let chosen = chosen.and_then(|(_, value)| value.parse().ok());
                    let set = move |details: &mut StudentDetails, item: Option<i64>| {
                        let value = item.map(|item| item.to_string());
                        set_custom(details, id, value.unwrap_or_default());
                    };
                    let options = options("–", with_description(&column.choices));
                    let name = column.details.name.clone();
                    self.select(name, options, chosen, cx, set)
                        .into_any_element()
                }
            };
            let description = &column.details.description;
            labelled(column.details.name.clone(), field).when(!description.is_empty(), |field| {
                field.child(muted(description.clone()))
            })
        });
        let fields: Vec<Div> = fields.collect();
        (!fields.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(heading("Eigen kolommen"))
                .children(fields)
        })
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
                if let Some(form) = this.form_mut() {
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
            .on_click(cx.listener(|this, _, _, cx| this.show(View::List, cx)));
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

const NOTES_HINT: &str = "notities over deze student, alleen voor jou";
/// A line in which no guild is chosen yet.
const NO_GUILD: i64 = 0;
