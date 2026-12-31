//! Beheer › Kolommen: the user's own columns (spec 024, K1-K5; spec 027).

use std::sync::Arc;

use domain::{
    ColumnDetails, ColumnKind, ColumnStore, Direction, ListedColumn, StoreError, check_column,
    column_counts,
};
use gpui::prelude::*;
use gpui::{
    Context, Div, Entity, EventEmitter, FontWeight, Point, ScrollHandle, SharedString, Stateful,
    Window, div, px,
};
use ui::{Emphasis, Select, TextField, button};

use crate::parts::{
    ListChanged, card, confirmation, counts_bar, heading, labelled, line_button, list_line,
    move_button, muted, problem_line, students_text,
};

struct Form {
    /// None for a new column.
    id: Option<i64>,
    kind: ColumnKind,
    code: Entity<TextField>,
    name: Entity<TextField>,
    description: Entity<TextField>,
}

pub struct ColumnsPage {
    store: Arc<dyn ColumnStore>,
    columns: Vec<ListedColumn>,
    /// None shows the columns.
    form: Option<Form>,
    /// The column that is deleted after one more click.
    deleting: Option<i64>,
    problem: Option<SharedString>,
    scroll: ScrollHandle,
}

impl EventEmitter<ListChanged> for ColumnsPage {}

impl ColumnsPage {
    pub fn new(store: Arc<dyn ColumnStore>) -> Self {
        Self {
            store,
            columns: Vec::new(),
            form: None,
            deleting: None,
            problem: None,
            scroll: ScrollHandle::new(),
        }
    }

    pub fn open(&mut self, cx: &mut Context<Self>) {
        self.show(None, cx);
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        match self.store.own_columns() {
            Ok(columns) => self.columns = columns,
            Err(_) => self.problem = Some("De gegevens konden niet worden gelezen.".into()),
        }
        cx.notify();
    }

    pub fn subpage(&self) -> Option<&'static str> {
        let form = self.form.as_ref()?;
        Some(match form.id {
            Some(_) => "Kolom bewerken",
            None => "Kolom toevoegen",
        })
    }

    fn show(&mut self, form: Option<Form>, cx: &mut Context<Self>) {
        self.form = form;
        self.deleting = None;
        self.problem = None;
        self.scroll.set_offset(Point::default());
        self.reload(cx);
    }

    fn open_form(&mut self, id: Option<i64>, details: &ColumnDetails, cx: &mut Context<Self>) {
        let mut field = |hint: &'static str, text: &str| {
            let text = text.to_string();
            cx.new(|cx| {
                let mut field = TextField::new(hint, cx);
                field.set_text(text, cx);
                field
            })
        };
        let form = Form {
            id,
            kind: details.kind,
            code: field("bijvoorbeeld AW", &details.code),
            name: field("bijvoorbeeld Aanwezigheid", &details.name),
            description: field("wat er in de kolom staat", &details.description),
        };
        self.show(Some(form), cx);
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let Some(form) = &self.form else {
            return;
        };
        let text = |field: &Entity<TextField>| field.read(cx).text().to_string();
        let details = ColumnDetails {
            code: text(&form.code),
            name: text(&form.name),
            description: text(&form.description),
            kind: form.kind,
        };
        match check_column(&self.columns, form.id, &details) {
            Ok(details) => {
                let saved = self.store.save_column(form.id, &details);
                self.changed(saved, cx);
            }
            Err(problem) => {
                self.problem = Some(problem.into());
                cx.notify();
            }
        }
    }

    /// Back to the columns when it worked.
    fn changed(&mut self, result: Result<(), StoreError>, cx: &mut Context<Self>) {
        if result.is_ok() {
            self.show(None, cx);
            cx.emit(ListChanged);
        } else {
            self.problem = Some("De wijziging kon niet worden bewaard.".into());
            cx.notify();
        }
    }

    fn add_button(cx: &mut Context<Self>) -> Stateful<Div> {
        button("+ Kolom toevoegen", Emphasis::Primary).on_click(
            cx.listener(|this, _, _, cx| this.open_form(None, &ColumnDetails::default(), cx)),
        )
    }

    fn nothing(cx: &mut Context<Self>) -> Div {
        card()
            .debug_selector(|| "nothing".into())
            .p(px(28.))
            .flex()
            .flex_col()
            .items_start()
            .gap(px(12.))
            .child(heading("Nog geen eigen kolommen."))
            .child(muted(
                "Een eigen kolom staat in het Overzicht en de Studentenlijst naast de vaste \
                 kolommen. Je vult de waarde per student in de tabel in: een percentage, vrije \
                 tekst of een keuze uit een lijst.",
            ))
            .child(Self::add_button(cx))
    }

    fn table(&self, cx: &mut Context<Self>) -> Div {
        let last = self.columns.len() - 1;
        let lines = self.columns.iter().enumerate().map(|(place, listed)| {
            let (id, details) = (listed.column.id, &listed.column.details);
            let texts = div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(details.name.clone()),
                )
                .when(!details.description.is_empty(), |texts| {
                    texts.child(muted(details.description.clone()))
                });
            let step = |direction, is_possible, cx: &mut Context<Self>| {
                move_button(direction, &details.code, is_possible).on_click(cx.listener(
                    move |this, _, _, cx| {
                        let moved = this.store.move_column(id, direction);
                        this.changed(moved, cx);
                    },
                ))
            };
            let current = details.clone();
            let edit = line_button("Bewerken", &details.code).on_click(
                cx.listener(move |this, _, _, cx| this.open_form(Some(id), &current, cx)),
            );
            let delete = line_button("Verwijderen", &details.code).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.deleting = Some(id);
                    cx.notify();
                },
            ));
            let line = list_line(&details.code)
                .child(texts)
                .child(div().w(px(100.)).flex_none().child(details.kind.name()))
                .child(
                    div()
                        .w(px(110.))
                        .flex_none()
                        .child(students_text(listed.students)),
                )
                .child(step(Direction::Up, place > 0, cx))
                .child(step(Direction::Down, place < last, cx))
                .child(edit)
                .child(delete);
            div()
                .id(("column", id as usize))
                .child(line)
                .children(self.confirmation(listed, cx))
        });
        let lines: Vec<_> = lines.collect();
        let head = div()
            .pb(px(8.))
            .flex()
            .gap(px(14.))
            .text_size(px(13.))
            .text_color(ui::theme::text_muted())
            .child(div().w(px(170.)).flex_none().child("Code"))
            .child(div().flex_1().child("Naam"))
            .child(div().w(px(100.)).flex_none().child("Type"))
            // As wide as the counts and the buttons together.
            .child(div().w(px(428.)).flex_none().child("Ingevuld"));
        card().p(px(20.)).child(head).children(lines).child(
            muted(
                "In deze volgorde staan de kolommen in het Overzicht en de Studentenlijst. \
                     Welke je ziet, kies je daar met de knop Kolommen.",
            )
            .pt(px(12.)),
        )
    }

    /// Spec 024, K5.
    fn confirmation(&self, listed: &ListedColumn, cx: &mut Context<Self>) -> Option<Div> {
        let column = &listed.column;
        let id = column.id;
        if self.deleting != Some(id) {
            return None;
        }
        let mut consequence = match listed.students {
            0 => "Er is nog geen enkele waarde ingevuld.".to_string(),
            1 => "1 student heeft een waarde in deze kolom; die waarde verdwijnt ook.".into(),
            count => format!(
                "{count} studenten hebben een waarde in deze kolom; die waarden verdwijnen ook."
            ),
        };
        if column.details.kind == ColumnKind::Choice {
            consequence += " De keuzelijst van deze kolom verdwijnt mee.";
        }
        let cancel =
            button("Niet verwijderen", Emphasis::Plain).on_click(cx.listener(|this, _, _, cx| {
                this.deleting = None;
                cx.notify();
            }));
        let delete = button("Definitief verwijderen", Emphasis::Primary).on_click(cx.listener(
            move |this, _, _, cx| {
                let deleted = this.store.delete_column(id);
                this.changed(deleted, cx);
            },
        ));
        let title = format!("Kolom {} verwijderen?", column.details.name);
        let question = confirmation(title, consequence, cancel, delete);
        Some(div().pb(px(12.)).child(question))
    }

    /// Spec 024, K2, K3.
    fn form(&self, form: &Form, cx: &mut Context<Self>) -> Div {
        let kind = if form.id.is_some() {
            let hint = "ligt vast; wil je een ander type, maak dan een nieuwe kolom";
            muted(format!("{} ({hint})", form.kind.name()))
        } else {
            let kinds = ColumnKind::ALL.map(|kind| kind.name().into());
            let chosen = ColumnKind::ALL.iter().position(|kind| *kind == form.kind);
            let page = cx.entity();
            let choose = Select::new(
                "type",
                kinds,
                chosen.unwrap_or_default(),
                move |place, _, cx| {
                    page.update(cx, |page, cx| {
                        if let Some(form) = &mut page.form {
                            form.kind = ColumnKind::ALL[place];
                        }
                        cx.notify();
                    });
                },
            );
            let hint = format!(
                "{} Het type kun je later niet meer wijzigen.",
                form.kind.hint()
            );
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap(px(6.))
                .child(choose)
                .child(muted(hint))
        };
        let cancel = button("Annuleren", Emphasis::Plain)
            .on_click(cx.listener(|this, _, _, cx| this.show(None, cx)));
        let save = button("Opslaan", Emphasis::Primary)
            .on_click(cx.listener(|this, _, _, cx| this.save(cx)));
        card()
            .max_w(px(640.))
            .p(px(28.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(labelled(
                "Code (kort, staat boven de kolom)",
                form.code.clone(),
            ))
            .child(labelled("Naam", form.name.clone()))
            .child(labelled(
                "Beschrijving (niet verplicht; te zien met de muis op de kolomtitel)",
                form.description.clone(),
            ))
            .child(labelled("Type", kind))
            .child(div().flex().gap(px(8.)).child(cancel).child(save))
    }
}

impl Render for ColumnsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match &self.form {
            Some(form) => self.form(form, cx),
            None if self.columns.is_empty() => Self::nothing(cx),
            None => {
                let bar = counts_bar(column_counts(&self.columns))
                    .child(div().flex_1())
                    .child(Self::add_button(cx));
                div()
                    .flex()
                    .flex_col()
                    .gap(px(20.))
                    .child(bar)
                    .child(self.table(cx))
            }
        };
        div()
            .id("columns")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(32.))
            .py(px(24.))
            .flex()
            .flex_col()
            .gap(px(20.))
            .children(self.problem.clone().map(problem_line))
            .child(content)
    }
}
