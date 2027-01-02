//! One review request: what the student wrote and the evidence at the left, and the own
//! assessment at the right (specs 039, 055, 078).

use std::collections::HashMap;
use std::rc::Rc;

use domain::{
    AskedSkill, EvaluationPage as Request, LEF, Message, Note, RequestState, StoreError, TextBlock,
};
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Div, Entity, EventEmitter, FontWeight, SharedString, Stateful, Task,
    Window, div, px,
};
use jiff::tz::TimeZone;
use ui::{OnEvidence, rich_text_with_evidence, theme, tooltip};

use crate::ai_card::AiCard;
use crate::ai_parts::{AiParts, OpenAiSetup};
use crate::assessment_form::AssessmentForm;
use crate::columns::Columns;
use crate::evaluation_parts::{assessor_text, bubble, claimed_text, skill_code};
use crate::evidence_view::{Chosen, EvidenceParts, EvidenceView};
use crate::parts::{Loading, OpenStudent, card, heading, muted, problem_line};
use crate::review_sending::{ReviewSending, ReviewSent, SendParts};
use crate::student_page::fetch_evidence;
use crate::theme_card::{OpenThemes, ThemeCard};

/// The name of a tab is cut off when it has more letters than about this.
const WHOLE_TAB: usize = 24;

/// Opens the page of this request.
pub struct OpenEvaluation(pub i64);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Explanation,
    Overview,
    Themes,
    Evidence(i64),
}

enum Shown {
    Loading,
    Gone,
    There(Box<Request>),
}

pub struct EvaluationPage {
    parts: EvidenceParts,
    sending: SendParts,
    ai: AiParts,
    id: Option<i64>,
    shown: Shown,
    tab: Tab,
    /// Fetched when their tab opens for the first time.
    evidence: HashMap<i64, Entity<EvidenceView>>,
    form: Option<(Entity<AssessmentForm>, Entity<ReviewSending>)>,
    /// Only for a request with skills.
    overview: Option<Entity<AiCard>>,
    themes: Option<Entity<ThemeCard>>,
    columns: Columns,
    loading: Loading,
    fetching: Option<Task<()>>,
    problem: Option<SharedString>,
}

impl EventEmitter<OpenStudent> for EvaluationPage {}
impl EventEmitter<OpenAiSetup> for EvaluationPage {}
impl EventEmitter<OpenThemes> for EvaluationPage {}

impl EvaluationPage {
    pub fn new(parts: EvidenceParts, sending: SendParts, ai: AiParts) -> Self {
        Self {
            columns: Columns::new(parts.store.clone()),
            parts,
            sending,
            ai,
            id: None,
            shown: Shown::Loading,
            tab: Tab::Explanation,
            evidence: HashMap::new(),
            form: None,
            overview: None,
            themes: None,
            loading: Loading::default(),
            fetching: None,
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
        self.tab = Tab::Explanation;
        self.evidence.clear();
        self.form = None;
        self.overview = None;
        self.themes = None;
        self.columns.scroll_to_top();
        self.reload(cx);
    }

    /// From the start, after the names were hidden or shown again.
    pub fn reopen(&mut self, cx: &mut Context<Self>) {
        if let Some(request) = self.id {
            self.open(request, cx);
        }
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
        match &self.overview {
            Some(overview) => overview.update(cx, AiCard::reload),
            None if !request.skills.is_empty() => {
                let (parts, id) = (self.ai.clone(), request.request_id);
                let overview = cx.new(|cx| AiCard::new(parts, id, cx));
                // The page does not wait for Ollama (spec 070, F1).
                overview.update(cx, AiCard::check);
                cx.subscribe(&overview, |_, _, _: &OpenAiSetup, cx| cx.emit(OpenAiSetup))
                    .detach();
                self.overview = Some(overview);
            }
            None => {}
        }
        match &self.themes {
            Some(themes) => themes.update(cx, ThemeCard::reload),
            None if !request.skills.is_empty() => {
                let (parts, id) = (self.ai.themes.clone(), request.request_id);
                let themes = cx.new(|cx| ThemeCard::new(parts, id, cx));
                cx.subscribe(&themes, |_, _, _: &OpenThemes, cx| cx.emit(OpenThemes))
                    .detach();
                self.themes = Some(themes);
            }
            None => {}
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

    pub fn ai_changed(&mut self, cx: &mut Context<Self>) {
        if let Some(overview) = &self.overview {
            overview.update(cx, AiCard::changed);
        }
        if let Some(themes) = &self.themes {
            themes.update(cx, ThemeCard::changed);
        }
    }

    fn open_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.tab = tab;
        self.columns.scroll_left_to_top();
        // Ollama may have been started meanwhile.
        if let (Tab::Overview, Some(overview)) = (tab, &self.overview) {
            overview.update(cx, AiCard::check);
        }
        // The themes may have been changed meanwhile.
        if let (Tab::Themes, Some(themes)) = (tab, &self.themes) {
            themes.update(cx, ThemeCard::reload);
        }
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
            let id: gpui::ElementId = match tab {
                Tab::Explanation => "explanation".into(),
                Tab::Overview => "overview".into(),
                Tab::Themes => "themes".into(),
                Tab::Evidence(evidence) => ("evidence", evidence.unsigned_abs()).into(),
            };
            div()
                .id(id)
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
                .when(name.chars().count() > WHOLE_TAB, |tab| {
                    tab.tooltip(tooltip([name]))
                })
                .on_click(cx.listener(move |this, _, _, cx| this.open_tab(tab, cx)))
        };
        let evidence = request.mentions.iter();
        let evidence = evidence.map(|(id, name)| tab(Tab::Evidence(*id), name.clone(), cx));
        let line = div().w(px(1.)).h(px(24.)).bg(theme::border());
        div()
            .flex_none()
            .px(px(32.))
            .py(px(16.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .border_b_1()
            .border_color(theme::border())
            .child(tab(Tab::Explanation, "Uitleg".into(), cx))
            .when(self.overview.is_some(), |tabs| {
                tabs.child(tab(Tab::Overview, "AI-overzicht".into(), cx))
            })
            .when(self.themes.is_some(), |tabs| {
                tabs.child(tab(Tab::Themes, "Thema's".into(), cx))
            })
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
            Tab::Overview => div().children(self.overview.clone()).into_any_element(),
            Tab::Themes => div().children(self.themes.clone()).into_any_element(),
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
}

pub fn said(text: &'static str) -> AnyElement {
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
        if let Err(problem) = self.columns.save_if_dropped(cx) {
            self.problem = Some(problem.into());
        }
        let page = div()
            .id("evaluation")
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
        let shown = self
            .columns
            .show(Some(tabs), content, right, Self::columns, window, cx);
        page.child(shown)
    }
}
