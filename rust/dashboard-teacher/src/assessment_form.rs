//! The user's own assessment: a general comment, and a level and a comment per skill. A draft on
//! this computer (spec 055, F5-F9; spec 073, F0).

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use domain::{AskedSkill, Draft, DraftSkill, EvaluationPage, EvaluationStore, level_text};
use gpui::prelude::*;
use gpui::{
    ClipboardItem, Context, Div, Entity, FontWeight, SharedString, Stateful, Task, Window, div, px,
};
use ui::{Emphasis, TextField, button, rich_text, theme, tooltip};

use crate::evaluation_page::skill_title;
use crate::evaluation_parts::assessor_text;
use crate::parts::{heading, muted, problem_line};

/// After the last change.
const SAVE_AFTER: Duration = Duration::from_millis(600);
const COPIED_FOR: Duration = Duration::from_secs(2);
const LEVELS: u8 = 4;

/// The skill that a text field belongs to; None for the general comment.
type FieldOf = Option<&'static str>;

struct SkillFields {
    level: Option<u8>,
    text: Entity<TextField>,
}

pub struct AssessmentForm {
    store: Arc<dyn EvaluationStore>,
    request: EvaluationPage,
    general: Entity<TextField>,
    /// By the code of the skill.
    skills: BTreeMap<&'static str, SkillFields>,
    /// As it is stored, or will be in a moment.
    draft: Draft,
    saving: Option<Task<()>>,
    status: Option<&'static str>,
    problem: Option<SharedString>,
    copied: Option<(FieldOf, Task<()>)>,
}

impl AssessmentForm {
    pub fn new(
        store: Arc<dyn EvaluationStore>,
        request: &EvaluationPage,
        cx: &mut Context<Self>,
    ) -> Self {
        // The dashboard may close within a moment after the last change.
        cx.on_app_quit(|this, cx| {
            this.save(cx);
            async {}
        })
        .detach();
        let mut form = Self {
            store,
            request: request.clone(),
            general: Self::field(4, &request.draft.general, cx),
            skills: BTreeMap::new(),
            draft: request.draft.clone(),
            saving: None,
            status: None,
            problem: None,
            copied: None,
        };
        form.add_skills(cx);
        form
    }

    fn field(rows: usize, text: &str, cx: &mut Context<Self>) -> Entity<TextField> {
        let field = cx.new(|cx| {
            let mut field = TextField::new("", cx).rows(rows);
            field.set_text(text.to_string(), cx);
            field
        });
        cx.observe(&field, |this, _, cx| this.changed(cx)).detach();
        field
    }

    fn add_skills(&mut self, cx: &mut Context<Self>) {
        for asked in &self.request.skills {
            let code = asked.skill.code;
            if self.skills.contains_key(code) {
                continue;
            }
            let own = self.draft.skills.get(code).cloned().unwrap_or_default();
            let fields = SkillFields {
                level: own.level,
                text: Self::field(5, &own.text, cx),
            };
            self.skills.insert(code, fields);
        }
    }

    /// After a fetch round. What the user filled in stays.
    pub fn update_request(&mut self, request: &EvaluationPage, cx: &mut Context<Self>) {
        self.request = request.clone();
        self.add_skills(cx);
        cx.notify();
    }

    /// As it is on the screen, with what was stored for skills that are not asked (any more).
    fn filled_in(&self, cx: &Context<Self>) -> Draft {
        let mut skills = self.draft.skills.clone();
        for (code, fields) in &self.skills {
            let part = DraftSkill {
                level: fields.level,
                text: fields.text.read(cx).text().into(),
            };
            skills.insert((*code).into(), part);
        }
        Draft {
            general: self.general.read(cx).text().into(),
            skills,
        }
    }

    pub fn draft(&self) -> &Draft {
        &self.draft
    }

    /// Also called when only the cursor moved.
    fn changed(&mut self, cx: &mut Context<Self>) {
        let draft = self.filled_in(cx);
        if draft.trimmed() == self.draft.trimmed() {
            return;
        }
        self.draft = draft;
        self.status = None;
        self.saving = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAVE_AFTER).await;
            let _ = this.update(cx, Self::save);
        }));
        cx.notify();
    }

    /// Now, if there is something that is not stored yet.
    pub fn save(&mut self, cx: &mut Context<Self>) {
        if self.saving.take().is_none() {
            return;
        }
        match self.store.save_draft(self.request.request_id, &self.draft) {
            Ok(()) => {
                self.status = Some("Concept bewaard");
                self.problem = None;
            }
            Err(error) => {
                let problem = format!("Het concept kon niet worden bewaard: {error}");
                self.problem = Some(problem.into());
            }
        }
        cx.notify();
    }

    fn choose(&mut self, code: &'static str, level: u8, cx: &mut Context<Self>) {
        if let Some(fields) = self.skills.get_mut(code) {
            fields.level = Some(level);
        }
        self.changed(cx);
    }

    fn copy(&mut self, field: FieldOf, cx: &mut Context<Self>) {
        let text = match field {
            None => Some(&self.general),
            Some(code) => self.skills.get(code).map(|fields| &fields.text),
        };
        let Some(text) = text else {
            return;
        };
        let text = text.read(cx).text().to_string();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        let gone = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED_FOR).await;
            let _ = this.update(cx, |this, cx| {
                this.copied = None;
                cx.notify();
            });
        });
        self.copied = Some((field, gone));
        cx.notify();
    }

    fn copy_line(&self, field: FieldOf, cx: &Context<Self>) -> Div {
        let selector = format!("Kopiëren {}", field.unwrap_or("algemeen"));
        let copied = self.copied.as_ref();
        let is_copied = copied.is_some_and(|(copied, _)| *copied == field);
        let copy = button("Kopiëren", Emphasis::Plain)
            .debug_selector(|| selector)
            .on_click(cx.listener(move |this, _, _, cx| this.copy(field, cx)));
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(copy)
            .when(is_copied, |line| {
                line.child(muted("Gekopieerd").debug_selector(|| "Gekopieerd".into()))
            })
    }

    fn skill(&self, place: usize, asked: &AskedSkill, cx: &Context<Self>) -> Option<Stateful<Div>> {
        let code = asked.skill.code;
        let fields = self.skills.get(code)?;
        let levels = (0..=LEVELS).map(|level| {
            let is_chosen = fields.level == Some(level);
            level_row(code, level, is_chosen)
                .on_click(cx.listener(move |this, _, _, cx| this.choose(code, level, cx)))
        });
        let shown = div()
            .id(("skill", place))
            .pl(px(14.))
            .border_l_3()
            .border_color(theme::category(asked.skill.category))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(skill_title(asked))
            .child(muted(assessor_text(asked)).text_size(px(13.)))
            .child(div().flex().flex_col().gap(px(4.)).children(levels))
            .child(field_label(format!("Toelichting {code}")))
            .child(div().w_full().child(fields.text.clone()))
            .child(self.copy_line(Some(code), cx));
        Some(shown)
    }
}

fn field_label(text: impl Into<SharedString>) -> Div {
    div().font_weight(FontWeight::SEMIBOLD).child(text.into())
}

/// "2 · Plannen afstemmen met anderen"; the chosen one has the LEF text below it.
fn level_row(code: &'static str, level: u8, is_chosen: bool) -> Stateful<Div> {
    let lef = level_text(code, level);
    let title = match lef {
        Some(lef) => lef.title.clone(),
        None => "Startniveau".into(),
    };
    let mark = div()
        .flex_none()
        .mt(px(3.))
        .size(px(16.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_1()
        .border_color(theme::text_muted())
        .when(is_chosen, |mark| {
            mark.border_color(theme::primary())
                .child(div().size(px(8.)).rounded_full().bg(theme::primary()))
        });
    let text = is_chosen.then(|| {
        let selector = format!("LEF {code} {level}");
        let text = match lef {
            Some(lef) => rich_text("lef", &lef.text)
                .text_size(px(13.))
                .into_any_element(),
            None => muted("Hier hoort geen LEF-tekst bij.").into_any_element(),
        };
        div().debug_selector(|| selector).mt(px(4.)).child(text)
    });
    let texts = div()
        .flex_1()
        .min_w_0()
        .child(
            div()
                .flex()
                .gap(px(5.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(level.to_string()),
                )
                .child(div().flex_1().min_w_0().child(format!("· {title}"))),
        )
        .children(text);
    let selector = format!("niveau {code} {level}");
    div()
        .id(("level", usize::from(level)))
        .debug_selector(|| selector)
        .px(px(10.))
        .py(px(6.))
        .flex()
        .gap(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(theme::border())
        .text_size(px(14.))
        .cursor_pointer()
        .hover(|style| style.bg(theme::page()))
        .when(is_chosen, |row| {
            row.bg(theme::chosen()).border_color(theme::primary())
        })
        .child(mark)
        .child(texts)
}

impl Render for AssessmentForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hint = "Een concept op deze laptop. Onderaan zet je het in Portflow: als concept, om \
                    verder te bewerken, of definitief ingediend.";
        let no_skills = self.request.no_skills.map(|reason| {
            muted(reason.text())
                .id("no-skills")
                .debug_selector(|| reason.text().into())
                .when_some(reason.explanation(), |reason, explanation| {
                    reason.tooltip(tooltip([explanation]))
                })
        });
        let general = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(field_label("Algemene toelichting"))
            .child(div().w_full().child(self.general.clone()))
            .child(self.copy_line(None, cx));
        let skills = self.request.skills.iter().enumerate();
        let skills = skills.filter_map(|(place, asked)| self.skill(place, asked, cx));
        let skills: Vec<Stateful<Div>> = skills.collect();
        let status = self.status.map(|status| {
            muted(status)
                .debug_selector(|| status.into())
                .text_size(px(13.))
        });
        div()
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(
                div()
                    .child(heading("Jouw beoordeling"))
                    .child(muted(hint).text_size(px(13.))),
            )
            .children(no_skills)
            .child(general)
            .children(skills)
            .children(self.problem.clone().map(problem_line))
            .children(status)
    }
}
