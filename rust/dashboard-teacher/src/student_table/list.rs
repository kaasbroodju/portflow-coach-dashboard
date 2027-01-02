//! The student list: the basic data in lists that save at once (specs 010 and 022), and the
//! buttons in the overview that make the user coach or guild master (spec 021).

use std::collections::HashMap;
use std::rc::Rc;

use domain::{
    Choice, Column, ColumnKind, CustomColumn, Person, StudentChoices, StudentField, StudentRow,
    StudentTable,
};
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, SharedString, Stateful, div, px};
use ui::{Icon, LINE, Select, icon, theme, tooltip};

use super::table::{column_cell, guild_dots, line, name_cell};
use super::{TableEvent, TableView};

/// The options of a list, and the value of each. The first one is empty.
#[derive(Clone)]
pub(super) struct Options {
    ids: Rc<[Option<i64>]>,
    labels: Rc<[SharedString]>,
}

impl Options {
    fn new(items: impl IntoIterator<Item = (i64, String)>) -> Self {
        let items = items.into_iter();
        let items = items.map(|(id, label)| (Some(id), label.into()));
        let empty = (None, "–".into());
        let (ids, labels): (Vec<_>, Vec<SharedString>) = [empty].into_iter().chain(items).unzip();
        Self {
            ids: ids.into(),
            labels: labels.into(),
        }
    }

    fn of(choices: &[Choice]) -> Self {
        Self::new(choices.iter().map(|item| (item.id, item.code.clone())))
    }

    fn people(people: &[Person], name: fn(&Person) -> &String) -> Self {
        Self::new(
            people
                .iter()
                .map(|person| (person.id, name(person).clone())),
        )
    }
}

/// Made once per load, because every line of the table uses them.
pub(super) struct Choices {
    semesters: Options,
    squads: Options,
    /// Without a project someone on internship has "(Stage)" (spec 025, F4).
    squads_of_internship: Options,
    tribes: Options,
    tracks: Options,
    squad_roles: Options,
    guilds: Options,
    coaches: Options,
    coaches_full: Options,
    guild_masters: Options,
    guild_masters_full: Options,
    /// By the id of the user's own column.
    custom: HashMap<i64, Options>,
}

impl Default for Choices {
    fn default() -> Self {
        Self::new(StudentChoices::default(), &[])
    }
}

fn first_name(person: &Person) -> &String {
    if person.first_name.is_empty() {
        &person.name
    } else {
        &person.first_name
    }
}

impl Choices {
    pub(super) fn new(choices: StudentChoices, columns: &[CustomColumn]) -> Self {
        let custom = columns.iter();
        let custom = custom.filter(|column| column.details.kind == ColumnKind::Choice);
        let squads = choices.squads.iter();
        let squads = Options::new(squads.map(|squad| (squad.id, squad.long_name().to_string())));
        let mut squads_of_internship = squads.clone();
        let labels = squads.labels.iter().skip(1).cloned();
        squads_of_internship.labels = ["(Stage)".into()].into_iter().chain(labels).collect();
        let guilds = choices.guilds.iter();
        Self {
            semesters: Options::new((1..=8).map(|number| (number, format!("Sem {number}")))),
            squads,
            squads_of_internship,
            tribes: Options::of(&choices.tribes),
            tracks: Options::of(&choices.tracks),
            squad_roles: Options::of(&choices.squad_roles),
            guilds: Options::new(guilds.map(|guild| (guild.id, guild.code.clone()))),
            coaches: Options::people(&choices.coaches, first_name),
            coaches_full: Options::people(&choices.coaches, |person| &person.name),
            guild_masters: Options::people(&choices.guild_masters, first_name),
            guild_masters_full: Options::people(&choices.guild_masters, |person| &person.name),
            custom: custom
                .map(|column| (column.id, Options::of(&column.choices)))
                .collect(),
        }
    }
}

impl TableView {
    pub(super) fn listed(&self, place: usize, row: &StudentRow, cx: &mut Context<Self>) -> Div {
        let id = row.id;
        let selector = format!("open {}", row.name);
        let name = div()
            .id("name")
            .debug_selector(|| selector)
            .min_w_0()
            .truncate()
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(|style| style.underline())
            .child(row.name.clone())
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(TableEvent::Edit(id))));
        let initials = div()
            .size(px(24.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(theme::initials().background)
            .text_color(theme::initials().text)
            .text_size(px(10.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(domain::initials(&row.name));
        let name = name_cell()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(initials)
            .child(name);
        let cells: Vec<Div> = self
            .columns
            .iter()
            .map(|column| {
                column_cell(*column, StudentTable::List).child(self.cell(place, row, *column, cx))
            })
            .collect();
        // The parts of all lines have the same ids, and a student can have two lines.
        let line = line()
            .group(LINE)
            .hover(|line| line.bg(theme::page()))
            .when(row.is_hidden, |line| line.opacity(0.55))
            .child(name)
            .children(cells);
        div().child(line.id(("student", place)))
    }

    /// Spec 022, F1, F4, F5.
    fn cell(
        &self,
        place: usize,
        row: &StudentRow,
        column: Column,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let choices = &self.choices;
        let item = |choice: &Option<Choice>| choice.as_ref().map(|choice| choice.id);
        let (options, chosen, field): (_, _, fn(Option<i64>) -> StudentField) = match column {
            Column::Semester => (&choices.semesters, row.semester.map(Into::into), |number| {
                StudentField::Semester(number.and_then(|number| number.try_into().ok()))
            }),
            Column::Squad | Column::SquadFull => {
                let is_internship = row.squad.is_none() && row.text(Column::SquadFull).is_some();
                let options = if is_internship {
                    &choices.squads_of_internship
                } else {
                    &choices.squads
                };
                let chosen = row.squad.as_ref().map(|squad| squad.id);
                (options, chosen, StudentField::Squad)
            }
            Column::Tribe => (&choices.tribes, item(&row.tribe), StudentField::Tribe),
            Column::Track => (&choices.tracks, item(&row.track), StudentField::Track),
            Column::Role => (
                &choices.squad_roles,
                item(&row.squad_role),
                StudentField::SquadRole,
            ),
            // More than one guild: through the form.
            Column::Guild if row.guilds.len() > 1 => return guild_dots(row).into_any_element(),
            Column::Guild => {
                let chosen = row.guilds.first().map(|member| member.guild.id);
                (&choices.guilds, chosen, StudentField::Guild)
            }
            Column::Coach | Column::CoachFull => {
                let options = if column == Column::Coach {
                    &choices.coaches
                } else {
                    &choices.coaches_full
                };
                let chosen = row.coach.as_ref().map(|coach| coach.id);
                (options, chosen, StudentField::Coach)
            }
            Column::GuildMaster | Column::GuildMasterFull => {
                return self.masters(row, column, cx).into_any_element();
            }
            Column::Custom(id) => return self.custom_cell(place, row, id, cx),
            Column::Levels | Column::Portflow => {
                let text = row.text(column).unwrap_or_else(|| "–".into());
                return div().truncate().child(text).into_any_element();
            }
        };
        self.pick(row, column.key(self.table), options, chosen, field, cx)
            .into_any_element()
    }

    pub fn is_choice_column(&self, column: i64) -> bool {
        self.choices.custom.contains_key(&column)
    }

    pub(super) fn options_of(&self, column: i64) -> Option<&Options> {
        self.choices.custom.get(&column)
    }

    /// A list per guild, because each guild has its own guild master.
    fn masters(&self, row: &StudentRow, column: Column, cx: &mut Context<Self>) -> Div {
        let options = if column == Column::GuildMaster {
            &self.choices.guild_masters
        } else {
            &self.choices.guild_masters_full
        };
        let mut lists = Vec::new();
        for member in &row.guilds {
            let guild = member.guild.id;
            let chosen = member.master.as_ref().map(|master| master.id);
            let name = format!("{} {}", column.key(self.table), member.guild.code);
            let field = move |master| StudentField::GuildMaster { guild, master };
            let list = self.pick(row, name, options, chosen, field, cx);
            let code = (row.guilds.len() > 1).then(|| {
                div()
                    .text_color(theme::text_muted())
                    .child(format!("{}:", member.guild.code))
            });
            lists.push(div().flex().items_center().children(code).child(list));
        }
        div()
            .flex()
            .gap(px(6.))
            .when(lists.is_empty(), |cell| cell.child("–"))
            .children(lists)
    }

    pub(super) fn pick(
        &self,
        row: &StudentRow,
        name: String,
        options: &Options,
        chosen: Option<i64>,
        field: impl Fn(Option<i64>) -> StudentField + 'static,
        cx: &mut Context<Self>,
    ) -> Select {
        let (page, student) = (cx.entity(), row.id);
        let ids = options.ids.clone();
        let place = ids.iter().position(|id| *id == chosen);
        Select::new(
            format!("{name} {}", row.name),
            options.labels.clone(),
            place.unwrap_or_default(),
            move |place, _, cx| {
                let field = field(ids[place]);
                page.update(cx, |page, cx| {
                    let result = page.store.set_field(student, field);
                    page.change(result, cx);
                });
            },
        )
        .quiet()
    }

    /// Spec 022, F2.
    pub(super) fn pencil(&self, column: Column, cx: &Context<Self>) -> Option<Stateful<Div>> {
        if self.is_compact {
            return None;
        }
        let hint = match column {
            Column::Semester => "Naar Semesters",
            Column::SquadFull => "Naar Projecten",
            Column::Guild => "Naar Gildes",
            Column::Coach | Column::CoachFull => "Naar Coaches",
            Column::GuildMaster | Column::GuildMasterFull => "Naar Gildemeesters",
            Column::Track | Column::Role | Column::Tribe => "Naar Keuzelijsten",
            Column::Custom(id) if self.is_choice_column(id) => "Naar Keuzelijsten",
            Column::Custom(_) => "Naar Kolommen",
            Column::Levels | Column::Portflow | Column::Squad => return None,
        };
        let name = format!("beheer {}", column.key(self.table));
        let pencil = div()
            .id(SharedString::from(name.clone()))
            .debug_selector(|| name)
            .flex_none()
            .cursor_pointer()
            .child(icon(Icon::Pencil, px(13.)).text_color(theme::text_faint()))
            .tooltip(tooltip([hint]))
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(TableEvent::Manage(column))));
        Some(pencil)
    }

    /// What the cell shows when the user can become coach or guild master here (spec 021).
    pub(super) fn offer(
        &self,
        place: usize,
        row: &StudentRow,
        column: Column,
        cx: &mut Context<Self>,
    ) -> Option<Vec<AnyElement>> {
        let overview = self.overview.as_ref()?;
        overview.user.as_ref()?;
        let student = row.id;
        let name = format!("mij {} {}", column.key(self.table), row.name);
        let button = |hint: String| {
            div()
                .id(SharedString::from(format!("{name} {place}")))
                .debug_selector(|| name.clone())
                .flex_none()
                .p(px(3.))
                .rounded(px(6.))
                .cursor_pointer()
                .hover(|style| style.bg(theme::border()))
                .child(icon(Icon::UserPlus, px(16.)).text_color(theme::text_muted()))
                .tooltip(tooltip([hint]))
        };
        match column {
            Column::Coach | Column::CoachFull if row.coach.is_none() => {
                let button =
                    button("Maak mij coach".into()).on_click(cx.listener(move |this, _, _, cx| {
                        let result = this.store.make_user_coach(student);
                        this.change(result, cx);
                    }));
                Some(vec![button.into_any_element()])
            }
            Column::GuildMaster | Column::GuildMasterFull => {
                let offer = overview.guild_master_offer(row)?;
                let guilds: Vec<i64> = offer.guilds.iter().map(|guild| guild.id).collect();
                let button = button(offer.text()).on_click(cx.listener(move |this, _, _, cx| {
                    let result = this.store.make_user_guild_master(student, &guilds);
                    this.change(result, cx);
                }));
                let masters = row.text(column);
                let masters = masters.map(|names| div().truncate().child(names).into_any_element());
                Some(
                    masters
                        .into_iter()
                        .chain([button.into_any_element()])
                        .collect(),
                )
            }
            _ => None,
        }
    }
}
