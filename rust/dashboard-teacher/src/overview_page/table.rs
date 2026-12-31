//! The table itself (spec 001, F2-F11, F18, F19; spec 019, F4, F5).

use std::ops::Range;

use domain::{
    Cell, CellColour, Column, Filters, LEF, Overview, SortKey, StudentRow, StudentTable, Who,
};
use gpui::prelude::*;
use gpui::{
    AnyElement, Axis, Context, Div, FontWeight, Pixels, Stateful, Window, div, px, uniform_list,
};
use ui::theme::{self, Label};
use ui::{Icon, Scrollbar, icon, tooltip};

use super::toolbar::colours;
use super::{Line, OverviewPage};

const LINE: Pixels = px(36.);
const NAME: f32 = 260.;
const SKILL: f32 = 46.;
const HIDE: f32 = 44.;
/// On both sides of a line.
const SIDE: f32 = 24.;

/// What the column needs; a column with longer texts also grows along with the window.
fn width(column: Column, table: StudentTable) -> (f32, bool) {
    // A list to choose from needs room for its arrow.
    let extra = if table == StudentTable::List { 34. } else { 0. };
    let (width, grows) = match column {
        Column::Tribe => (52., true),
        Column::Portflow => (150., false),
        Column::Semester => (52., false),
        Column::Role => (52., false),
        Column::Guild => (90., false),
        Column::Coach | Column::GuildMaster => (110., true),
        Column::Squad | Column::SquadFull | Column::CoachFull | Column::GuildMasterFull => {
            (170., true)
        }
        Column::Track => (100., true),
        Column::Custom(_) => (90., true),
    };
    (width + extra, grows)
}

/// The header and the lines have the same cells, so that the columns line up.
pub(super) fn name_cell() -> Div {
    div()
        .flex_basis(px(NAME))
        .flex_grow(2.)
        .flex_shrink_0()
        .min_w_0()
}

fn skill_cell() -> Div {
    div().w(px(SKILL)).flex_none().flex().justify_center()
}

pub(super) fn column_cell(column: Column, table: StudentTable) -> Div {
    let (width, grows) = width(column, table);
    let cell = div()
        .flex_basis(px(width))
        .flex_shrink_0()
        .min_w_0()
        .pl(px(8.))
        .overflow_hidden();
    if grows { cell.flex_grow(1.) } else { cell }
}

pub(super) fn line() -> Div {
    div()
        .w_full()
        .h(LINE)
        .px(px(SIDE))
        .flex()
        .items_center()
        .border_t_1()
        .border_color(theme::border())
}

fn tag(text: impl Into<gpui::SharedString>, colours: Label) -> Div {
    div()
        .flex_none()
        .px(px(7.))
        .rounded_full()
        .bg(colours.background)
        .text_color(colours.text)
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

/// "2026-10-27" becomes "27-10-2026".
fn shown_date(date: &str) -> String {
    let day = date.get(..10).and_then(|day| {
        let day: jiff::civil::Date = day.parse().ok()?;
        Some(day.strftime("%d-%m-%Y").to_string())
    });
    match day {
        Some(day) => day,
        None if date.is_empty() => "datum onbekend".into(),
        None => date.into(),
    }
}

/// Spec 001, F9.
fn details(cell: &Cell) -> Vec<String> {
    let evaluations = cell.evaluations.iter().map(|evaluation| {
        let date = shown_date(&evaluation.date);
        let assessor = evaluation.assessor.as_deref().unwrap_or("onbekend");
        format!("Niveau {} · {date} · {assessor}", evaluation.level)
    });
    let pending = cell.pending.iter().map(|pending| {
        let title = pending.title.as_deref().filter(|title| !title.is_empty());
        format!(
            "? {} · {} {}",
            title.unwrap_or("Evaluatieverzoek"),
            pending.submitted_to(),
            shown_date(&pending.date),
        )
    });
    let lines: Vec<String> = evaluations.chain(pending).collect();
    if lines.is_empty() {
        return lines;
    }
    [cell.skill.name.to_string()]
        .into_iter()
        .chain(lines)
        .collect()
}

impl OverviewPage {
    pub(super) fn table(&self, overview: &Overview, cx: &mut Context<Self>) -> AnyElement {
        if self.lines.is_empty() {
            return self.empty_table(overview, cx).into_any_element();
        }
        let extra = self
            .columns
            .iter()
            .map(|column| width(*column, self.table).0);
        let skills = match self.table {
            StudentTable::Overview => SKILL * LEF.len() as f32 + HIDE,
            StudentTable::List => 0.,
        };
        let needed = 2. * SIDE + NAME + skills + extra.sum::<f32>();
        let list = uniform_list(
            "students",
            self.lines.len(),
            cx.processor(|this, range: Range<usize>, _: &mut Window, cx| {
                range.map(|place| this.line(place, cx)).collect()
            }),
        );
        let table = div()
            .min_w(px(needed))
            .w_full()
            .h_full()
            // Room for the scrollbar.
            .pb(px(12.))
            .flex()
            .flex_col()
            .text_size(px(14.))
            .whitespace_nowrap()
            .child(self.header(overview, cx))
            .child(list.track_scroll(&self.list_scroll).flex_1().min_h_0());
        let table = div()
            .id("table")
            .size_full()
            .overflow_x_scroll()
            .track_scroll(&self.scroll)
            .child(table);
        let list = self.list_scroll.0.borrow().base_handle.clone();
        div()
            .flex_1()
            .min_h_0()
            .relative()
            .child(table)
            .child(Scrollbar::new("scrollbar-down", list, Axis::Vertical))
            .child(Scrollbar::new(
                "scrollbar-sideways",
                self.scroll.clone(),
                Axis::Horizontal,
            ))
            .into_any_element()
    }

    fn empty_table(&self, overview: &Overview, cx: &mut Context<Self>) -> Div {
        let empty = div()
            .flex_1()
            .debug_selector(|| "empty-table".into())
            .px(px(SIDE))
            .py(px(16.))
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .text_color(theme::text_muted());
        if self.filters.who == Who::NotHidden && overview.is_all_hidden() {
            let show = "Toon alle studenten van wie je het portfolio kunt zien";
            return empty.child("Je hebt alle studenten verborgen.").child(
                div()
                    .id(show)
                    .debug_selector(|| show.into())
                    .underline()
                    .cursor_pointer()
                    .child(show)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let filters = Filters {
                            who: Who::Shared,
                            ..this.filters.clone()
                        };
                        this.filter(filters, cx);
                    })),
            );
        }
        empty.child("Geen studenten die aan deze filters voldoen.")
    }

    fn header(&self, overview: &Overview, cx: &Context<Self>) -> Div {
        let is_overview = self.table == StudentTable::Overview;
        let skills = LEF
            .iter()
            .enumerate()
            .filter(|_| is_overview)
            .map(|(place, skill)| {
                let line = div()
                    .absolute()
                    .top_0()
                    .left(px(1.))
                    .right(px(1.))
                    .h(px(3.))
                    .bg(theme::category(skill.category));
                let title = self.sort_button(SortKey::Skill(place), skill.code, skill.name, cx);
                skill_cell()
                    .h_full()
                    .relative()
                    .items_center()
                    .child(line)
                    .child(title)
            });
        let columns = self.columns.iter().map(|column| {
            let full = overview.column_title(*column);
            let title = match column {
                Column::Semester if is_overview => "Sem".into(),
                _ => full.clone(),
            };
            let hint = match column {
                Column::Custom(id) => overview.custom_column(*id).map_or(full, |column| {
                    let details = &column.details;
                    match details.description.as_str() {
                        "" => details.name.clone(),
                        description => format!("{}: {description}", details.name),
                    }
                }),
                _ => full,
            };
            let sort = self.sort_button(SortKey::Column(*column), title, hint, cx);
            column_cell(*column, self.table)
                .flex()
                .items_center()
                .gap(px(5.))
                .when(!is_overview, |cell| cell.children(self.pencil(*column, cx)))
                .child(sort)
        });
        line()
            .border_t_0()
            .h(px(32.))
            .flex_none()
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme::text_muted())
            .child(name_cell().child(self.sort_button(SortKey::Name, "Student", "Student", cx)))
            .children(skills)
            .children(columns)
            .when(is_overview, |line| {
                line.child(div().w(px(HIDE)).flex_none())
            })
    }

    /// Spec 001, F18.
    fn sort_button(
        &self,
        key: SortKey,
        title: impl Into<String>,
        hint: impl Into<String>,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let title = title.into();
        let arrow = match (self.sort.key == key, self.sort.is_descending) {
            (false, _) => "",
            (true, false) => " ↑",
            (true, true) => " ↓",
        };
        let name = format!("sorteer {title}");
        div()
            .id(gpui::SharedString::from(name.clone()))
            .debug_selector(|| name)
            .cursor_pointer()
            .child(format!("{title}{arrow}"))
            .tooltip(tooltip([hint.into()]))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.sort = this.sort.clicked(key);
                this.arrange(cx);
            }))
    }

    fn line(&self, place: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(overview) = &self.overview else {
            return line().into_any_element();
        };
        match self.lines.get(place) {
            Some(Line::Group {
                title,
                subtitle,
                colour,
                count,
            }) => {
                let colour = colour.as_deref().and_then(theme::stored);
                let stripe = div()
                    .w(px(4.))
                    .h(px(18.))
                    .rounded(px(2.))
                    .bg(colour.unwrap_or_else(theme::dot_grey));
                let students = if *count == 1 { "student" } else { "studenten" };
                let selector = format!("groep {title}");
                line()
                    .debug_selector(|| selector)
                    .gap(px(8.))
                    .bg(theme::group_header())
                    .child(stripe)
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(title.clone()))
                    .child(
                        div()
                            .text_color(theme::text_muted())
                            .child(subtitle.clone()),
                    )
                    // Not at the right: that part may be out of view.
                    .child(
                        div()
                            .text_color(theme::text_muted())
                            .child(format!("{count} {students}")),
                    )
                    .into_any_element()
            }
            Some(Line::Student(student)) if self.table == StudentTable::List => self
                .listed(place, &overview.students[*student], cx)
                .into_any_element(),
            Some(Line::Student(student)) => self
                .student(place, &overview.students[*student], cx)
                .into_any_element(),
            None => line().into_any_element(),
        }
    }

    fn student(&self, place: usize, row: &StudentRow, cx: &mut Context<Self>) -> Div {
        let mut sub = Vec::new();
        if !row.has_access {
            sub.push("portfolio niet gedeeld".to_string());
        }
        sub.extend(row.semester.map(|semester| format!("Sem {semester}")));
        let role = row.squad_role.as_ref();
        let has_assessment = !row.progress.full_assessments.is_empty();
        let name = name_cell()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(row.name.clone()),
            )
            .children(role.map(|role| tag(role.code.clone(), theme::role())))
            .when(has_assessment, |name| {
                name.child(tag("Assessment ingeleverd", theme::assessment()))
            })
            .child(
                div()
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(theme::text_muted())
                    .child(sub.join(" · ")),
            );
        let cells = row.progress.cells.iter().enumerate();
        let cells = cells.map(|(skill, cell)| skill_cell().child(self.level(place, skill, cell)));
        let columns = self.columns.iter().map(|column| {
            let cell = column_cell(*column, self.table);
            if let Some(offer) = self.offer(place, row, *column, cx) {
                return cell.flex().items_center().gap(px(4.)).children(offer);
            }
            if let Column::Custom(id) = *column {
                return cell.child(self.custom_cell(place, row, id, cx));
            }
            if *column == Column::Guild && !row.guilds.is_empty() {
                return cell.child(guild_dots(row));
            }
            cell.truncate()
                .child(row.text(*column).unwrap_or_else(|| "–".into()))
        });
        let selector = format!("student {}", row.name);
        line()
            .debug_selector(|| selector)
            .when(!row.has_access, |line| {
                line.bg(theme::group_header())
                    .text_color(theme::text_faint())
            })
            .when(row.is_hidden, |line| line.opacity(0.55))
            .child(name)
            .children(cells)
            .children(columns)
            .child(hide_button(place, row, cx))
    }

    /// Spec 001, F6, F7, F9.
    fn level(&self, line: usize, skill: usize, cell: &Cell) -> Stateful<Div> {
        let kind = match (&cell.pending, cell.colour()) {
            (Some(pending), _) if pending.to_me => "pending",
            (Some(_), _) => "pending_other",
            (None, CellColour::None) => "n0",
            (None, CellColour::One) => "n1",
            (None, CellColour::TwoOrMore) => "n2",
            (None, CellColour::Grey | CellColour::NoAccess) => "",
        };
        let (mut colour, mut mark) = colours(kind);
        if self.has_colour_off(kind) {
            colour = theme::plain();
            mark = colour.text;
        }
        let text = cell.text();
        // Only the "?" has a colour of its own.
        let (levels, has_mark) = match text.strip_suffix('?') {
            Some(levels) if cell.pending.is_some() => (levels.to_string(), true),
            _ => (text, false),
        };
        let selector = format!("cel {line} {}", cell.skill.code);
        let label = div()
            .id(("cell", line * LEF.len() + skill))
            .debug_selector(|| selector)
            .min_w(px(38.))
            .h(px(24.))
            .px(px(5.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(colour.text)
            .child(levels)
            .when(has_mark, |label| {
                label.child(
                    div()
                        .text_color(mark)
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .child("?"),
                )
            });
        let label = if cell.colour() == CellColour::NoAccess {
            label
                .font_weight(FontWeight::NORMAL)
                .text_color(theme::text_faint())
        } else {
            label.bg(colour.background)
        };
        let details = details(cell);
        label.when(!details.is_empty(), |label| label.tooltip(tooltip(details)))
    }

    pub(super) fn footer(&self, overview: &Overview) -> Div {
        let shown = self.students_on_screen().unwrap_or_default().len();
        let total = overview.students.len();
        div()
            .flex_none()
            .px(px(SIDE))
            .py(px(12.))
            .border_t_1()
            .border_color(theme::border())
            .text_size(px(13.))
            .text_color(theme::text_muted())
            .debug_selector(|| format!("{shown} van {total} studenten"))
            .child(format!("{shown} van {total} studenten"))
    }
}

/// Spec 048, F2.
pub(super) fn guild_dots(row: &StudentRow) -> Div {
    let guilds = row.guilds.iter().map(|member| {
        let colour = theme::stored(&member.guild.colour);
        let dot = div()
            .size(px(9.))
            .rounded_full()
            .bg(colour.unwrap_or_else(theme::dot_grey));
        div()
            .flex()
            .items_center()
            .gap(px(5.))
            .child(dot)
            .child(member.guild.code.clone())
    });
    div().flex().gap(px(8.)).children(guilds)
}

/// Spec 019, F4, F5.
fn hide_button(place: usize, row: &StudentRow, cx: &mut Context<OverviewPage>) -> Div {
    let (id, is_hidden) = (row.id, row.is_hidden);
    let (drawing, hint) = if is_hidden {
        (Icon::Eye, "Weer tonen in dit overzicht")
    } else {
        (Icon::EyeOff, "Verbergen in dit overzicht")
    };
    let selector = format!("verberg {}", row.name);
    let button = div()
        .id(("hide", place))
        .debug_selector(|| selector)
        .p(px(5.))
        .rounded(px(6.))
        .cursor_pointer()
        .hover(|style| style.bg(theme::border()))
        .child(icon(drawing, px(18.)).text_color(theme::text_muted()))
        .tooltip(tooltip([hint]))
        .on_click(cx.listener(move |this, _, _, cx| this.set_hidden(id, !is_hidden, cx)));
    div()
        .w(px(HIDE))
        .flex_none()
        .flex()
        .justify_end()
        .child(button)
}
