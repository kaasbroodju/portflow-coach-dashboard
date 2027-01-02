//! The panel at the right side, to read in: evaluations, whole requests at a time (spec 037), and
//! evidence with its feedback.

use domain::{Conversation, LEF, Message, Selection, SkillConversation, date_text};
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, Entity, FontWeight, Point, ScrollHandle, SharedString, Stateful,
    Task, Window, div, px,
};
use ui::theme;

use crate::evaluation_parts::{bubble, skill_code};
use crate::evidence_view::{Chosen, EvidenceParts, EvidenceView, RequestEvidence};
use crate::parts::{muted, problem_line, small_heading};

const WIDTH: f32 = 480.;

/// Asks to open the panel.
#[derive(Clone)]
pub struct Read {
    pub student: i64,
    pub what: Reading,
}

#[derive(Clone)]
pub enum Reading {
    Evaluations(Selection),
    Evidence(Chosen),
}

enum Content {
    Nothing,
    Evaluations(Vec<Conversation>),
    Evidence(&'static str, Entity<EvidenceView>),
}

pub struct ReadingPanel {
    parts: EvidenceParts,
    is_open: bool,
    content: Content,
    problem: Option<SharedString>,
    /// Opening something else stops it.
    loading: Option<Task<()>>,
    scroll: ScrollHandle,
}

impl ReadingPanel {
    pub fn new(parts: EvidenceParts) -> Self {
        Self {
            parts,
            is_open: false,
            content: Content::Nothing,
            problem: None,
            loading: None,
            scroll: ScrollHandle::new(),
        }
    }

    pub fn open(&mut self, asked: &Read, cx: &mut Context<Self>) {
        let student = asked.student;
        let selection = match &asked.what {
            Reading::Evaluations(selection) => selection.clone(),
            Reading::Evidence(chosen) => {
                let title = match chosen {
                    Chosen::Evidence(_) => "Bewijsstuk",
                    Chosen::Talks(_) => "Feedback",
                };
                let (parts, chosen) = (self.parts.clone(), chosen.clone());
                let view = cx.new(|cx| EvidenceView::new(parts, student, chosen, cx));
                self.loading = None;
                self.problem = None;
                return self.show(Content::Evidence(title, view), cx);
            }
        };
        let store = self.parts.store.clone();
        let loading = cx.background_spawn(async move {
            let conversations = store.conversations(&LEF, student, &selection);
            conversations.map_err(|error| error.to_string())
        });
        self.loading = Some(cx.spawn(async move |this, cx| {
            let loaded = loading.await;
            let _ = this.update(cx, |this, cx| {
                this.problem = None;
                let content = match loaded {
                    Ok(conversations) if conversations.is_empty() => {
                        this.problem = Some("Deze evaluatie is niet (meer) gevonden.".into());
                        Content::Nothing
                    }
                    Ok(conversations) => Content::Evaluations(conversations),
                    Err(error) => {
                        let problem = format!("De evaluatie kon niet worden gelezen: {error}");
                        this.problem = Some(problem.into());
                        Content::Nothing
                    }
                };
                this.show(content, cx);
            });
        }));
    }

    pub fn open_evidence(&mut self, asked: RequestEvidence, cx: &mut Context<Self>) {
        let parts = self.parts.clone();
        let view = cx.new(|cx| EvidenceView::of_request(parts, asked, cx));
        self.loading = None;
        self.problem = None;
        self.show(Content::Evidence("Bewijsstuk", view), cx);
    }

    fn show(&mut self, content: Content, cx: &mut Context<Self>) {
        self.content = content;
        self.is_open = true;
        self.scroll.set_offset(Point::default());
        cx.notify();
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.is_open = false;
        self.content = Content::Nothing;
        self.loading = None;
        cx.notify();
    }
}

fn conversation(place: usize, conversation: &Conversation) -> Stateful<Div> {
    let name = conversation.title.as_deref().unwrap_or("Evaluatie");
    let name = SharedString::from(name.to_string());
    let submitted = conversation
        .submitted
        .map(|day| muted(format!("· ingediend {}", date_text(day))).text_size(px(13.)));
    let title = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(name.clone()))
        .children(submitted);
    let general = (!conversation.general.is_empty()).then(|| {
        let title = "Algemene toelichting";
        section("general")
            .child(section_title().debug_selector(|| title.into()).child(title))
            .children(messages(&conversation.general))
    });
    let selector = format!("gesprek {name}");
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
        let id = ("message", place);
        let shown = bubble(
            id,
            &message.author,
            message.about(),
            None,
            &message.text,
            None,
        );
        if message.is_student {
            return shown.bg(theme::page());
        }
        shown.ml(px(22.)).border_1().border_color(theme::border())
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
        let (title, content): (_, Vec<AnyElement>) = match &self.content {
            Content::Nothing => ("Evaluatie", Vec::new()),
            Content::Evaluations(conversations) => {
                let shown = conversations.iter().enumerate();
                let shown = shown.map(|(place, shown)| conversation(place, shown));
                (
                    "Evaluatie",
                    shown.map(IntoElement::into_any_element).collect(),
                )
            }
            Content::Evidence(title, view) => (title, vec![view.clone().into_any_element()]),
        };
        let head = div()
            .flex_none()
            .px(px(22.))
            .py(px(16.))
            .flex()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(theme::border())
            .child(small_heading(title))
            .child(close);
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
            .children(content);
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
