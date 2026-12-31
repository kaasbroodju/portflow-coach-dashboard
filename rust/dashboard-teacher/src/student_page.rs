//! The page of one student (spec 032; spec 059, F3-F5).

use std::sync::Arc;

use domain::{
    AssessedRequest, Block, BlockKind, Category, EvaluationStore, LEF, Period, RequestLine,
    Selection, SelfAssessment, StoreError, StudentPage as Student, StudentRow, Week, date_text,
    open_requests, weeks,
};
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, EventEmitter, FontWeight, Point, Rgba, ScrollHandle, SharedString,
    Stateful, Task, Window, div, px,
};
use sync::EvidenceReader;
use ui::{Emphasis, button, theme, tooltip};

use crate::evaluation_page::OpenEvaluation;
use crate::evaluation_parts::{
    category_name, level_cell, line_dates, line_skills, line_title, list_card, list_line,
    skill_code, tag,
};
use crate::evidence_timeline::{ShownEvidence, evidence_block};
use crate::overview_page::current_period;
use crate::parts::{Loading, card, heading, muted, problem_line};
use crate::reading_panel::{Read, Reading};

/// The name in front of the skills.
const NAME: f32 = 220.;
/// A week is at least this wide; "JKO ?" has to fit.
const WEEK: f32 = 38.;
const BLOCK: f32 = 18.;
/// So many weeks can have their number and date below them.
const MOST_LABELS: usize = 26;

/// Opens the form of this student.
pub struct EditStudent(pub i64);

enum Shown {
    Loading,
    Gone,
    There(Box<Student>, ShownEvidence),
}

pub struct StudentPage {
    store: Arc<dyn EvaluationStore>,
    reader: EvidenceReader,
    id: Option<i64>,
    shown: Shown,
    /// The user never chose a period.
    is_running_semester: bool,
    colours_off: Vec<String>,
    loading: Loading,
    /// The evidence of the student, from Portflow.
    fetching: Option<Task<()>>,
    fetch_problem: Option<SharedString>,
    problem: Option<SharedString>,
    scroll: ScrollHandle,
}

impl EventEmitter<EditStudent> for StudentPage {}
impl EventEmitter<OpenEvaluation> for StudentPage {}
impl EventEmitter<Read> for StudentPage {}

/// Makes that a click shows the texts, if there is something to show (spec 037, F3).
fn readable(
    shown: Stateful<Div>,
    student: i64,
    selection: Selection,
    cx: &Context<StudentPage>,
) -> Stateful<Div> {
    if selection.is_empty() {
        return shown;
    }
    shown
        .cursor_pointer()
        .on_click(cx.listener(move |_, _, _, cx| {
            let what = Reading::Evaluations(selection.clone());
            cx.emit(Read { student, what });
        }))
}

/// Of the student's own period. An error is a text for the user.
pub fn fetch_evidence(
    store: &dyn EvaluationStore,
    reader: &EvidenceReader,
    student: i64,
) -> Result<(), String> {
    match store.student_page(&LEF, current_period(store), student) {
        Ok(Some(page)) => reader.fetch(student, page.period),
        // The page itself tells that.
        Ok(None) | Err(_) => Ok(()),
    }
}

/// Makes that a click opens the page of the request.
fn opens(shown: Stateful<Div>, request: Option<i64>, cx: &Context<StudentPage>) -> Stateful<Div> {
    let Some(request) = request else {
        return shown;
    };
    shown
        .cursor_pointer()
        .hover(|style| style.bg(theme::page()))
        .on_click(cx.listener(move |_, _, _, cx| cx.emit(OpenEvaluation(request))))
}

impl StudentPage {
    pub fn new(store: Arc<dyn EvaluationStore>, reader: EvidenceReader) -> Self {
        Self {
            store,
            reader,
            id: None,
            shown: Shown::Loading,
            is_running_semester: false,
            colours_off: Vec::new(),
            loading: Loading::default(),
            fetching: None,
            fetch_problem: None,
            problem: None,
            scroll: ScrollHandle::new(),
        }
    }

    pub fn open(&mut self, student: i64, cx: &mut Context<Self>) {
        if self.id != Some(student) {
            self.shown = Shown::Loading;
            self.scroll.set_offset(Point::default());
        }
        self.id = Some(student);
        self.reload(cx);
        self.fetch_evidence(cx);
    }

    /// In the background; until then the page shows what is stored (spec 034, F1).
    pub fn fetch_evidence(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.id else {
            return;
        };
        self.fetch_problem = None;
        let (store, reader) = (self.store.clone(), self.reader.clone());
        let fetching = cx.background_spawn(async move { fetch_evidence(&*store, &reader, id) });
        self.fetching = Some(cx.spawn(async move |this, cx| {
            let fetched = fetching.await;
            let _ = this.update(cx, |this, cx| {
                this.fetching = None;
                this.fetch_problem = fetched.err().map(Into::into);
                this.reload(cx);
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub fn student(&self) -> Option<i64> {
        self.id
    }

    pub fn title(&self) -> SharedString {
        match &self.shown {
            Shown::There(student, _) => student.row.name.clone().into(),
            Shown::Loading | Shown::Gone => "Student".into(),
        }
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.id else {
            return;
        };
        if !self.loading.start() {
            return;
        }
        self.colours_off = self.store.colours_off();
        self.is_running_semester = Period::saved(&*self.store).is_none();
        let store = self.store.clone();
        let loading = cx.background_spawn(async move {
            let page = store.student_page(&LEF, current_period(&*store), id)?;
            let Some(page) = page else {
                return Ok(None);
            };
            let evidence = ShownEvidence::new(&store.evidence(id)?, page.period);
            Ok(Some((page, evidence)))
        });
        cx.spawn(async move |this, cx| {
            let loaded: Result<_, StoreError> = loading.await;
            let _ = this.update(cx, |this, cx| {
                // Another student may have been opened meanwhile.
                if this.id == Some(id) {
                    this.problem = None;
                    match loaded {
                        Ok(Some((student, evidence))) => {
                            this.shown = Shown::There(Box::new(student), evidence);
                        }
                        Ok(None) => this.shown = Shown::Gone,
                        Err(error) => {
                            let problem = format!("De student kon niet worden gelezen: {error}");
                            this.problem = Some(problem.into());
                        }
                    }
                }
                cx.notify();
                if this.loading.finish() {
                    this.reload(cx);
                }
            });
        })
        .detach();
    }

    fn progress(&self, student: &Student, evidence: &ShownEvidence, cx: &Context<Self>) -> Div {
        let row = &student.row;
        let id = row.id;
        let note = if student.has_own_period {
            " (eigen periode)"
        } else if self.is_running_semester {
            " (het lopende semester)"
        } else {
            ""
        };
        let edit = button("Bewerken", Emphasis::Plain)
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(EditStudent(id))));
        let period = format!("{}{note}", student.period.text());
        let selector = period.clone();
        let title = div()
            .child(heading("Voortgang"))
            .child(muted(period).debug_selector(|| selector));
        let head = div()
            .flex()
            .items_start()
            .justify_between()
            .child(title)
            .child(edit);
        let levels = row.progress.cells.iter().enumerate().map(|(place, cell)| {
            let selector = format!("niveau {}", cell.skill.code);
            let level = level_cell(place, selector, cell, &self.colours_off);
            skill_place().child(readable(level, id, cell.selection(), cx))
        });
        let weeks = weeks(&row.progress, student.period);
        let message = if self.fetching.is_some() {
            Some("Bewijsstukken ophalen…".into())
        } else {
            self.fetch_problem.clone()
        };
        let has_assessment = !row.progress.full_assessments.is_empty();
        let name = name_place()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(row.name.clone()),
            )
            .when(has_assessment, |name| {
                name.child(tag("Assessment ingeleverd", theme::assessment()))
            });
        let levels = table_line().child(name).children(levels);
        let table = div()
            .text_size(px(14.))
            .child(skill_header())
            .child(levels)
            .child(assessment_line(id, student.self_assessment.as_ref(), cx));
        card()
            .flex_none()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(head)
            .child(muted(facts(row)))
            .child(table)
            .child(heading("Evaluaties per week"))
            .child(week_chart(id, &weeks, cx))
            .child(evidence_block(id, evidence, &weeks, message, cx))
    }
}

/// What the overview has in its columns.
fn facts(row: &StudentRow) -> String {
    let semester = row.semester.map(|semester| format!("Semester {semester}"));
    let squad = row
        .squad
        .as_ref()
        .map(|squad| squad.long_name().to_string());
    let role = row.squad_role.as_ref().map(|role| role.label().to_string());
    let guilds = row.guilds.iter().map(|member| member.guild.name.clone());
    let coach = row
        .coach
        .as_ref()
        .map(|coach| format!("coach {}", coach.name));
    let access = (!row.has_access).then(|| "portfolio niet gedeeld".to_string());
    let facts = semester.into_iter().chain(squad).chain(role).chain(guilds);
    let facts: Vec<String> = facts.chain(coach).chain(access).collect();
    facts.join(" · ")
}

fn name_place() -> Div {
    div().w(px(NAME)).flex_none()
}

fn skill_place() -> Div {
    div()
        .flex_1()
        .min_w(px(46.))
        .max_w(px(90.))
        .flex()
        .justify_center()
}

fn table_line() -> Div {
    div()
        .flex()
        .items_center()
        .min_h(px(38.))
        .border_t_1()
        .border_color(theme::border())
}

fn skill_header() -> Div {
    let skills = LEF.iter().enumerate().map(|(place, skill)| {
        let title = div()
            .id(("header", place))
            .w_full()
            .mx(px(1.))
            .pt(px(4.))
            .flex()
            .justify_center()
            .border_t_3()
            .border_color(theme::category(skill.category))
            .child(skill.code)
            .tooltip(tooltip([skill.name]));
        skill_place().child(title)
    });
    div()
        .flex()
        .pb(px(4.))
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme::text_muted())
        .child(name_place().pt(px(7.)).child("Student"))
        .children(skills)
}

/// Spec 059, F3, F4.
fn assessment_line(
    student: i64,
    assessment: Option<&SelfAssessment>,
    cx: &Context<StudentPage>,
) -> Div {
    let label = tag("Assessment", theme::assessment());
    let Some(assessment) = assessment else {
        let empty = "Nog geen zelfassessment ingeleverd";
        return table_line()
            .child(name_place().flex().child(label))
            .child(muted(empty).debug_selector(|| empty.into()));
    };
    let date = muted(assessment.submitted_text()).text_size(px(12.));
    let name = name_place()
        .id("assessment")
        .flex()
        .items_center()
        .gap(px(8.))
        .child(label)
        .child(date)
        .tooltip(tooltip([assessment.title.clone()]));
    let levels = assessment.skills.iter().enumerate().map(|(place, level)| {
        let selector = format!("assessment {} {}", level.skill.code, level.text());
        let shown = level_given(level.text())
            .id(("assessed", place))
            .debug_selector(|| selector)
            .tooltip(tooltip([level.details()]))
            .when(level.differs(), |shown| {
                let colours = theme::different_level();
                shown
                    .bg(colours.background)
                    .text_color(colours.text)
                    .border_color(theme::accent())
            });
        skill_place().child(shown)
    });
    let request = Selection::request(assessment.request_id);
    let name = name.debug_selector(|| "assessment".into());
    table_line()
        .child(readable(name, student, request, cx))
        .children(levels)
}

/// Neutral: the colours of the other cells stand for the number of evaluations.
fn level_given(text: String) -> Div {
    div()
        .px(px(7.))
        .py(px(1.))
        .rounded(px(6.))
        .border_1()
        .border_color(theme::border())
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

fn block_colour(block: &Block) -> Rgba {
    match block.kind {
        BlockKind::Achieved => theme::achieved_block(block.skill.category),
        BlockKind::WithColleague => theme::with_colleague_block(),
        BlockKind::WithMe => theme::with_me_block(),
    }
}

fn week_chart(student: i64, weeks: &[Week], cx: &Context<StudentPage>) -> AnyElement {
    let tallest = weeks.iter().map(|week| week.blocks.len()).max();
    let tallest = tallest.unwrap_or_default();
    if tallest == 0 {
        let empty = "Nog geen evaluaties in deze semesterperiode.";
        return muted(empty)
            .debug_selector(|| empty.into())
            .into_any_element();
    }
    let columns = weeks.iter().enumerate().map(|(place, week)| {
        let total = week.blocks.len();
        let blocks = week.blocks.iter().enumerate().rev();
        let blocks = blocks.map(|(height, block)| {
            let selector = format!("blok W{} {}", week.number, block.label);
            let shown = div()
                .id(("block", height))
                .debug_selector(|| selector)
                .w_full()
                .h(px(BLOCK))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(3.))
                .bg(block_colour(block))
                .text_size(px(10.))
                .font_weight(FontWeight::SEMIBOLD)
                .when(block.kind != BlockKind::Achieved, |shown| {
                    shown.text_color(theme::card())
                })
                .child(block.label.clone())
                .tooltip(tooltip([block.details.clone()]));
            readable(shown, student, block.selection.clone(), cx)
        });
        let stack = div()
            .h(px((tallest + 1) as f32 * (BLOCK + 2.)))
            .px(px(2.))
            .pb(px(2.))
            .flex()
            .flex_col()
            .justify_end()
            .gap(px(2.))
            .border_b_1()
            .border_color(theme::text_muted())
            .when(total > 0, |stack| {
                let total = div()
                    .flex()
                    .justify_center()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(total.to_string());
                stack.child(total)
            })
            .children(blocks);
        div()
            .id(("week", place))
            .flex_1()
            .min_w(px(WEEK))
            .child(stack)
    });
    let chart = div()
        .id("weeks")
        .overflow_x_scroll()
        .restrict_scroll_to_axis()
        .flex()
        .flex_col()
        .text_size(px(11.))
        .child(div().flex().children(columns))
        .child(
            div()
                .flex()
                .children(week_labels(weeks).map(|label| label.min_w(px(WEEK)))),
        );
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(chart)
        .child(legend())
        .into_any_element()
}

/// The number and the date below each week.
pub fn week_labels(weeks: &[Week]) -> impl Iterator<Item = Div> {
    let step = weeks.len().saturating_sub(1) / MOST_LABELS + 1;
    weeks.iter().enumerate().map(move |(place, week)| {
        let label = (place % step == 0).then(|| {
            let monday = format!("{}/{}", week.monday.day(), week.monday.month());
            div()
                .flex()
                .flex_col()
                .items_center()
                .child(format!("W{}", week.number))
                .child(div().text_color(theme::text_muted()).child(monday))
        });
        div()
            .flex_1()
            .min_w_0()
            .h(px(42.))
            .pt(px(4.))
            .children(label)
    })
}

fn legend() -> Div {
    let item = |colour: Rgba, label: &'static str| {
        div()
            .flex()
            .items_center()
            .gap(px(5.))
            .child(div().size(px(12.)).rounded(px(3.)).bg(colour))
            .child(label)
    };
    let categories = [Category::Product, Category::Social, Category::Personal];
    let categories =
        categories.map(|category| item(theme::achieved_block(category), category_name(category)));
    div()
        .flex()
        .flex_wrap()
        .gap_x(px(12.))
        .text_size(px(13.))
        .text_color(theme::text_muted())
        .child("behaald:")
        .children(categories)
        .child(item(
            theme::with_colleague_block(),
            "ingediend bij collega (?)",
        ))
        .child(item(theme::with_me_block(), "ingediend bij mij (?)"))
}

/// Spec 032, F4.
fn open_line(place: usize, line: &RequestLine) -> Stateful<Div> {
    let selector = format!("open {}", line.title);
    list_line(place, selector)
        .child(line_title(
            line.title.clone(),
            line.to_me.then_some("aan jou"),
            "",
        ))
        .child(line_skills(line))
        .children(line_dates(line))
}

/// Spec 032, F7.
fn assessed_line(place: usize, request: &AssessedRequest) -> Stateful<Div> {
    let skills = request.skills.iter().enumerate().map(|(place, skill)| {
        let level = match &skill.level {
            Some(level) => level_given(level.clone()),
            None => muted("zonder niveau").text_size(px(12.)),
        };
        let not_counted = (!skill.counts).then(|| {
            muted("telt niet mee")
                .text_size(px(12.))
                .debug_selector(|| "telt niet mee".into())
        });
        div()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(skill_code(place, &skill.skill))
            .child(level)
            .children(not_counted)
    });
    let skills = div()
        .flex_basis(px(220.))
        .flex_grow(1.2)
        .min_w_0()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(10.))
        .gap_y(px(6.))
        .when(request.is_full_assessment, |skills| {
            skills.child(tag("Assessment", theme::assessment()))
        })
        .children(skills);
    let submitted = request.submitted.map(|day| {
        let submitted = format!("ingediend {}", date_text(day));
        div().text_color(theme::text_muted()).child(submitted)
    });
    let dates = div()
        .w(px(170.))
        .flex_none()
        .text_size(px(13.))
        .child(format!("beoordeeld {}", date_text(request.assessed)))
        .children(submitted);
    let selector = format!("beoordeeld {}", request.title);
    let title = line_title(
        request.title.clone(),
        request.is_by_me().then_some("door jou"),
        request.assessors().join(", "),
    );
    list_line(place, selector)
        .child(title)
        .child(skills)
        .child(dates)
}

impl Render for StudentPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content: Vec<AnyElement> = match &self.shown {
            Shown::Loading => Vec::new(),
            Shown::Gone => {
                let gone = "Deze student bestaat niet (meer).";
                let shown = card().p(px(24.)).debug_selector(|| gone.into());
                vec![shown.child(gone).into_any_element()]
            }
            Shown::There(student, evidence) => {
                let open = open_requests(&student.row);
                let open = open.iter().enumerate();
                let open =
                    open.map(|(place, line)| opens(open_line(place, line), line.request_id, cx));
                let open = open.collect();
                let open = list_card(
                    "Openstaande evaluaties",
                    open,
                    "Er staan geen evaluaties open.",
                );
                let assessed = student.assessed.iter().enumerate();
                let assessed = assessed.map(|(place, request)| {
                    let shown = assessed_line(place, request);
                    opens(shown, Some(request.request_id), cx)
                });
                let assessed = list_card(
                    "Beoordeelde evaluaties",
                    assessed.collect(),
                    "Nog geen beoordeelde evaluaties in deze semesterperiode.",
                );
                vec![
                    self.progress(student, evidence, cx).into_any_element(),
                    div().id("open").child(open).into_any_element(),
                    div().id("assessed").child(assessed).into_any_element(),
                ]
            }
        };
        div()
            .id("student-page")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(32.))
            .py(px(24.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .children(self.problem.clone().map(problem_line))
            .children(content)
    }
}
