//! The panel at the right side to read evaluations in, whole requests at a time (spec 037).

use std::sync::Arc;

use domain::{
    Conversation, EvaluationStore, LEF, Message, Selection, SkillConversation, date_text,
};
use gpui::prelude::*;
use gpui::{
    Context, Div, FontWeight, Point, ScrollHandle, SharedString, Stateful, Task, Window, div, px,
};
use ui::{rich_text, theme};

use crate::evaluation_parts::skill_code;
use crate::parts::{heading, muted, problem_line};

const WIDTH: f32 = 480.;

/// Asks to open the panel.
pub struct ReadEvaluations {
    pub student: i64,
    pub selection: Selection,
}

pub struct ReadingPanel {
    store: Arc<dyn EvaluationStore>,
    is_open: bool,
    conversations: Vec<Conversation>,
    problem: Option<SharedString>,
    /// Opening something else stops it.
    loading: Option<Task<()>>,
    scroll: ScrollHandle,
}

impl ReadingPanel {
    pub fn new(store: Arc<dyn EvaluationStore>) -> Self {
        Self {
            store,
            is_open: false,
            conversations: Vec::new(),
            problem: None,
            loading: None,
            scroll: ScrollHandle::new(),
        }
    }

    pub fn open(&mut self, asked: &ReadEvaluations, cx: &mut Context<Self>) {
        let store = self.store.clone();
        let (student, selection) = (asked.student, asked.selection.clone());
        let loading = cx.background_spawn(async move {
            let conversations = store.conversations(&LEF, student, &selection);
            conversations.map_err(|error| error.to_string())
        });
        self.loading = Some(cx.spawn(async move |this, cx| {
            let loaded = loading.await;
            let _ = this.update(cx, |this, cx| {
                this.problem = None;
                this.conversations = Vec::new();
                match loaded {
                    Ok(conversations) if conversations.is_empty() => {
                        this.problem = Some("Deze evaluatie is niet (meer) gevonden.".into());
                    }
                    Ok(conversations) => this.conversations = conversations,
                    Err(error) => {
                        let problem = format!("De evaluatie kon niet worden gelezen: {error}");
                        this.problem = Some(problem.into());
                    }
                }
                this.is_open = true;
                this.scroll.set_offset(Point::default());
                cx.notify();
            });
        }));
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.is_open = false;
        self.loading = None;
        cx.notify();
    }
}

fn conversation(place: usize, conversation: &Conversation) -> Stateful<Div> {
    let submitted = conversation
        .submitted
        .map(|day| muted(format!("· ingediend {}", date_text(day))).text_size(px(13.)));
    let title = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(conversation.title.clone()),
        )
        .children(submitted);
    let general = (!conversation.general.is_empty()).then(|| {
        let title = "Algemene toelichting";
        section("general")
            .child(section_title().debug_selector(|| title.into()).child(title))
            .children(messages(&conversation.general))
    });
    let selector = format!("gesprek {}", conversation.title);
    div()
        .id(("conversation", place))
        .debug_selector(|| selector)
        .flex()
        .flex_col()
        .gap(px(12.))
        .when(place > 0, |shown| {
            shown.pt(px(18.)).border_t_1().border_color(theme::border())
        })
        .child(title)
        .children(general)
        .children(conversation.skills.iter().map(skill))
}

fn section(id: &'static str) -> Stateful<Div> {
    div().id(id).flex().flex_col().gap(px(8.))
}

fn section_title() -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
}

fn skill(talk: &SkillConversation) -> Stateful<Div> {
    let title = section_title()
        .child(skill_code(0, &talk.skill))
        .child(talk.skill.name);
    let nothing = talk.by_assessors.is_empty().then(|| {
        let nothing = "Nog niet beoordeeld.";
        muted(nothing).pl(px(22.)).debug_selector(|| nothing.into())
    });
    section(talk.skill.code)
        .child(title)
        .child(div().id("student").children(messages(&talk.by_student)))
        .children(messages(&talk.by_assessors))
        .children(nothing)
}

/// Of the student at the left, and of assessors a bit to the right.
fn messages(messages: &[Message]) -> Vec<Stateful<Div>> {
    let messages = messages.iter().enumerate();
    let messages = messages.map(|(place, message)| {
        let about = div()
            .flex()
            .flex_wrap()
            .gap_x(px(5.))
            .text_size(px(12.))
            .text_color(theme::text_muted())
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(message.author.clone()),
            )
            .child(format!("· {}", message.about()));
        let selector = format!("{} · {}", message.author, message.about());
        div()
            .id(("message", place))
            .debug_selector(|| selector)
            .px(px(12.))
            .py(px(10.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .rounded(px(8.))
            .map(|shown| {
                if message.is_student {
                    return shown.bg(theme::page());
                }
                shown.ml(px(22.)).border_1().border_color(theme::border())
            })
            .child(about)
            .when(message.text.is_empty(), |shown| {
                shown.child(muted("(geen tekst)"))
            })
            .child(rich_text("text", &message.text))
    });
    messages.collect()
}

impl Render for ReadingPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.is_open {
            return div().into_any_element();
        }
        let close = div()
            .id("close")
            .debug_selector(|| "paneel sluiten".into())
            .px(px(8.))
            .rounded(px(6.))
            .text_size(px(20.))
            .cursor_pointer()
            .hover(|style| style.bg(theme::page()))
            .child("×")
            .on_click(cx.listener(|this, _, _, cx| this.close(cx)));
        let head = div()
            .flex_none()
            .px(px(22.))
            .py(px(16.))
            .flex()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(theme::border())
            .child(heading("Evaluatie"))
            .child(close);
        let conversations = self.conversations.iter().enumerate();
        let conversations = conversations.map(|(place, shown)| conversation(place, shown));
        let body = div()
            .id("body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(22.))
            .py(px(18.))
            .flex()
            .flex_col()
            .gap(px(22.))
            .children(self.problem.clone().map(problem_line))
            .children(conversations);
        div()
            .id("reading-panel")
            .debug_selector(|| "zijpaneel".into())
            .occlude()
            .absolute()
            .top_0()
            .right_0()
            .bottom_0()
            .w(px(WIDTH))
            .max_w_full()
            .flex()
            .flex_col()
            .bg(theme::card())
            .border_l_1()
            .border_color(theme::border())
            .shadow_lg()
            .child(head)
            .child(body)
            .into_any_element()
    }
}
