//! Filling in the user's own columns in the table (spec 001, F8; spec 024, G1).

use crate::parts::muted;
use domain::{ColumnKind, StudentField, StudentRow};
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Entity, FocusHandle, Focusable, KeyDownEvent, SharedString, Subscription,
    Window, div, px,
};
use ui::{TextField, shown_with_line, theme, tooltip};

use super::{Line, TableView};

pub(super) struct Editing {
    student: i64,
    column: i64,
    /// The line, because a student can have two.
    place: usize,
    field: Entity<TextField>,
    /// What had the focus before.
    focus: Option<FocusHandle>,
    _leaving: Subscription,
}

impl TableView {
    /// A list, or a text that becomes a field after a click.
    pub(super) fn custom_cell(
        &self,
        place: usize,
        row: &StudentRow,
        column: i64,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(overview) = &self.overview else {
            return div().into_any_element();
        };
        let Some(details) = overview.custom_column(column).map(|own| &own.details) else {
            return div().into_any_element();
        };
        let value = row.custom.get(&column);
        let name = format!("vul {}", details.code);
        if let Some(options) = self.options_of(column) {
            let chosen = value.and_then(|value| value.choice());
            let field = move |item: Option<i64>| StudentField::Custom {
                column,
                value: item.map(|item| item.to_string()).unwrap_or_default(),
            };
            let chosen = chosen.map(|choice| choice.id);
            return self
                .pick(row, name, options, chosen, field, cx)
                .into_any_element();
        }
        let editing = self.editing.as_ref().filter(|editing| {
            (editing.student, editing.column, editing.place) == (row.id, column, place)
        });
        if let Some(editing) = editing {
            return div()
                .pr(px(4.))
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    match event.keystroke.key.as_str() {
                        "enter" => this.save_editing(window, cx),
                        "escape" => {
                            this.problem = None;
                            this.stop_editing(window, cx);
                        }
                        _ => return,
                    }
                    cx.stop_propagation();
                }))
                .child(editing.field.clone())
                .into_any_element();
        }
        let is_empty = value.is_none_or(|value| value.text().is_empty());
        let shown: SharedString = match value.map(|value| value.text()) {
            None | Some("") => "invullen".into(),
            Some(text) if details.kind == ColumnKind::Percentage => format!("{text}%").into(),
            Some(text) => text.to_string().into(),
        };
        // A longer text does not fit in the cell.
        let is_text = details.kind == ColumnKind::Text && value.is_some();
        let hint = is_text.then(|| shown.clone());
        let student = row.id;
        let selector = format!("{name} {}", row.name);
        div()
            .id(SharedString::from(format!("{selector} {place}")))
            .debug_selector(|| selector)
            .min_w(px(40.))
            .ml(px(-4.))
            .px(px(4.))
            .py(px(3.))
            .rounded(px(6.))
            .truncate()
            .cursor_text()
            .hover(|style| style.bg(theme::page()))
            .map(|cell| {
                if is_empty {
                    return cell.child(shown_with_line(muted(shown)));
                }
                cell.child(shown)
            })
            .when_some(hint, |cell, hint| cell.tooltip(tooltip([hint])))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.start_editing(student, column, place, window, cx);
            }))
            .into_any_element()
    }

    fn start_editing(
        &mut self,
        student: i64,
        column: i64,
        place: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Of another cell. Its field may not have heard yet that the focus is gone.
        self.save_editing(window, cx);
        let text = self.stored_value(student, column);
        let field = cx.new(|cx| {
            let mut field = TextField::new("invullen", cx).compact();
            field.set_text(text, cx);
            field.select_everything(cx);
            field
        });
        let focus = field.focus_handle(cx);
        let leaving = cx.on_blur(&focus, window, Self::save_editing);
        self.editing = Some(Editing {
            student,
            column,
            place,
            field,
            focus: window.focused(cx),
            _leaving: leaving,
        });
        window.focus(&focus, cx);
        cx.notify();
    }

    fn stored_value(&self, student: i64, column: i64) -> String {
        let students = self.overview.iter().flat_map(|overview| &overview.students);
        let mut students = students.filter(|row| row.id == student);
        let value = students.next().and_then(|row| row.custom.get(&column));
        value.map(|value| value.text().into()).unwrap_or_default()
    }

    /// Something that is not possible stays in the field, with the reason above the table.
    fn save_editing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(editing), Some(overview)) = (&self.editing, &self.overview) else {
            return;
        };
        let (student, column) = (editing.student, editing.column);
        let typed = editing.field.read(cx).text();
        let Some(own) = overview.custom_column(column) else {
            return self.stop_editing(window, cx);
        };
        match own.check_value(typed) {
            Ok(value) => {
                self.stop_editing(window, cx);
                self.problem = None;
                if value != self.stored_value(student, column) {
                    let field = StudentField::Custom { column, value };
                    let result = self.store.set_field(student, field);
                    self.change(result, cx);
                }
            }
            Err(problem) => {
                self.problem = Some(problem.into());
                cx.notify();
            }
        }
    }

    fn stop_editing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editing) = self.editing.take() else {
            return;
        };
        // Without a focus the shortcuts would not work. After a click elsewhere there is another.
        if editing.field.focus_handle(cx).is_focused(window)
            && let Some(focus) = &editing.focus
        {
            window.focus(focus, cx);
        }
        cx.notify();
    }

    /// The student may be on another line now, or out of sight.
    pub(super) fn keep_editing(&mut self) {
        let (Some(editing), Some(overview)) = (&mut self.editing, &self.overview) else {
            return;
        };
        let is_of_student = |line: &Line| match line {
            Line::Student(place) => overview.students[*place].id == editing.student,
            Line::Group { .. } => false,
        };
        if self.lines.get(editing.place).is_some_and(is_of_student) {
            return;
        }
        match self.lines.iter().position(is_of_student) {
            Some(place) => editing.place = place,
            None => self.editing = None,
        }
    }
}
