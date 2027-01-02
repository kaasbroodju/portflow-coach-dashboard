//! One feedback request: the question, what others answered and the evidence at the left, and the
//! own answer at the right (spec 080, F5-F9, F11).

use std::rc::Rc;
use std::sync::Arc;

use domain::{
    FeedbackOn, FeedbackPage as Request, FeedbackStore, InviteeStatus, LEF, Message, ShownFeedback,
    StoreError, date_text,
};
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Div, Entity, EventEmitter, FontWeight, SharedString, Stateful,
    Window, div, px,
};
use jiff::tz::TimeZone;
use ui::{Emphasis, OnEvidence, button, rich_text_with_evidence, theme};

use crate::answer_form::{AnswerForm, Answered, DeskParts};
use crate::columns::Columns;
use crate::evaluation_page::said;
use crate::evaluation_parts::{bubble, skill_code, tag};
use crate::evidence_view::{EvidenceParts, EvidenceView, RequestEvidence};
use crate::parts::{Loading, card, heading, muted, problem_line};

/// Something was sent: the list and the number in the menu change too.
pub struct FeedbackSent;

/// Opens evidence that a text names in the side panel.
pub struct ReadEvidence(pub RequestEvidence);

enum Shown {
    Loading,
    Gone,
    There(Box<Request>),
}

pub struct FeedbackRequestPage {
    store: Arc<dyn FeedbackStore + Send + Sync>,
    evidence_parts: EvidenceParts,
    desk: DeskParts,
    id: Option<i64>,
    shown: Shown,
    /// What the request is about.
    evidence: Option<(RequestEvidence, Entity<EvidenceView>)>,
    form: Option<Entity<AnswerForm>>,
    columns: Columns,
    loading: Loading,
    problem: Option<SharedString>,
}

impl EventEmitter<FeedbackSent> for FeedbackRequestPage {}
impl EventEmitter<ReadEvidence> for FeedbackRequestPage {}

impl FeedbackRequestPage {
    pub fn new(evidence_parts: EvidenceParts, desk: DeskParts) -> Self {
        let store = desk.store.clone();
        Self {
            columns: Columns::new(evidence_parts.store.clone()),
            store,
            evidence_parts,
            desk,
            id: None,
            shown: Shown::Loading,
            evidence: None,
            form: None,
            loading: Loading::default(),
            problem: None,
        }
    }

    fn columns(&mut self) -> &mut Columns {
        &mut self.columns
    }

    pub fn open(&mut self, request: i64, cx: &mut Context<Self>) {
        self.leave(cx);
        self.id = Some(request);
        self.shown = Shown::Loading;
        self.evidence = None;
        self.form = None;
        self.columns.scroll_to_top();
        self.reload(cx);
        cx.notify();
    }

    /// From the start, after the names were hidden or shown again.
    pub fn reopen(&mut self, cx: &mut Context<Self>) {
        if let Some(request) = self.id {
            self.open(request, cx);
        }
    }

    /// Before another page opens.
    pub fn leave(&mut self, cx: &mut Context<Self>) {
        if let Some(form) = &self.form {
            form.update(cx, AnswerForm::save);
        }
    }

    /// Whether there was a question on top of the page.
    pub fn close_question(&mut self, cx: &mut Context<Self>) -> bool {
        let form = self.form.as_ref();
        form.is_some_and(|form| form.update(cx, AnswerForm::close))
    }

    /// The student and the name of what the request is about, for the top bar.
    pub fn path(&self) -> (Option<i64>, SharedString, SharedString) {
        match &self.shown {
            Shown::There(request) => (
                request.student,
                request.student_name.clone().into(),
                request.name.clone().into(),
            ),
            Shown::Loading | Shown::Gone => (None, "Feedbackverzoek".into(), "".into()),
        }
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.id else {
            return;
        };
        if !self.loading.start() {
            return;
        }
        let store = self.store.clone();
        let loading = cx.background_spawn(async move {
            let requests = store.feedback_requests()?;
            Ok(requests.page(id, &LEF, &TimeZone::system()))
        });
        cx.spawn(async move |this, cx| {
            let loaded: Result<_, StoreError> = loading.await;
            let _ = this.update(cx, |this, cx| {
                // Another request may have been opened meanwhile.
                if this.id == Some(id) {
                    this.show(loaded, cx);
                }
                cx.notify();
                if this.loading.finish() {
                    this.reload(cx);
                }
            });
        })
        .detach();
    }

    fn show(&mut self, loaded: Result<Option<Request>, StoreError>, cx: &mut Context<Self>) {
        self.problem = None;
        let request = match loaded {
            Ok(Some(request)) => request,
            Ok(None) => {
                self.shown = Shown::Gone;
                return;
            }
            Err(error) => {
                let problem = format!("Het feedbackverzoek kon niet worden gelezen: {error}");
                self.problem = Some(problem.into());
                return;
            }
        };
        let evidence = match &request.details {
            Some(Ok(details)) => details
                .evidence
                .map(|evidence| of_request(&request, evidence)),
            Some(Err(_)) | None => None,
        };
        let shown = self.evidence.as_ref().map(|(shown, _)| *shown);
        if evidence.is_some() && evidence != shown {
            let parts = self.evidence_parts.clone();
            self.evidence = evidence.map(|asked| {
                let view = cx.new(|cx| EvidenceView::of_request(parts, asked, cx));
                (asked, view)
            });
        }
        match &self.form {
            Some(form) => form.update(cx, |form, cx| form.update_request(&request, cx)),
            None if request.is_completed => {}
            None => {
                let desk = self.desk.clone();
                let form = cx.new(|cx| AnswerForm::new(desk, &request, cx));
                cx.subscribe(&form, |this, _, _: &Answered, cx| {
                    this.reload(cx);
                    cx.emit(FeedbackSent);
                })
                .detach();
                self.form = Some(form);
            }
        }
        self.shown = Shown::There(Box::new(request));
    }

    fn question(&self, request: &Request, details: &ShownFeedback, cx: &Context<Self>) -> Div {
        let page = cx.weak_entity();
        let (student, portfolio) = (request.student, request.portfolio);
        let on_evidence: OnEvidence = Rc::new(move |evidence, _: &mut Window, cx: &mut App| {
            let asked = RequestEvidence {
                student,
                portfolio,
                evidence,
            };
            let _ = page.update(cx, |_, cx| cx.emit(ReadEvidence(asked)));
        });
        let message = |id: (&'static str, usize), message: &Message| {
            let on_evidence = Some(on_evidence.clone());
            bubble(
                id,
                &message.author,
                message.about(),
                None,
                &message.text,
                on_evidence,
            )
            .border_1()
            .border_color(theme::border())
        };
        let question = if details.question.is_empty() {
            said("(geen tekst)")
        } else {
            rich_text_with_evidence("question", &details.question, on_evidence.clone())
                .into_any_element()
        };
        let question = div()
            .debug_selector(|| "feedbackvraag".into())
            .px(px(12.))
            .py(px(10.))
            .rounded(px(8.))
            .bg(theme::page())
            .child(question);
        let goals = request.goals.iter().enumerate().map(|(place, goal)| {
            let code = goal.skill.map(|skill| skill_code(place, &skill));
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .children(code)
                .child(goal.name.clone())
        });
        let goals = (!request.goals.is_empty()).then(|| {
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(10.))
                .child(muted("Over:"))
                .children(goals)
        });
        let invitees = details.invitees.iter().map(|person| {
            let status = person.status;
            let selector = format!("{} {}", person.name, status.text());
            let colours = match status {
                InviteeStatus::Open => theme::empty(),
                InviteeStatus::Answered | InviteeStatus::Completed => theme::two_evaluations(),
            };
            let role = (!person.role.is_empty()).then(|| muted(format!("({})", person.role)));
            div()
                .debug_selector(|| selector)
                .flex()
                .items_center()
                .gap(px(8.))
                .child(person.name.clone())
                .children(role)
                .child(tag(status.text(), colours))
        });
        let replies = details.replies.iter().enumerate();
        let replies = replies.map(|(place, reply)| message(("reply", place), reply));
        let nobody = details
            .replies
            .is_empty()
            .then(|| said("Nog niemand heeft geantwoord."));
        let remarks = details.remarks.iter().enumerate();
        let remarks = remarks.map(|(place, (remark, replies))| {
            let replies = replies.iter().enumerate();
            let replies =
                replies.map(|(place, reply)| message(("below", place), reply).ml(px(22.)));
            div()
                .id(("remark", place))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(message(("remark", 0), remark))
                .children(replies)
        });
        let remarks = (!details.remarks.is_empty()).then(|| {
            let title = match request.on {
                FeedbackOn::Collection => "Andere opmerkingen bij deze collectie",
                FeedbackOn::Evidence | FeedbackOn::Unknown => {
                    "Andere opmerkingen bij dit bewijsstuk"
                }
            };
            part(title).child(muted("Na de vraag")).children(remarks)
        });
        div()
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(question)
            .children(goals)
            .child(part("Gevraagd aan").children(invitees))
            .child(part("Antwoorden").children(replies).children(nobody))
            .children(remarks)
    }

    fn left(&self, request: &Request, cx: &Context<Self>) -> AnyElement {
        let version = match &request.details {
            Some(Ok(details)) => details.version,
            Some(Err(_)) | None => None,
        };
        let version = version.map(|version| tag(format!("V{version}"), theme::empty()));
        let asked = request
            .asked
            .map(|day| muted(format!("· {}", date_text(day))));
        let title = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(heading("Feedbackvraag"))
            .children(asked);
        let about = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(muted(request.about()).max_w_full())
            .children(version);
        let content = match &request.details {
            None => said("De vraag zelf is nog niet opgehaald. Klik op Verversen."),
            Some(Err(problem)) => problem_line(problem.clone().into()).into_any_element(),
            Some(Ok(details)) => self.question(request, details, cx).into_any_element(),
        };
        let evidence = match (&self.evidence, request.on) {
            (Some((_, view)), _) => Some(view.clone().into_any_element()),
            (None, FeedbackOn::Collection) => {
                Some(said("De collectie zelf bekijk je in Portflow."))
            }
            (None, FeedbackOn::Evidence | FeedbackOn::Unknown) => None,
        };
        div()
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(div().child(title).child(about))
            .child(content)
            .children(evidence.map(|evidence| {
                let title = match request.on {
                    FeedbackOn::Collection => "Collectie",
                    FeedbackOn::Evidence | FeedbackOn::Unknown => "Bewijsstuk",
                };
                part(title).child(evidence)
            }))
            .into_any_element()
    }

    fn right(&self, request: &Request) -> AnyElement {
        if !request.is_completed
            && let Some(form) = &self.form
        {
            return form.clone().into_any_element();
        }
        let has_answer = matches!(&request.details, Some(Ok(details)) if details.has_own_answer);
        let answer = if has_answer {
            "Dit verzoek is afgerond. Je antwoord staat links bij de antwoorden."
        } else {
            "Dit verzoek is afgerond. Er staat geen antwoord van jou bij."
        };
        // What was just done, or a remark with it.
        let form = self.form.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(heading("Afgerond"))
            .children(form)
            .child(said(answer))
            .into_any_element()
    }

    fn steps(&self, request: &Request, cx: &Context<Self>) -> Option<Div> {
        let step = |label, to: Option<i64>| {
            let to = to?;
            let shown = button(label, Emphasis::Plain);
            Some(shown.on_click(cx.listener(move |this, _, _, cx| this.open(to, cx))))
        };
        let steps = [
            step("‹ Vorige", request.previous),
            step("Volgende ›", request.next),
        ];
        let is_only_one = steps.iter().all(Option::is_none);
        let steps = steps.into_iter().flatten();
        (!is_only_one).then(|| div().flex_none().flex().gap(px(8.)).children(steps))
    }
}

fn of_request(request: &Request, evidence: i64) -> RequestEvidence {
    RequestEvidence {
        student: request.student,
        portfolio: request.portfolio,
        evidence,
    }
}

fn part(title: &'static str) -> Stateful<Div> {
    let shown = div()
        .debug_selector(|| title.into())
        .font_weight(FontWeight::SEMIBOLD)
        .child(title);
    div().id(title).flex().flex_col().gap(px(8.)).child(shown)
}

impl Render for FeedbackRequestPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Err(problem) = self.columns.save_if_dropped(cx) {
            self.problem = Some(problem.into());
        }
        let page = div()
            .id("feedback-request")
            .size_full()
            .px(px(32.))
            .py(px(24.))
            .flex()
            .flex_col()
            .gap(px(24.))
            .children(self.problem.clone().map(problem_line));
        let request = match &self.shown {
            Shown::Loading => return page,
            Shown::Gone => {
                let gone = "Dit feedbackverzoek is niet (meer) bekend in het dashboard.";
                let shown = card().p(px(24.)).debug_selector(|| gone.into());
                return page.child(shown.child(gone));
            }
            Shown::There(request) => request,
        };
        let (left, right) = (self.left(request, cx), self.right(request));
        let shown = self
            .columns
            .show(None, left, right, Self::columns, window, cx);
        page.children(self.steps(request, cx)).child(shown)
    }
}
