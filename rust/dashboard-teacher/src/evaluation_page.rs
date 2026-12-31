//! One review request: what the student wrote and the evidence at the left, and the own
//! assessment at the right (specs 039, 055, 078).

use std::collections::HashMap;
use std::rc::Rc;

use domain::{
    AskedSkill, EvaluationPage as Request, LEF, Message, Note, RequestState, StoreError, TextBlock,
};
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Div, DragMoveEvent, Empty, Entity, EventEmitter, FontWeight,
    ScrollHandle, SharedString, Stateful, Task, Window, div, px, relative,
};
use jiff::tz::TimeZone;
use ui::{OnEvidence, rich_text_with_evidence, theme, tooltip};

use crate::assessment_form::AssessmentForm;
use crate::evaluation_parts::{assessor_text, bubble, claimed_text, skill_code};
use crate::evidence_view::{Chosen, EvidenceParts, EvidenceView};
use crate::parts::{Loading, OpenStudent, card, heading, muted, problem_line};
use crate::review_sending::{ReviewSending, ReviewSent, SendParts};
use crate::student_page::fetch_evidence;

/// The share of the left part, in percent.
const SPLIT: &str = "evaluation_split";
const DEFAULT_SPLIT: f32 = 70.;
const LEAST_LEFT: f32 = 400.;
const LEAST_RIGHT: f32 = 320.;
/// In a narrower window the parts are below each other.
const TWO_COLUMNS: f32 = 1100.;
const DIVIDER: f32 = 12.;

/// Opens the page of this request.
pub struct OpenEvaluation(pub i64);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Explanation,
    Evidence(i64),
}

enum Shown {
    Loading,
    Gone,
    There(Box<Request>),
}

/// What is dragged, for GPUI.
struct Divider;

pub struct EvaluationPage {
    parts: EvidenceParts,
    sending: SendParts,
    id: Option<i64>,
    shown: Shown,
    tab: Tab,
    /// Fetched when their tab opens for the first time.
    evidence: HashMap<i64, Entity<EvidenceView>>,
    form: Option<(Entity<AssessmentForm>, Entity<ReviewSending>)>,
    split: f32,
    is_split_saved: bool,
    loading: Loading,
    fetching: Option<Task<()>>,
    problem: Option<SharedString>,
    left: ScrollHandle,
    right: ScrollHandle,
}

impl EventEmitter<OpenStudent> for EvaluationPage {}

fn saved_split(saved: Option<String>) -> f32 {
    let split = saved.and_then(|split| split.parse().ok());
    split
        .filter(|split| (10.0..=90.0).contains(split))
        .unwrap_or(DEFAULT_SPLIT)
}

impl EvaluationPage {
    pub fn new(parts: EvidenceParts, sending: SendParts) -> Self {
        Self {
            split: saved_split(parts.store.setting(SPLIT)),
            parts,
            sending,
            id: None,
            shown: Shown::Loading,
            tab: Tab::Explanation,
            evidence: HashMap::new(),
            form: None,
            is_split_saved: true,
            loading: Loading::default(),
            fetching: None,
            problem: None,
            left: ScrollHandle::new(),
            right: ScrollHandle::new(),
        }
    }

    pub fn open(&mut self, request: i64, cx: &mut Context<Self>) {
        self.leave(cx);
        self.id = Some(request);
        self.shown = Shown::Loading;
        self.tab = Tab::Explanation;
        self.evidence.clear();
        self.form = None;
        self.left = ScrollHandle::new();
        self.right = ScrollHandle::new();
        self.reload(cx);
    }

    /// Before another page opens.
    pub fn leave(&mut self, cx: &mut Context<Self>) {
        if let Some((form, _)) = &self.form {
            form.update(cx, AssessmentForm::save);
        }
    }

    /// Whether there was a question on top of the page.
    pub fn close_question(&mut self, cx: &mut Context<Self>) -> bool {
        let form = self.form.as_ref();
        form.is_some_and(|(_, sending)| sending.update(cx, ReviewSending::close))
    }

    /// The student and the title, for the top bar.
    pub fn path(&self) -> (Option<i64>, SharedString, SharedString) {
        match &self.shown {
            Shown::There(request) => (
                request.student,
                request.student_name.clone().into(),
                request.title.clone().into(),
            ),
            Shown::Loading | Shown::Gone => (None, "Evaluatie".into(), "".into()),
        }
    }

    pub fn student(&self) -> Option<i64> {
        match &self.shown {
            Shown::There(request) => request.student,
            Shown::Loading | Shown::Gone => None,
        }
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.id else {
            return;
        };
        if !self.loading.start() {
            return;
        }
        let store = self.parts.store.clone();
        let loading = cx.background_spawn(async move {
            let stored = store.stored_request(id)?;
            Ok(stored.and_then(|stored| stored.page(&LEF, &TimeZone::system())))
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
                let problem = format!("De evaluatie kon niet worden gelezen: {error}");
                self.problem = Some(problem.into());
                return;
            }
        };
        let is_first = matches!(self.shown, Shown::Loading);
        if request.state == RequestState::ToFillIn {
            match &self.form {
                Some((form, sending)) => {
                    form.update(cx, |form, cx| form.update_request(&request, cx));
                    sending.update(cx, |sending, cx| sending.update_request(&request, cx));
                }
                None => {
                    let store = self.parts.store.clone();
                    let form = cx.new(|cx| AssessmentForm::new(store, &request, cx));
                    let parts = self.sending.clone();
                    let sending = cx.new(|_| ReviewSending::new(parts, &request, form.clone()));
                    cx.subscribe(&sending, |this, _, _: &ReviewSent, cx| this.reload(cx))
                        .detach();
                    self.form = Some((form, sending));
                }
            }
        } else {
            self.form = None;
        }
        if let Some(student) = request.student.filter(|_| is_first) {
            self.fetch_evidence(student, cx);
        }
        self.shown = Shown::There(Box::new(request));
    }

    /// For what was said about the evidence. The page does not wait for it.
    fn fetch_evidence(&mut self, student: i64, cx: &mut Context<Self>) {
        let (store, reader) = (self.parts.store.clone(), self.parts.reader.clone());
        let fetching = cx.background_spawn(async move {
            // The tab of the evidence itself tells what is wrong.
            let _ = fetch_evidence(&*store, &reader, student);
        });
        self.fetching = Some(fetching);
    }

    fn open_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.tab = tab;
        self.left.set_offset(gpui::Point::default());
        if let (Tab::Evidence(evidence), Some(student)) = (tab, self.student())
            && !self.evidence.contains_key(&evidence)
        {
            let parts = self.parts.clone();
            let chosen = Chosen::Evidence(vec![evidence]);
            let view = cx.new(|cx| EvidenceView::new(parts, student, chosen, cx));
            self.evidence.insert(evidence, view);
        }
        cx.notify();
    }

    fn tabs(&self, request: &Request, cx: &Context<Self>) -> Div {
        let tab = |tab: Tab, name: String, cx: &Context<Self>| {
            let is_open = self.tab == tab;
            let selector = format!("tab {name}");
            let id = match tab {
                Tab::Explanation => 0,
                Tab::Evidence(evidence) => evidence.unsigned_abs(),
            };
            div()
                .id(("tab", id))
                .debug_selector(|| selector)
                .max_w(px(240.))
                .px(px(12.))
                .py(px(6.))
                .rounded(px(8.))
                .border_1()
                .border_color(theme::border())
                .cursor_pointer()
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .map(|button| {
                    if is_open {
                        let button = button.bg(theme::primary()).border_color(theme::primary());
                        button.text_color(theme::sidebar_text_strong())
                    } else {
                        button.hover(|style| style.bg(theme::page()))
                    }
                })
                .child(div().truncate().child(name.clone()))
                .tooltip(tooltip([name]))
                .on_click(cx.listener(move |this, _, _, cx| this.open_tab(tab, cx)))
        };
        let evidence = request.mentions.iter();
        let evidence = evidence.map(|(id, name)| tab(Tab::Evidence(*id), name.clone(), cx));
        let line = div().w(px(1.)).h(px(24.)).bg(theme::border());
        div()
            .flex_none()
            .p(px(16.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .border_b_1()
            .border_color(theme::border())
            .child(tab(Tab::Explanation, "Uitleg".into(), cx))
            .when(!request.mentions.is_empty(), |tabs| tabs.child(line))
            .children(evidence)
    }

    /// A click on evidence in a text opens its tab.
    fn on_evidence(&self, cx: &Context<Self>) -> OnEvidence {
        let page = cx.weak_entity();
        Rc::new(move |evidence, _: &mut Window, cx: &mut App| {
            let _ = page.update(cx, |page, cx| page.open_tab(Tab::Evidence(evidence), cx));
        })
    }

    fn explanation(&self, request: &Request, cx: &Context<Self>) -> Div {
        let on_evidence = self.on_evidence(cx);
        let written = |id: &'static str, text: &[TextBlock]| {
            rich_text_with_evidence(id, text, on_evidence.clone())
        };
        let note = match &request.note {
            Note::Hidden => said("De toelichting is alleen zichtbaar voor de beoordelaar."),
            Note::NotFetched => said("Klik op Verversen om de toelichting op te halen."),
            Note::Text(text) if text.is_empty() => {
                said("De student heeft geen toelichting geschreven.")
            }
            Note::Text(text) => written("note", text).into_any_element(),
        };
        let general = request.general.iter().enumerate().map(|(place, message)| {
            message_bubble(("general", place), message, Some(on_evidence.clone())).bg(theme::page())
        });
        let general = (!request.general.is_empty()).then(|| {
            let title = "Algemene toelichting bij de evaluatie";
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .debug_selector(|| title.into())
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .children(general)
        });
        let skills = request.skills.iter().enumerate().map(|(place, asked)| {
            let date = asked.date.map(domain::date_text);
            let about = [Some(claimed_text("vraagt", asked.claimed)), date];
            let about: Vec<String> = about.into_iter().flatten().collect();
            let text = if asked.text.is_empty() {
                said("Geen tekst bij de zelfevaluatie.")
            } else {
                written("self", &asked.text).into_any_element()
            };
            div()
                .id(("asked", place))
                .pl(px(14.))
                .border_l_3()
                .border_color(theme::category(asked.skill.category))
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(skill_title(asked).child(muted(format!("· {}", about.join(" · ")))))
                .child(text)
        });
        div()
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(heading("Toelichting van de student"))
                    .child(note),
            )
            .children(general)
            .children(skills)
    }

    fn left(&self, request: &Request, cx: &Context<Self>) -> (Div, AnyElement) {
        let content = match self.tab {
            Tab::Explanation => self.explanation(request, cx).into_any_element(),
            Tab::Evidence(evidence) => match self.evidence.get(&evidence) {
                Some(view) => view.clone().into_any_element(),
                None => said("Dit bewijsstuk kan niet worden getoond."),
            },
        };
        (self.tabs(request, cx), content)
    }

    fn right(&self, request: &Request) -> AnyElement {
        match &self.form {
            Some((form, sending)) => div()
                .flex()
                .flex_col()
                .gap(px(20.))
                .child(form.clone())
                .child(sending.clone())
                .into_any_element(),
            None => assessed(request).into_any_element(),
        }
    }

    fn divider(&self) -> Stateful<Div> {
        let grip = div()
            .w(px(4.))
            .h(px(36.))
            .rounded_full()
            .bg(theme::dot_grey());
        div()
            .id("divider")
            .debug_selector(|| "scheiding".into())
            .w(px(DIVIDER))
            .h_full()
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(4.))
            .cursor_col_resize()
            .hover(|style| style.bg(theme::chosen()))
            .child(grip)
            .on_drag(Divider, |_, _, _, cx| cx.new(|_| Empty))
    }

    fn drag(&mut self, event: &DragMoveEvent<Divider>, _: &mut Window, cx: &mut Context<Self>) {
        let width = event.bounds.size.width;
        let most = width - px(LEAST_RIGHT + DIVIDER);
        let left = event.event.position.x - event.bounds.left() - px(DIVIDER / 2.);
        let left = left.min(most).max(px(LEAST_LEFT));
        self.split = left / width * 100.;
        self.is_split_saved = false;
        cx.notify();
    }

    fn save_split(&mut self) {
        self.is_split_saved = true;
        let saved = self
            .parts
            .store
            .set_setting(SPLIT, &format!("{:.1}", self.split));
        if saved.is_err() {
            self.problem = Some("De verdeling kon niet worden bewaard.".into());
        }
    }
}

fn said(text: &'static str) -> AnyElement {
    let shown = muted(text).debug_selector(|| text.into());
    shown.into_any_element()
}

pub fn skill_title(asked: &AskedSkill) -> Div {
    let name = div()
        .font_weight(FontWeight::SEMIBOLD)
        .child(asked.skill.name);
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.))
        .child(skill_code(0, &asked.skill))
        .child(name)
}

fn message_bubble(
    id: (&'static str, usize),
    message: &Message,
    on_evidence: Option<OnEvidence>,
) -> Stateful<Div> {
    bubble(
        id,
        &message.author,
        message.about(),
        None,
        &message.text,
        on_evidence,
    )
}

/// What the assessors gave, for a request that the user cannot fill in (spec 055, F11).
fn assessed(request: &Request) -> Div {
    let why = if request.state == RequestState::WithColleague {
        "Dit verzoek staat bij een collega; je kunt het hier niet invullen."
    } else {
        "Dit verzoek is al beoordeeld."
    };
    let skills = request.skills.iter().enumerate().map(|(place, asked)| {
        let given = asked.assessed.iter().enumerate();
        let given = given.map(|(place, message)| {
            message_bubble(("given", place), message, None).bg(theme::page())
        });
        div()
            .id(("given", place))
            .pl(px(14.))
            .border_l_3()
            .border_color(theme::category(asked.skill.category))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(skill_title(asked))
            .child(muted(assessor_text(asked)).text_size(px(13.)))
            .children(given)
            .when(asked.assessed.is_empty(), |shown| {
                shown.child(said("Nog niet beoordeeld."))
            })
    });
    div()
        .flex()
        .flex_col()
        .gap(px(20.))
        .child(heading("Beoordeling"))
        .child(said(why))
        .children(skills)
}

impl Render for EvaluationPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.is_split_saved && !cx.has_active_drag() {
            self.save_split();
        }
        let page = div()
            .id("evaluation")
            .size_full()
            .px(px(24.))
            .py(px(16.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .children(self.problem.clone().map(problem_line));
        let request = match &self.shown {
            Shown::Loading => return page,
            Shown::Gone => {
                let gone = "Dit evaluatieverzoek bestaat niet (meer).";
                let shown = card().p(px(24.)).debug_selector(|| gone.into());
                return page.child(shown.child(gone));
            }
            Shown::There(request) => request,
        };
        let unknown = request.student.is_none().then(|| {
            let unknown = "Deze student staat niet in het dashboard. Voeg de student toe bij \
                           Beheer › Studenten en klik op Verversen om de voortgang en de \
                           bewijsstukken te zien.";
            let shown = muted(unknown).debug_selector(|| "student onbekend".into());
            card().flex_none().p(px(16.)).child(shown)
        });
        let page = page.children(unknown);
        let (tabs, content) = self.left(request, cx);
        let right = self.right(request);
        let left = card().flex().flex_col().child(tabs);
        if window.viewport_size().width < px(TWO_COLUMNS) {
            return page
                .overflow_y_scroll()
                .track_scroll(&self.left)
                .child(left.flex_none().child(div().p(px(20.)).child(content)))
                .child(card().flex_none().p(px(20.)).child(right));
        }
        let content = div()
            .id("left")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.left)
            .p(px(20.))
            .child(content);
        let left = left
            .debug_selector(|| "links".into())
            .h_full()
            .flex_basis(relative(self.split / 100.))
            .flex_grow(0.)
            .flex_shrink_1()
            .min_w(px(LEAST_LEFT))
            .child(content);
        let right = card()
            .debug_selector(|| "rechts".into())
            .id("right")
            .h_full()
            .flex_1()
            .flex_basis(px(0.))
            .min_w(px(LEAST_RIGHT))
            .overflow_y_scroll()
            .track_scroll(&self.right)
            .p(px(20.))
            .child(right);
        let columns = div()
            .id("columns")
            .flex_1()
            .min_h_0()
            .flex()
            .on_drag_move(cx.listener(Self::drag))
            .child(left)
            .child(self.divider())
            .child(right);
        page.child(columns)
    }
}
