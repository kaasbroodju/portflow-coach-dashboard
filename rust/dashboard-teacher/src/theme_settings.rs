//! The section "Thema's" in the settings: what the user always looks for (spec 089, F1).

use std::collections::HashSet;
use std::sync::Arc;

use domain::{LEF, Theme, ThemeDraft, ThemeStore};
use gpui::prelude::*;
use gpui::{Context, Div, Entity, FontWeight, SharedString, Stateful, Window, div, px};
use jiff::Timestamp;
use local_repository::Database;
use ollama_agent::{AheadWorker, ThemeChecker};
use ui::{Emphasis, TextField, button, checkbox, theme, tooltip};

use crate::evaluation_parts::skill_code;
use crate::parts::{confirmation, counted, labelled, line_button, muted, problem_line};

#[derive(Clone)]
pub struct ThemeParts {
    pub checker: Arc<ThemeChecker>,
    pub ahead: Arc<AheadWorker>,
    /// For the window: it can hide the names of students.
    pub store: Arc<Database>,
}

struct Form {
    /// None for a new theme.
    id: Option<i64>,
    title: Entity<TextField>,
    description: Entity<TextField>,
    skills: HashSet<&'static str>,
    is_active: bool,
}

pub struct ThemeSettings {
    store: Arc<Database>,
    themes: Vec<Theme>,
    form: Option<Form>,
    removing: Option<i64>,
    problem: Option<SharedString>,
}

impl ThemeSettings {
    pub fn new(store: Arc<Database>) -> Self {
        Self {
            store,
            themes: Vec::new(),
            form: None,
            removing: None,
            problem: None,
        }
    }

    /// When the settings open.
    pub fn open(&mut self, cx: &mut Context<Self>) {
        self.form = None;
        self.removing = None;
        self.problem = None;
        self.reload(cx);
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        match self.store.themes() {
            Ok(themes) => self.themes = themes,
            Err(error) => {
                let problem = format!("De thema's kunnen niet worden gelezen: {error}");
                self.problem = Some(problem.into());
            }
        }
        cx.notify();
    }

    /// Below the title of the folded section.
    pub fn summary(&self) -> SharedString {
        let active = self.themes.iter().filter(|theme| theme.is_active).count();
        match (self.themes.len(), active) {
            (0, _) => "Waar jij bij een evaluatie altijd naar kijkt".into(),
            (all, active) if all == active => counted(all, "thema", "thema's").into(),
            (all, active) => {
                format!("{}, waarvan {active} aan", counted(all, "thema", "thema's")).into()
            }
        }
    }

    fn edit(&mut self, id: Option<i64>, cx: &mut Context<Self>) {
        let theme = match id.map(|id| self.store.theme_as_written(id)).transpose() {
            Ok(theme) => theme.flatten(),
            Err(error) => {
                let problem = format!("Het thema kan niet worden gelezen: {error}");
                self.problem = Some(problem.into());
                return cx.notify();
            }
        };
        let field = |hint: &'static str, rows, text: Option<&str>, cx: &mut Context<Self>| {
            let text = text.unwrap_or_default().to_string();
            cx.new(|cx| {
                let mut field = TextField::new(hint, cx).rows(rows);
                field.set_text(text, cx);
                field
            })
        };
        let theme = theme.as_ref();
        let title = theme.map(|theme| &*theme.title);
        let description = theme.map(|theme| &*theme.description);
        let hint = "bijvoorbeeld: bronvermelding in de tekst én een bronnenlijst, geen losse links";
        let skills = LEF.iter().map(|skill| skill.code);
        let skills = skills.filter(|code| {
            theme.is_some_and(|theme| theme.skills.iter().any(|skill| skill == code))
        });
        self.form = Some(Form {
            id: theme.map(|theme| theme.id),
            title: field("bijvoorbeeld APA of IEEE", 1, title, cx),
            description: field(hint, 4, description, cx),
            skills: skills.collect(),
            is_active: theme.is_none_or(|theme| theme.is_active),
        });
        self.removing = None;
        self.problem = None;
        cx.notify();
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let Some(form) = &self.form else {
            return;
        };
        let draft = ThemeDraft {
            title: form.title.read(cx).text().into(),
            description: form.description.read(cx).text().into(),
            skills: form.skills.iter().map(|code| (*code).into()).collect(),
            is_active: form.is_active,
        };
        let saved = draft.checked(&LEF).map_err(SharedString::from);
        let saved = saved.and_then(|draft| {
            let saved = self.store.save_theme(form.id, &draft, Timestamp::now());
            saved.map_err(|error| format!("Het thema is niet opgeslagen: {error}").into())
        });
        match saved {
            Ok(_) => self.open(cx),
            Err(problem) => {
                self.problem = Some(problem);
                cx.notify();
            }
        }
    }

    fn remove(&mut self, id: i64, cx: &mut Context<Self>) {
        match self.store.delete_theme(id) {
            Ok(()) => self.open(cx),
            Err(error) => {
                let problem = format!("Het thema is niet verwijderd: {error}");
                self.problem = Some(problem.into());
                cx.notify();
            }
        }
    }

    fn change(&mut self, change: impl FnOnce(&mut Form), cx: &mut Context<Self>) {
        if let Some(form) = &mut self.form {
            change(form);
        }
        cx.notify();
    }

    fn form(&self, form: &Form, cx: &Context<Self>) -> Div {
        let skills = LEF.iter().map(|skill| {
            let code = skill.code;
            checkbox(code, form.skills.contains(code))
                .tooltip(tooltip([skill.name]))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let change = |form: &mut Form| {
                        if !form.skills.remove(code) {
                            form.skills.insert(code);
                        }
                    };
                    this.change(change, cx);
                }))
        });
        let skills = div()
            .flex()
            .flex_wrap()
            .gap_x(px(18.))
            .gap_y(px(8.))
            .children(skills);
        let active = checkbox("Toetsen bij evaluaties", form.is_active);
        let cancel = button("Annuleren", Emphasis::Plain)
            .on_click(cx.listener(|this, _, _, cx| this.open(cx)));
        let save = button("Thema opslaan", Emphasis::Primary)
            .on_click(cx.listener(|this, _, _, cx| this.save(cx)));
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(labelled("Titel", form.title.clone()))
            .child(labelled("Waar kijk je naar?", form.description.clone()))
            .child(labelled("Bij welke vaardigheden?", skills))
            .child(active.on_click(cx.listener(|this, _, _, cx| {
                this.change(|form| form.is_active = !form.is_active, cx);
            })))
            .children(self.problem.clone().map(problem_line))
            .child(div().flex().gap(px(8.)).child(cancel).child(save))
    }

    fn theme(&self, place: usize, shown: &Theme, cx: &Context<Self>) -> Stateful<Div> {
        let id = shown.id;
        let line = div()
            .id(("theme", place))
            .pt(px(14.))
            .border_t_1()
            .border_color(theme::border())
            .flex()
            .flex_col()
            .gap(px(4.));
        if let Some(form) = self.form.as_ref().filter(|form| form.id == Some(id)) {
            return line.child(self.form(form, cx));
        }
        if self.removing == Some(id) {
            let cancel = button("Annuleren", Emphasis::Plain)
                .on_click(cx.listener(|this, _, _, cx| this.open(cx)));
            let delete = button("Verwijderen", Emphasis::Caution)
                .on_click(cx.listener(move |this, _, _, cx| this.remove(id, cx)));
            return line.child(confirmation(
                format!("Thema \"{}\" verwijderen?", shown.title),
                "Ook wat er bij evaluaties over gevonden is, verdwijnt.".into(),
                cancel,
                delete,
            ));
        }
        let skills = LEF.iter().enumerate().filter(|(_, skill)| {
            let mut codes = shown.skills.iter();
            codes.any(|code| code == skill.code)
        });
        let edit = line_button("Bewerken", &shown.title)
            .on_click(cx.listener(move |this, _, _, cx| this.edit(Some(id), cx)));
        let remove = line_button("Verwijderen", &shown.title).on_click(cx.listener(
            move |this, _, _, cx| {
                this.form = None;
                this.removing = Some(id);
                cx.notify();
            },
        ));
        let head = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(shown.title.clone()),
            )
            .children(skills.map(|(place, skill)| skill_code(place, skill)))
            .when(!shown.is_active, |head| head.child(muted("staat uit")))
            .child(div().flex_1())
            .child(edit)
            .child(remove);
        let selector = format!("thema {}", shown.title);
        line.debug_selector(|| selector)
            .child(head)
            .child(shown.description.clone())
    }
}

impl Render for ThemeSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let about = "Een thema is iets waar jij bij een vaardigheid altijd naar kijkt. Op de \
                     evaluatiepagina wijst de AI aan wat niet gevonden is. Het blijft een \
                     signaal: jij beoordeelt.";
        let themes = self.themes.iter().enumerate();
        let themes: Vec<Stateful<Div>> = themes
            .map(|(place, theme)| self.theme(place, theme, cx))
            .collect();
        let new = self.form.as_ref().filter(|form| form.id.is_none());
        let new = new.map(|form| self.form(form, cx));
        let problem = self.problem.clone().filter(|_| self.form.is_none());
        let add = self.form.is_none().then(|| {
            let add = button("+ Thema toevoegen", Emphasis::Plain)
                .on_click(cx.listener(|this, _, _, cx| this.edit(None, cx)));
            div().flex().child(add)
        });
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(muted(about))
            .children(problem.map(problem_line))
            .children(themes)
            .children(new)
            .children(add)
    }
}
