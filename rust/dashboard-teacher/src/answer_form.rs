//! The user's answer to a feedback request: a draft on this computer, until the user sends it or
//! completes the request without an answer (spec 080, F6-F8).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use domain::{FeedbackPage, FeedbackStore, GENERAL, ShownGoal, ShownNames, level_text};
use gpui::prelude::*;
use gpui::{
    ClipboardItem, Context, Deferred, Div, Entity, EventEmitter, FontWeight, SharedString,
    Stateful, Task, Window, div, px,
};
use login::Connection;
use sync::FeedbackDesk;
use ui::{Emphasis, TextField, button, rich_text, theme};

use crate::evaluation_parts::skill_code;
use crate::parts::{heading, muted, problem_line, question_window};
use crate::review_sending::warning;

/// After the last change.
const SAVE_AFTER: Duration = Duration::from_millis(600);
const COPIED_FOR: Duration = Duration::from_secs(2);

/// The request is completed.
pub struct Answered;

/// What answering works with.
#[derive(Clone)]
pub struct DeskParts {
    pub desk: FeedbackDesk,
    /// What the window shows, apart from what the desk sends.
    pub store: Arc<dyn FeedbackStore>,
    pub names: Arc<dyn ShownNames>,
    pub connection: Connection,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Send,
    Complete,
}

pub struct AnswerForm {
    parts: DeskParts,
    request: FeedbackPage,
    /// By part: "algemeen", or the id of a goal.
    fields: BTreeMap<String, Entity<TextField>>,
    /// As it is stored, or will be in a moment.
    draft: BTreeMap<String, String>,
    saving: Option<Task<()>>,
    status: Option<&'static str>,
    problem: Option<SharedString>,
    copied: Option<(String, Task<()>)>,
    /// The goals of which the LEF texts are shown.
    unfolded: BTreeSet<i64>,
    question: Option<Action>,
    busy: Option<Task<()>>,
    /// Sending failed: with the way to Portflow through Canvas.
    sending_problem: Option<SharedString>,
    done: Option<&'static str>,
}

impl EventEmitter<Answered> for AnswerForm {}

fn trimmed(draft: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let texts = draft.iter().map(|(part, text)| (part, text.trim()));
    let texts = texts.filter(|(_, text)| !text.is_empty());
    texts
        .map(|(part, text)| (part.clone(), text.to_string()))
        .collect()
}

impl AnswerForm {
    pub fn new(parts: DeskParts, request: &FeedbackPage, cx: &mut Context<Self>) -> Self {
        // The dashboard may close within a moment after the last change.
        cx.on_app_quit(|this, cx| {
            this.save(cx);
            async {}
        })
        .detach();
        let mut form = Self {
            parts,
            request: request.clone(),
            fields: BTreeMap::new(),
            draft: request.draft.clone(),
            saving: None,
            status: None,
            problem: None,
            copied: None,
            unfolded: BTreeSet::new(),
            question: None,
            busy: None,
            sending_problem: None,
            done: None,
        };
        form.add_fields(cx);
        form
    }

    fn add_fields(&mut self, cx: &mut Context<Self>) {
        let goals = self.request.goals.iter().map(|goal| goal.id.to_string());
        for part in [GENERAL.to_string()].into_iter().chain(goals) {
            if self.fields.contains_key(&part) {
                continue;
            }
            let rows = if part == GENERAL { 8 } else { 4 };
            let text = self.draft.get(&part).cloned().unwrap_or_default();
            let field = cx.new(|cx| {
                let mut field = TextField::new("", cx).rows(rows);
                field.set_text(text, cx);
                field
            });
            cx.observe(&field, |this, _, cx| this.changed(cx)).detach();
            self.fields.insert(part, field);
        }
    }

    /// After a fetch round. What the user wrote stays.
    pub fn update_request(&mut self, request: &FeedbackPage, cx: &mut Context<Self>) {
        self.request = request.clone();
        self.add_fields(cx);
        cx.notify();
    }

    /// Also called when only the cursor moved.
    fn changed(&mut self, cx: &mut Context<Self>) {
        let mut draft = self.draft.clone();
        for (part, field) in &self.fields {
            draft.insert(part.clone(), field.read(cx).text().into());
        }
        if trimmed(&draft) == trimmed(&self.draft) {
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
        let store = &self.parts.store;
        match store.save_feedback_draft(self.request.id, &self.draft) {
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

    fn copy(&mut self, part: String, cx: &mut Context<Self>) {
        let Some(field) = self.fields.get(&part) else {
            return;
        };
        let text = field.read(cx).text().to_string();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        let gone = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED_FOR).await;
            let _ = this.update(cx, |this, cx| {
                this.copied = None;
                cx.notify();
            });
        });
        self.copied = Some((part, gone));
        cx.notify();
    }

    /// Whether there was a question to close.
    pub fn close(&mut self, cx: &mut Context<Self>) -> bool {
        cx.notify();
        self.question.take().is_some()
    }

    fn ask(&mut self, action: Action, cx: &mut Context<Self>) {
        self.save(cx);
        self.question = Some(action);
        cx.notify();
    }

    /// Only from the button in the question.
    fn act(&mut self, cx: &mut Context<Self>) {
        let Some(action) = self.question.take() else {
            return;
        };
        let (desk, id) = (self.parts.desk.clone(), self.request.id);
        let draft = self.draft.iter();
        let draft = draft.map(|(part, text)| (part.clone(), self.parts.names.real(text)));
        let draft = draft.collect();
        let working = cx.background_spawn(async move {
            match action {
                Action::Send => desk.answer(id, &draft),
                Action::Complete => desk.complete(id),
            }
        });
        self.sending_problem = None;
        self.busy = Some(cx.spawn(async move |this, cx| {
            let result = working.await;
            let _ = this.update(cx, |this, cx| {
                this.busy = None;
                match result {
                    Ok(()) => {
                        this.saving = None;
                        this.done = Some(match action {
                            Action::Send => "Je antwoord staat in Portflow.",
                            Action::Complete => "Het verzoek is afgerond.",
                        });
                        cx.emit(Answered);
                    }
                    Err(problem) => this.sending_problem = Some(problem.into()),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn field(&self, part: String, cx: &Context<Self>) -> Option<Div> {
        let field = self.fields.get(&part)?.clone();
        let selector = format!("Kopiëren {part}");
        let copied = self.copied.as_ref();
        let is_copied = copied.is_some_and(|(copied, _)| *copied == part);
        let id = SharedString::from(format!("copy {part}"));
        let copy = button("Kopiëren", Emphasis::Plain)
            .id(id)
            .debug_selector(|| selector)
            .on_click(cx.listener(move |this, _, _, cx| this.copy(part.clone(), cx)));
        let copy = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(copy)
            .when(is_copied, |line| {
                line.child(muted("Gekopieerd").debug_selector(|| "Gekopieerd".into()))
            });
        let shown = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(div().w_full().child(field))
            .child(copy);
        Some(shown)
    }

    fn goal(&self, place: usize, goal: &ShownGoal, cx: &Context<Self>) -> Stateful<Div> {
        let id = goal.id;
        let label = goal.skill.map_or(&*goal.name, |skill| skill.code);
        let levels = goal.skill.map(|skill| {
            let is_open = self.unfolded.contains(&id);
            let arrow = if is_open { "▾" } else { "▸" };
            let selector = format!("LEF-niveaus {}", skill.code);
            let title = div()
                .id("levels")
                .debug_selector(|| selector)
                .cursor_pointer()
                .text_size(px(13.))
                .text_color(theme::primary())
                .child(format!("{arrow} LEF-niveaus van {}", goal.name))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.unfolded.remove(&id) {
                        this.unfolded.insert(id);
                    }
                    cx.notify();
                }));
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(title)
                .when(is_open, |levels| levels.children(lef(skill.code)))
        });
        let colour = match goal.skill {
            Some(skill) => theme::category(skill.category),
            None => theme::border(),
        };
        div()
            .id(("goal", place))
            .pl(px(14.))
            .border_l_3()
            .border_color(colour)
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(goal_title(goal))
            .children(levels)
            .child(muted(format!("Feedback op {label}")).text_size(px(13.)))
            .children(self.field(id.to_string(), cx))
    }

    fn actions(&self, cx: &Context<Self>) -> Div {
        let status = self.parts.connection.status();
        let is_connected = status.valid_until.is_some();
        let role = self.request.role.text();
        let hint = if is_connected {
            format!(
                "Je antwoordt als {role}. Portflow opent op je portfolio; de vraag vind je onder \
                 Feedbackverzoeken."
            )
        } else {
            "Er is geen verbinding met Portflow; log eerst in via Portflow verbinden.".into()
        };
        let is_free = is_connected && self.busy.is_none();
        let action = |label, emphasis, action, can_do: bool| {
            let shown = button(label, emphasis);
            if can_do {
                shown.on_click(cx.listener(move |this, _, _, cx| this.ask(action, cx)))
            } else {
                shown.opacity(0.5).cursor_default()
            }
        };
        let can_send = is_free && !trimmed(&self.draft).is_empty();
        let send = "Versturen naar Portflow…";
        let complete = "Afronden zonder antwoord…";
        let address = self.parts.connection.canvas_url();
        let open = button("Open in Portflow (via Canvas)", Emphasis::Plain)
            .on_click(move |_, _, cx| cx.open_url(&address));
        let busy = self.busy.as_ref().map(|_| muted("Bezig…"));
        let problem = self.sending_problem.clone().map(|problem| {
            let shown = div().debug_selector(|| "niet gelukt".into());
            shown.text_color(theme::accent()).child(problem)
        });
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(8.))
            .pt(px(16.))
            .border_t_1()
            .border_color(theme::border())
            .child(action(send, Emphasis::Primary, Action::Send, can_send))
            .child(action(complete, Emphasis::Plain, Action::Complete, is_free))
            .child(open)
            .child(muted(hint).text_size(px(13.)))
            .children(busy)
            .children(problem)
    }

    /// Exactly what the student gets (F7), or that the student gets nothing (F8).
    fn question(&self, action: Action, window: &Window, cx: &Context<Self>) -> Deferred {
        let student = &self.request.student_name;
        let body = match action {
            Action::Send => {
                let general = (div().child("Antwoord"), GENERAL.to_string());
                let goals = self.request.goals.iter();
                let goals = goals.map(|goal| (goal_title(goal), goal.id.to_string()));
                let draft = trimmed(&self.draft);
                let texts = [general].into_iter().chain(goals).map(|(title, part)| {
                    let text = match draft.get(&part) {
                        Some(text) => div().child(text.clone()),
                        None => muted("(leeg)"),
                    };
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(title.font_weight(FontWeight::SEMIBOLD))
                        .child(text)
                });
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(format!("Dit krijgt {student}:"))
                    .children(texts)
            }
            Action::Complete => div().child(format!(
                "Het verzoek staat dan ook in Portflow als afgerond. {student} krijgt geen \
                 antwoord."
            )),
        };
        let (title, label, consequence) = match action {
            Action::Send => (
                "Versturen naar Portflow",
                "Versturen",
                [
                    div().child(format!("Je antwoordt als {}.", self.request.role.text())),
                    warning(
                        "Je antwoord is meteen zichtbaar voor de student; er is geen concept in \
                         Portflow.",
                    ),
                ],
            ),
            Action::Complete => (
                "Afronden zonder antwoord",
                "Afronden",
                [div().child("Wat je hier schreef, blijft bewaard."), div()],
            ),
        };
        let act =
            button(label, Emphasis::Primary).on_click(cx.listener(|this, _, _, cx| this.act(cx)));
        let back = button("Terug", Emphasis::Plain).on_click(cx.listener(|this, _, _, cx| {
            this.close(cx);
        }));
        let foot = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .children(consequence)
            .child(div().pt(px(8.)).flex().gap(px(10.)).child(act).child(back));
        question_window("feedback bevestigen", title, 620., body, foot, window)
    }
}

fn goal_title(goal: &ShownGoal) -> Div {
    let code = goal.skill.map(|skill| skill_code(0, &skill));
    let name = div()
        .font_weight(FontWeight::SEMIBOLD)
        .child(goal.name.clone());
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .children(code)
        .child(name)
}

/// The texts of level 1 to 4.
fn lef(code: &'static str) -> Vec<Stateful<Div>> {
    let levels = (1..=4_u8).filter_map(|level| Some((level, level_text(code, level)?)));
    let levels = levels.map(|(level, text)| {
        let selector = format!("LEF {code} {level}");
        div()
            .id(("level", usize::from(level)))
            .debug_selector(|| selector)
            .text_size(px(13.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!("{level} · {}", text.title)),
            )
            .child(rich_text("lef", &text.text))
    });
    levels.collect()
}

impl Render for AnswerForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = div().flex().flex_col().gap(px(20.));
        if let Some(done) = self.done {
            let done = div().debug_selector(|| done.into()).child(done);
            return shown.child(done.font_weight(FontWeight::SEMIBOLD));
        }
        if self.request.is_completed {
            return shown;
        }
        let hint = "Een concept op deze laptop. Pas met Versturen gaat het naar Portflow; de \
                    student ziet het dan meteen.";
        let goals = self.request.goals.iter().enumerate();
        let goals = goals.map(|(place, goal)| self.goal(place, goal, cx));
        let status = self.status.map(|status| {
            muted(status)
                .debug_selector(|| status.into())
                .text_size(px(13.))
        });
        let question = self
            .question
            .map(|action| self.question(action, window, cx));
        shown
            .child(
                div()
                    .child(heading("Jouw antwoord"))
                    .child(muted(hint).text_size(px(13.))),
            )
            .children(self.field(GENERAL.into(), cx))
            .children(goals)
            .children(self.problem.clone().map(problem_line))
            .children(status)
            .child(self.actions(cx))
            .children(question)
    }
}
