//! The own assessment to Portflow: three actions, each after a summary that the user agrees to,
//! and showing the request in Portflow (specs 073 and 074).

use std::collections::BTreeSet;
use std::sync::Arc;

use domain::{EvaluationPage, Field, InPortflow, LEF, PortflowReviews, SendSummary, SummaryRow};
use gpui::prelude::*;
use gpui::{
    Context, Div, Entity, EventEmitter, FontWeight, Point, SharedString, Stateful, Task, Window,
    anchored, deferred, div, px,
};
use login::Connection;
use sync::{EvidenceReader, Fetcher, ReviewSender, Scope, SendResult, Sent};
use ui::{Emphasis, button, checkbox, theme, tooltip};

use crate::assessment_form::AssessmentForm;
use crate::evaluation_parts::skill_code;
use crate::parts::{heading, muted};

/// The database changed: the page has to load again.
pub struct ReviewSent;

/// What sending works with.
#[derive(Clone)]
pub struct SendParts {
    pub sender: ReviewSender,
    pub connection: Connection,
    pub fetcher: Fetcher,
}

impl SendParts {
    pub fn new(
        portflow: Arc<dyn PortflowReviews>,
        reader: &EvidenceReader,
        store: Arc<local_repository::Database>,
        connection: Connection,
        fetcher: Fetcher,
    ) -> Self {
        let sender = ReviewSender {
            store,
            portflow,
            session: reader.session.clone(),
            skills: &LEF,
        };
        Self {
            sender,
            connection,
            fetcher,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Edit,
    Draft,
    Submit,
}

impl Action {
    const ALL: [Self; 3] = [Self::Edit, Self::Draft, Self::Submit];

    fn label(self) -> &'static str {
        match self {
            Self::Edit => "Bewerken in Portflow",
            Self::Draft => "Verstuur naar Portflow als concept",
            Self::Submit => "Indienen in Portflow (definitief)",
        }
    }

    fn about(self) -> &'static str {
        match self {
            Self::Edit => {
                "Niveaus en toelichtingen gaan naar Portflow, en de evaluatie opent in Portflow."
            }
            Self::Draft => {
                "Niveaus en toelichtingen gaan naar Portflow. De evaluatie wordt niet ingediend; \
                 Portflow opent niet."
            }
            Self::Submit => {
                "Niveaus en toelichtingen gaan naar Portflow, en de evaluatie wordt ingediend. \
                 Portflow opent niet."
            }
        }
    }

    fn confirmation(self) -> &'static str {
        match self {
            Self::Edit => "Versturen en bewerken",
            Self::Draft => "Versturen als concept",
            Self::Submit => "Definitief indienen",
        }
    }

    fn emphasis(self) -> Emphasis {
        match self {
            Self::Edit => Emphasis::Primary,
            Self::Draft => Emphasis::Plain,
            Self::Submit => Emphasis::Caution,
        }
    }
}

struct Question {
    action: Action,
    summary: SendSummary,
    /// Nothing, until the user says so.
    overwrite: BTreeSet<Field>,
}

/// How it went.
#[derive(Default)]
struct Report {
    lines: Vec<SharedString>,
    is_problem: bool,
    /// The way to Portflow through Canvas is shown with it.
    has_link: bool,
}

pub struct ReviewSending {
    parts: SendParts,
    request: EvaluationPage,
    form: Entity<AssessmentForm>,
    question: Option<Question>,
    busy: Option<(SharedString, Task<()>)>,
    report: Report,
    /// No second time, also before the page knows it.
    is_submitted: bool,
}

impl EventEmitter<ReviewSent> for ReviewSending {}

impl ReviewSending {
    pub fn new(parts: SendParts, request: &EvaluationPage, form: Entity<AssessmentForm>) -> Self {
        Self {
            parts,
            request: request.clone(),
            form,
            question: None,
            busy: None,
            report: Report::default(),
            is_submitted: request.submitted.is_some(),
        }
    }

    pub fn update_request(&mut self, request: &EvaluationPage, cx: &mut Context<Self>) {
        self.request = request.clone();
        cx.notify();
    }

    /// Whether there was a question to close.
    pub fn close(&mut self, cx: &mut Context<Self>) -> bool {
        cx.notify();
        self.question.take().is_some()
    }

    /// Does this in the background; `then` gets what came out of it.
    fn work<T: Send + 'static>(
        &mut self,
        about: impl Into<SharedString>,
        work: impl FnOnce() -> T + Send + 'static,
        then: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let working = cx.background_spawn(async move { work() });
        let task = cx.spawn(async move |this, cx| {
            let done = working.await;
            let _ = this.update(cx, |this, cx| {
                this.busy = None;
                then(this, done, cx);
                cx.notify();
            });
        });
        self.report = Report::default();
        self.busy = Some((about.into(), task));
        cx.notify();
    }

    /// First what would happen (spec 074, F2).
    fn ask(&mut self, action: Action, cx: &mut Context<Self>) {
        self.form.update(cx, AssessmentForm::save);
        let draft = self.form.read(cx).draft().clone();
        let (sender, request) = (self.parts.sender.clone(), self.request.clone());
        let work = move || sender.summary(&request, &draft);
        let then = move |this: &mut Self, summary, _: &mut Context<Self>| match summary {
            Ok(summary) => {
                this.question = Some(Question {
                    action,
                    summary,
                    overwrite: BTreeSet::new(),
                });
            }
            Err(problem) => this.report_problem(problem),
        };
        self.work("Bezig met ophalen uit Portflow…", work, then, cx);
    }

    fn report_problem(&mut self, problem: String) {
        self.report = Report {
            lines: vec![problem.into()],
            is_problem: true,
            has_link: false,
        };
    }

    /// Only from the button in the question.
    fn send(&mut self, cx: &mut Context<Self>) {
        let Some(Question {
            action, overwrite, ..
        }) = self.question.take()
        else {
            return;
        };
        let draft = self.form.read(cx).draft().clone();
        let (sender, request) = (self.parts.sender.clone(), self.request.clone());
        let submits = action == Action::Submit;
        let work = move || sender.send(&request, &draft, &overwrite, submits);
        let then = move |this: &mut Self, sent, cx: &mut Context<Self>| match sent {
            Ok(sent) => this.sent(action, sent, cx),
            Err(problem) => this.report_problem(problem),
        };
        let about = if submits {
            "Bezig met versturen en indienen…"
        } else {
            "Bezig met versturen…"
        };
        self.work(about, work, then, cx);
    }

    fn sent(&mut self, action: Action, sent: Sent, cx: &mut Context<Self>) {
        let mut report = Report::default();
        match &sent.result {
            SendResult::Nothing => {
                report.is_problem = true;
                let nothing = "Niets verstuurd: je koos niets om te overschrijven.";
                report.lines.push(nothing.into());
            }
            SendResult::Draft => report.lines.push("Staat als concept in Portflow.".into()),
            SendResult::Submitted => {
                let role = self.request.role.text();
                let submitted = format!("Ingediend in Portflow, als {role}.");
                report.lines.push(submitted.into());
                self.is_submitted = true;
            }
            SendResult::NotSubmitted { reason, has_draft } => {
                report.is_problem = true;
                report.has_link = true;
                report.lines.push(reason.clone().into());
                if *has_draft {
                    let there = "Het concept staat wel in Portflow; maak het af met Bewerken in \
                                 Portflow.";
                    report.lines.push(there.into());
                }
            }
        }
        if !sent.kept.is_empty() {
            let kept = format!("Niet overschreven: {}.", sent.kept.join(", "));
            report.lines.push(kept.into());
        }
        let remarks = sent.remarks.into_iter().map(SharedString::from);
        report.lines.extend(remarks);
        self.report = report;
        if sent.result == SendResult::Nothing {
            return;
        }
        // The state of the request changed (spec 041).
        if let Some(student) = self.request.student {
            self.parts
                .fetcher
                .start(Scope::Screen(vec![student]), false);
        }
        cx.emit(ReviewSent);
        if action == Action::Edit {
            if self.parts.connection.keep_open() {
                self.open_review(cx);
            } else {
                self.report.has_link = true;
            }
        }
    }

    /// Shows the request in the login browser, without sending anything (spec 074, F7).
    fn open_review(&mut self, cx: &mut Context<Self>) {
        let Some(ids) = self.request.ids else {
            let unknown = "Het dashboard kent dit verzoek in Portflow nog niet. Klik op Verversen.";
            return self.report_problem(unknown.into());
        };
        let before = std::mem::take(&mut self.report.lines);
        let connection = self.parts.connection.clone();
        let browser = connection.status().browser;
        let about = format!(
            "Portflow wordt geopend in het {browser}-venster. Log in als daarom gevraagd wordt; \
             daarna opent de evaluatie vanzelf."
        );
        let work = move || connection.open_review(ids);
        let then = move |this: &mut Self, opened: Result<String, String>, _: &mut Context<Self>| {
            let is_problem = opened.is_err();
            let line = opened.unwrap_or_else(|problem| {
                format!("De evaluatie kon niet worden geopend: {problem}")
            });
            this.report = Report {
                lines: before.into_iter().chain([line.into()]).collect(),
                is_problem,
                has_link: is_problem,
            };
        };
        self.work(about, work, then, cx);
    }

    fn canvas_link(&self) -> Stateful<Div> {
        let address = self.parts.connection.canvas_url();
        button("Open in Portflow (via Canvas)", Emphasis::Plain)
            .on_click(move |_, _, cx| cx.open_url(&address))
    }

    fn actions(&self, is_connected: bool, cx: &Context<Self>) -> Div {
        let is_free = is_connected && self.busy.is_none();
        let actions = Action::ALL.map(|action| {
            let shown = button(action.label(), action.emphasis())
                .when(self.question.is_none(), |shown| {
                    shown.tooltip(tooltip([action.about()]))
                });
            if !is_free || self.is_submitted {
                return shown.opacity(0.5).cursor_default();
            }
            shown.on_click(cx.listener(move |this, _, _, cx| this.ask(action, cx)))
        });
        let open = if self.parts.connection.keep_open() {
            let open = button("Open in Portflow", Emphasis::Plain);
            if is_free {
                open.on_click(cx.listener(|this, _, _, cx| this.open_review(cx)))
            } else {
                open.opacity(0.5).cursor_default()
            }
        } else {
            self.canvas_link()
        };
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(8.))
            .children(actions)
            .child(open)
    }

    fn question(&self, question: &Question, window: &Window, cx: &Context<Self>) -> Div {
        let Question {
            action,
            summary,
            overwrite,
        } = question;
        let missing = summary.missing();
        let notes = if missing.is_empty() {
            vec![div().child("✓ Alles is ingevuld.")]
        } else {
            let missing = missing.into_iter();
            missing.map(|line| warning(format!("⚠ {line}"))).collect()
        };
        let conflicts = summary.has_conflicts().then(|| {
            muted(
                "In Portflow staat al iets bij de velden met “Overschrijven”. Vink aan wat je \
                 wilt vervangen; de rest blijft zoals het is.",
            )
        });
        let remarks = summary.remarks.iter().cloned().map(muted);
        let nothing =
            (!summary.can_send).then(|| warning("Er is nog niets ingevuld om te versturen."));
        let consequences = if *action == Action::Submit {
            let role = self.request.role.text();
            [
                warning(
                    "Na indienen kun je de beoordeling niet meer aanpassen, en ziet de student \
                     hem.",
                ),
                div().child(format!("Je dient in als {role}.")),
            ]
        } else {
            let elsewhere = "Heb de beoordeling niet tegelijk open in een ander Portflow-venster.";
            [muted(elsewhere), div()]
        };
        let send = button(
            action.confirmation(),
            match action {
                Action::Submit => Emphasis::Caution,
                Action::Edit | Action::Draft => Emphasis::Primary,
            },
        );
        let send = if summary.can_send {
            send.on_click(cx.listener(|this, _, _, cx| this.send(cx)))
        } else {
            send.opacity(0.5).cursor_default()
        };
        let back = button("Terug", Emphasis::Plain).on_click(cx.listener(|this, _, _, cx| {
            this.close(cx);
        }));
        let body = div()
            .id("summary")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .children(notes)
            .child(table(summary, overwrite, cx))
            .children(remarks)
            .children(conflicts)
            .children(nothing);
        let foot = div()
            .px(px(24.))
            .pt(px(16.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .border_t_1()
            .border_color(theme::border())
            .child(format!("Weet je het zeker? {}", action.about()))
            .children(consequences)
            .child(div().pt(px(8.)).flex().gap(px(10.)).child(send).child(back));
        let size = window.viewport_size();
        let dialog = div()
            .debug_selector(|| "samenvatting".into())
            .w(px(760.))
            .max_w(size.width - px(40.))
            .max_h(size.height - px(40.))
            .py(px(20.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .rounded(px(12.))
            .bg(theme::card())
            .text_size(px(14.))
            .shadow_lg()
            .child(heading(action.label()).px(px(24.)))
            .child(body)
            .child(foot);
        div()
            .occlude()
            .w(size.width)
            .h(size.height)
            .flex()
            .items_center()
            .justify_center()
            .bg(theme::shade())
            .child(dialog)
    }
}

fn warning(text: impl Into<SharedString>) -> Div {
    div()
        .text_color(theme::attention())
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

const COLUMNS: [(&str, f32); 5] = [
    ("Vaardigheid", 230.),
    ("Student vraagt", 110.),
    ("Jouw niveau", 110.),
    ("Toelichting", 110.),
    ("In Portflow nu", 150.),
];

fn row(cells: [Div; 5]) -> Div {
    let cells = cells.into_iter().zip(COLUMNS);
    let cells = cells.map(|(cell, (_, width))| {
        cell.w(px(width))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.))
    });
    div()
        .min_h(px(36.))
        .py(px(4.))
        .flex()
        .items_center()
        .border_t_1()
        .border_color(theme::border())
        .children(cells)
}

fn table(
    summary: &SendSummary,
    overwrite: &BTreeSet<Field>,
    cx: &Context<ReviewSending>,
) -> Stateful<Div> {
    let head = COLUMNS.map(|(name, _)| muted(name).text_size(px(12.)));
    let text = |has_text: bool| if has_text { "ingevuld" } else { "leeg" };
    let box_for = |field: Field, name: &str, is_conflict: bool| {
        is_conflict.then(|| {
            let is_on = overwrite.contains(&field);
            let selector = format!("overschrijven {name}");
            checkbox("Overschrijven", is_on)
                .debug_selector(|| selector)
                .on_click(cx.listener(move |this, _, _, cx| this.switch(field, cx)))
        })
    };
    let general = row([
        div()
            .font_weight(FontWeight::SEMIBOLD)
            .child("Algemene toelichting"),
        div(),
        div(),
        div().child(text(summary.has_general)),
        div()
            .flex_wrap()
            .child(text(summary.has_general_there))
            .children(box_for(
                Field::General,
                "algemeen",
                summary.is_general_conflict,
            )),
    ]);
    let rows = summary.rows.iter().enumerate().map(|(place, line)| {
        let SummaryRow {
            skill,
            claimed,
            level,
            has_text,
            there,
            is_conflict,
        } = line;
        let level = match level {
            Some(level) => div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(level.to_string()),
            None => warning("⚠ geen"),
        };
        let own_text = if *has_text {
            div().child("ingevuld")
        } else {
            warning("⚠ geen")
        };
        let field = Field::Skill(skill.code);
        let there = div()
            .flex_wrap()
            .child(there_text(there.as_ref()))
            .children(box_for(field, skill.code, *is_conflict));
        let selector = format!("regel {}", skill.code);
        row([
            div().child(skill_code(0, skill)).child(skill.name),
            div().child(claimed.map_or_else(|| "–".into(), |level| level.to_string())),
            level,
            own_text,
            there,
        ])
        .id(("row", place))
        .debug_selector(|| selector)
    });
    div()
        .id("table")
        .overflow_x_scroll()
        .restrict_scroll_to_axis()
        .flex_none()
        .child(row(head).border_t_0())
        .child(general)
        .children(rows)
}

/// "2 · met toelichting"
fn there_text(there: Option<&InPortflow>) -> String {
    let Some(there) = there else {
        return "niet in dit verzoek".into();
    };
    let text = there.has_text.then(|| "met toelichting".to_string());
    let parts: Vec<String> = there.level.clone().into_iter().chain(text).collect();
    if parts.is_empty() {
        return "leeg".into();
    }
    parts.join(" · ")
}

impl ReviewSending {
    fn switch(&mut self, field: Field, cx: &mut Context<Self>) {
        if let Some(question) = &mut self.question
            && !question.overwrite.remove(&field)
        {
            question.overwrite.insert(field);
        }
        cx.notify();
    }
}

impl Render for ReviewSending {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let status = self.parts.connection.status();
        let is_connected = status.valid_until.is_some();
        let hint = if !is_connected {
            "Er is geen verbinding met Portflow; log eerst in via Portflow verbinden.".to_string()
        } else if self.parts.connection.keep_open() {
            let browser = status.browser;
            format!(
                "Open in Portflow toont de evaluatie in het {browser}-venster, zonder iets te \
                 versturen."
            )
        } else {
            "Portflow opent op je portfolio; de evaluatie vind je onder Interacties.".into()
        };
        let moment = match (&self.request.submitted, &self.request.sent) {
            (Some(at), _) => Some(format!("Ingediend in Portflow op: {at}")),
            (None, Some(at)) => Some(format!("Verstuurd naar Portflow op: {at}")),
            (None, None) => None,
        };
        let moment = moment.map(|moment| {
            muted(moment)
                .text_size(px(13.))
                .debug_selector(|| "verstuurd op".into())
        });
        let busy = self
            .busy
            .as_ref()
            .map(|(about, _)| muted(about.clone()).debug_selector(|| "bezig met Portflow".into()));
        let is_problem = self.report.is_problem;
        let report = self.report.lines.iter().map(|line| {
            div()
                .debug_selector(|| line.to_string())
                .when(is_problem, |shown| shown.text_color(theme::accent()))
                .child(line.clone())
        });
        // Over the whole window, also when this part is scrolled.
        let question = self.question.as_ref().map(|question| {
            let shown = self.question(question, window, cx);
            deferred(anchored().position(Point::default()).child(shown)).with_priority(2)
        });
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .pt(px(16.))
            .border_t_1()
            .border_color(theme::border())
            .child(self.actions(is_connected, cx))
            .child(muted(hint).text_size(px(13.)))
            .children(busy)
            .children(report)
            .children(self.report.has_link.then(|| self.canvas_link()))
            .children(moment)
            .children(question)
    }
}
