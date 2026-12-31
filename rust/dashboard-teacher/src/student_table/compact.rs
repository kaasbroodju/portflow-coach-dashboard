//! The compact table: only to read, per project (spec 029, F7-F11; spec 068, F4).

use std::collections::HashMap;
use std::ops::Range;

use domain::{Column, ColumnKind, Group, LEF, Overview, StudentRow};
use gpui::prelude::*;
use gpui::{AnyElement, Axis, Context, Div, FontWeight, Pixels, Window, div, px, uniform_list};
use ui::{Scrollbar, scrolls_first, theme, tooltip};

use super::table::{
    BAR, HEADER, SIDE, column_cell, column_hint, guild_dots, name_cell, role_text, skill_title,
};
use super::{TableView, assessment_mark, chart_card};
use crate::evaluation_parts::tag;
use crate::parts::{muted, students_text};

const LINE: Pixels = px(28.);

pub struct CompactLine {
    /// The place in `Overview::students`.
    student: usize,
    /// A line above it separates the projects.
    is_first_of_project: bool,
}

pub(super) fn lines(projects: &[Group], places: &HashMap<i64, usize>) -> Vec<CompactLine> {
    let projects = projects.iter().flat_map(|project| {
        let students = project.students.iter().enumerate();
        students.map(|(place, row)| CompactLine {
            student: places[&row.id],
            is_first_of_project: place == 0,
        })
    });
    projects.collect()
}

fn line() -> Div {
    div()
        .w_full()
        .h(LINE)
        .px(px(SIDE))
        .flex()
        .items_center()
        .border_t_1()
}

impl TableView {
    /// At most this high; the lines scroll.
    pub fn compact_card(
        &self,
        most: Pixels,
        nobody: &'static str,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let overview = self.overview.as_ref()?;
        let shown = chart_card("Voortgang");
        if self.compact.is_empty() {
            return Some(shown.child(muted(nobody).debug_selector(|| nobody.into())));
        }
        let list = uniform_list(
            "compact",
            self.compact.len(),
            cx.processor(|this, range: Range<usize>, _: &mut Window, cx| {
                range.map(|place| this.compact_line(place, cx)).collect()
            }),
        );
        let table = div()
            .min_w(px(self.needed_width()))
            .size_full()
            .pb(BAR)
            .flex()
            .flex_col()
            .text_size(px(13.))
            .whitespace_nowrap()
            .child(self.compact_header(overview))
            .child(list.track_scroll(&self.compact_scroll).flex_1().min_h_0());
        let table = div()
            .id("compact-table")
            .size_full()
            .overflow_x_scroll()
            .restrict_scroll_to_axis()
            .child(table);
        let handle = self.compact_scroll.0.borrow().base_handle.clone();
        let height = HEADER + LINE * self.compact.len() + BAR;
        let table = scrolls_first(div().id("compact-scrolled"), handle.clone())
            .relative()
            .mx(px(-SIDE))
            .h(height.min(most))
            .child(table)
            .child(Scrollbar::new("compact-down", handle, Axis::Vertical));
        let count = students_text(self.compact.len());
        let selector = format!("compact {count}");
        Some(
            shown
                .child(table)
                .child(muted(count).debug_selector(|| selector)),
        )
    }

    fn compact_header(&self, overview: &Overview) -> Div {
        let columns = self.columns.iter().enumerate();
        let columns = columns.flat_map(|(place, column)| {
            if *column == Column::Levels {
                let skills = LEF.iter().enumerate().map(|(place, skill)| {
                    let title = div()
                        .id(("compact-skill", place))
                        .child(skill.code)
                        .tooltip(tooltip([skill.name]));
                    skill_title(skill, self.colours.cell_width()).child(title)
                });
                return skills.collect();
            }
            let title = match column {
                Column::Semester => "Sem".into(),
                _ => overview.column_title(*column),
            };
            let title = div()
                .id(("compact-column", place))
                .child(title)
                .tooltip(tooltip([column_hint(overview, *column)]));
            vec![column_cell(*column, self.table).child(title)]
        });
        let columns: Vec<Div> = columns.collect();
        line()
            .border_t_0()
            .h(HEADER)
            .flex_none()
            .text_size(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme::text_muted())
            .child(name_cell().child("Student"))
            .children(columns)
    }

    fn compact_line(&self, place: usize, cx: &mut Context<Self>) -> AnyElement {
        let shown = self.overview.as_ref().zip(self.compact.get(place));
        let Some((overview, compact)) = shown else {
            return line().into_any_element();
        };
        let row = &overview.students[compact.student];
        let selector = format!("compact {}", row.name);
        let name = self
            .name_link("name".into(), row, cx)
            .debug_selector(|| selector);
        let code = row.squad_role.as_ref().map(|role| role.code.clone());
        let name = name_cell()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(name)
            .children(code.map(|code| tag(code, theme::role())))
            .children(assessment_mark(row, cx));
        let columns = self.columns.iter().flat_map(|column| match column {
            Column::Levels => self.levels(place, "compacte cel", row, cx),
            _ => {
                let cell = column_cell(*column, self.table).truncate();
                vec![cell.child(column_value(overview, place, row, *column))]
            }
        });
        let columns: Vec<Div> = columns.collect();
        let border = if compact.is_first_of_project && place > 0 {
            theme::dot_grey()
        } else {
            theme::card()
        };
        line()
            .border_color(border)
            .when(!row.has_access, |line| {
                line.bg(theme::group_header())
                    .text_color(theme::text_faint())
            })
            .id(("compact-line", place))
            .child(name)
            .children(columns)
            .into_any_element()
    }
}

/// What a column says about a student, only to read.
pub fn column_value(
    overview: &Overview,
    place: usize,
    row: &StudentRow,
    column: Column,
) -> AnyElement {
    if column == Column::Guild && !row.guilds.is_empty() {
        return guild_dots(row).into_any_element();
    }
    let Some(text) = row.text(column) else {
        return "–".into_any_element();
    };
    match column {
        Column::Role => role_text(place, text, row).into_any_element(),
        Column::Custom(id) => {
            let own = overview.custom_column(id);
            let is_percentage = own.is_some_and(|own| own.details.kind == ColumnKind::Percentage);
            let unit = if is_percentage { "%" } else { "" };
            format!("{text}{unit}").into_any_element()
        }
        _ => text.into_any_element(),
    }
}
