//! Evidence to read: the text or the files, and everything that was said about it
//! (specs 035 F4, 036, 038, 043 F2).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use domain::{
    EvaluationStore, EvidenceDetail, EvidenceFile, EvidenceKind, EvidenceTalks, FileDisplay, LEF,
    ShownNames, StudentEvidence, Talk, TalkMessage,
};
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, ImgResourceLoader, Resource, SharedString,
    Stateful, Task, Window, div, px,
};
use jiff::tz::TimeZone;
use sync::EvidenceReader;
use ui::{Emphasis, Pdf, PdfView, button, picture, rich_text, theme, tooltip};

use crate::evaluation_parts::{bubble, skill_code};
use crate::parts::{muted, problem_line};

/// Sharp enough in the panel on a screen with small pixels.
const PANEL_PIXELS: f32 = 1000.;
const LARGE_PIXELS: f32 = 1900.;

/// What the views of evidence work with.
#[derive(Clone)]
pub struct EvidenceParts {
    pub store: Arc<dyn EvaluationStore>,
    pub reader: EvidenceReader,
    pub names: Arc<dyn ShownNames>,
    pub large: Entity<LargeFile>,
}

/// Which evidence to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Chosen {
    /// With everything that was said about it.
    Evidence(Vec<i64>),
    /// Only these feedback requests and remarks.
    Talks(Vec<i64>),
}

impl Chosen {
    fn read(&self, evidence: &StudentEvidence) -> Vec<EvidenceTalks> {
        let zone = TimeZone::system();
        match self {
            Self::Evidence(ids) => evidence.read(ids, &zone),
            Self::Talks(ids) => evidence.read_talks(ids, &zone),
        }
    }
}

enum Detail {
    /// A link has nothing to add.
    None,
    Loading,
    Problem(SharedString),
    There(EvidenceDetail, Vec<Entity<FileView>>),
}

struct Item {
    talks: EvidenceTalks,
    detail: Detail,
}

/// Evidence that a feedback request is about, or that a text in it names (spec 080, F5, F11).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RequestEvidence {
    /// None when the student is not in the dashboard: then only the portfolio is known.
    pub student: Option<i64>,
    pub portfolio: i64,
    pub evidence: i64,
}

#[derive(Clone, Copy)]
enum Owner {
    Student(i64),
    Portfolio(i64),
}

pub struct EvidenceView {
    parts: EvidenceParts,
    owner: Owner,
    /// Also what was said about it.
    has_talks: bool,
    items: Vec<Item>,
    problem: Option<SharedString>,
    tasks: Vec<Task<()>>,
}

impl EvidenceView {
    pub fn new(parts: EvidenceParts, student: i64, chosen: Chosen, cx: &mut Context<Self>) -> Self {
        let mut view = Self {
            parts,
            owner: Owner::Student(student),
            has_talks: true,
            items: Vec::new(),
            problem: None,
            tasks: Vec::new(),
        };
        match view.parts.store.evidence(student) {
            Ok(evidence) => {
                let read = chosen.read(&evidence).into_iter();
                let items = read.map(|talks| Item {
                    detail: match talks.kind {
                        Some(EvidenceKind::Link | EvidenceKind::Other) => Detail::None,
                        Some(EvidenceKind::Text | EvidenceKind::File) | None => Detail::Loading,
                    },
                    talks,
                });
                view.items = items.collect();
                if view.items.is_empty() {
                    let gone = "Deze feedbackvraag of opmerking is niet (meer) gevonden.";
                    view.problem = Some(gone.into());
                }
            }
            Err(error) => {
                let problem = format!("Het bewijsstuk kon niet worden gelezen: {error}");
                view.problem = Some(problem.into());
            }
        }
        for place in 0..view.items.len() {
            if matches!(view.items[place].detail, Detail::Loading) {
                view.load(place, cx);
            }
        }
        view
    }

    /// Only the evidence, without what was said about it.
    pub fn of_request(
        parts: EvidenceParts,
        asked: RequestEvidence,
        cx: &mut Context<Self>,
    ) -> Self {
        let nothing = StudentEvidence::default().read(&[asked.evidence], &TimeZone::system());
        let items = nothing.into_iter().map(|talks| Item {
            talks,
            detail: Detail::Loading,
        });
        let portfolio = Owner::Portfolio(asked.portfolio);
        let mut view = Self {
            parts,
            owner: asked.student.map_or(portfolio, Owner::Student),
            has_talks: false,
            items: items.collect(),
            problem: None,
            tasks: Vec::new(),
        };
        view.load(0, cx);
        view
    }

    fn load(&mut self, place: usize, cx: &mut Context<Self>) {
        let reader = self.parts.reader.clone();
        let (owner, evidence) = (self.owner, self.items[place].talks.evidence_id);
        let names = self.parts.names.clone();
        let loading = cx.background_spawn(async move {
            let mut detail = match owner {
                Owner::Student(student) => reader.detail(student, evidence),
                Owner::Portfolio(portfolio) => reader.detail_in(portfolio, evidence),
            }?;
            // It comes from Portflow, not from the database.
            for text in [&mut detail.name, &mut detail.description, &mut detail.text] {
                *text = names.shown(text);
            }
            for file in &mut detail.files {
                file.name = names.shown(&file.name);
            }
            Ok::<_, String>(detail)
        });
        self.tasks.push(cx.spawn(async move |this, cx| {
            let detail = loading.await;
            let _ = this.update(cx, |this, cx| {
                let detail = match detail {
                    Ok(detail) => {
                        let files = this.files(&detail, cx);
                        Detail::There(detail, files)
                    }
                    Err(problem) => Detail::Problem(problem.into()),
                };
                let item = &mut this.items[place];
                if let Detail::There(detail, _) = &detail
                    && item.talks.kind.is_none()
                {
                    // It was not stored, so this is the first time that its name is known.
                    item.talks.name = detail.name.clone();
                    item.talks.kind = Some(EvidenceKind::of(&detail.kind));
                }
                item.detail = detail;
                cx.notify();
            });
        }));
    }

    /// The dashboard only fetches files of students who are in it.
    fn files(&self, detail: &EvidenceDetail, cx: &mut Context<Self>) -> Vec<Entity<FileView>> {
        let Owner::Student(student) = self.owner else {
            return Vec::new();
        };
        let files = detail.files.iter().map(|file| {
            let parts = self.parts.clone();
            let (portfolio, file) = (detail.portfolio, file.clone());
            cx.new(|cx| FileView::new(parts, student, portfolio, file, cx))
        });
        files.collect()
    }
}

fn head(talks: &EvidenceTalks) -> Div {
    let skills = LEF.iter().filter(|skill| {
        let mut codes = talks.skills.iter();
        codes.any(|code| code == skill.code)
    });
    let skills = skills.enumerate();
    let name = format!("bewijsstuk {}", talks.name);
    div()
        .debug_selector(|| name)
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(talks.name.clone()),
        )
        .children(talks.kind.map(|kind| muted(format!("({})", kind.text()))))
        .children(skills.map(|(place, skill)| skill_code(place, skill)))
}

fn detail(detail: &Detail) -> Div {
    let shown = div().flex().flex_col().gap(px(10.));
    match detail {
        Detail::None => shown,
        Detail::Loading => shown.child(muted("Bewijsstuk ophalen…")),
        Detail::Problem(problem) => {
            let selector = problem.to_string();
            shown.child(muted(problem.clone()).debug_selector(|| selector))
        }
        Detail::There(detail, files) => {
            let blocks = detail.text_blocks();
            let is_text = EvidenceKind::of(&detail.kind) == EvidenceKind::Text;
            let text = is_text.then(|| {
                let title = "Bewijsstuk (tekst)";
                div()
                    .debug_selector(|| title.into())
                    .px(px(12.))
                    .py(px(10.))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(theme::border())
                    .child(muted(title).text_size(px(12.)))
                    .when(blocks.is_empty(), |shown| {
                        shown.child(muted("(geen tekst)"))
                    })
                    .child(rich_text("evidence", &blocks))
                    .children(detail.images_text().map(muted))
            });
            let url = detail.url.clone().map(|url| {
                let address = url.clone();
                div()
                    .id("url")
                    .cursor_pointer()
                    .text_color(theme::primary())
                    .underline()
                    .child(url)
                    .on_click(move |_, _, cx| cx.open_url(&address))
            });
            let names = detail.files.iter().filter(|_| files.is_empty());
            let names = names.map(|file| {
                let selector = format!("alleen de naam {}", file.name);
                let name = format!("{} · te openen in Portflow", file.name);
                muted(name).debug_selector(|| selector)
            });
            shown
                .children(text)
                .children(url)
                .children(names)
                .children(files.iter().cloned())
        }
    }
}

fn message(id: (&'static str, usize), message: &TalkMessage, what: &str) -> Stateful<Div> {
    let mut about = message.about();
    if !what.is_empty() {
        about += &format!(" · {what}");
    }
    bubble(
        id,
        &message.author,
        about,
        message.version,
        &message.text,
        None,
    )
}

/// A feedback request or a remark, with the replies below it.
fn talk(place: usize, talk: &Talk) -> Stateful<Div> {
    let what = if talk.is_request {
        "feedbackvraag"
    } else {
        "opmerking"
    };
    let replies = talk.replies.iter().enumerate();
    let replies = replies.map(|(place, reply)| {
        message(("reply", place), reply, "")
            .ml(px(22.))
            .border_1()
            .border_color(theme::border())
    });
    let nothing = talk.is_request && talk.replies.is_empty();
    div()
        .id(("talk", place))
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(message(("message", 0), &talk.message, what).bg(theme::page()))
        .children(replies)
        .when(nothing, |shown| {
            let nothing = "Nog geen reacties.";
            shown.child(muted(nothing).pl(px(22.)).debug_selector(|| nothing.into()))
        })
}

impl Render for EvidenceView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let items = self.items.iter().enumerate().map(|(place, item)| {
            let talks = &item.talks;
            let requests = talks.requests.iter().enumerate();
            let remarks = talks.remarks.iter().enumerate();
            let remarks = (!talks.remarks.is_empty()).then(|| {
                let title = "Opmerkingen";
                div()
                    .id("remarks")
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .debug_selector(|| title.into())
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .children(remarks.map(|(place, remark)| talk(place, remark)))
            });
            let nothing = (self.has_talks && talks.is_empty()).then(|| {
                let nothing = "Nog geen feedback bij dit bewijsstuk.";
                muted(nothing).debug_selector(|| nothing.into())
            });
            div()
                .id(("evidence", place))
                .flex()
                .flex_col()
                .gap(px(12.))
                .when(place > 0, |shown| {
                    shown.pt(px(18.)).border_t_1().border_color(theme::border())
                })
                .child(head(talks))
                .child(detail(&item.detail))
                .children(requests.map(|(place, request)| talk(place, request)))
                .children(remarks)
                .children(nothing)
        });
        div()
            .flex()
            .flex_col()
            .gap(px(22.))
            .children(self.problem.clone().map(problem_line))
            .children(items)
    }
}

enum FileState {
    /// A video is only fetched when the user wants to see it: it can be large.
    Waiting,
    Loading,
    Problem(SharedString),
    Image(PathBuf),
    Pdf(Entity<PdfView>),
}

/// A file with its buttons (spec 038, F1-F6).
pub struct FileView {
    parts: EvidenceParts,
    student: i64,
    portfolio: i64,
    file: EvidenceFile,
    display: FileDisplay,
    state: FileState,
    problem: Option<SharedString>,
    task: Option<Task<()>>,
}

/// A file that was fetched, ready to show.
enum Ready {
    Path(PathBuf),
    Pdf(Pdf),
}

impl FileView {
    fn new(
        parts: EvidenceParts,
        student: i64,
        portfolio: i64,
        file: EvidenceFile,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.on_release(|this, cx| {
            if let FileState::Image(path) = &this.state {
                cx.remove_asset::<ImgResourceLoader>(&Resource::Path(path.as_path().into()));
            }
        })
        .detach();
        let mut view = Self {
            parts,
            student,
            portfolio,
            display: FileDisplay::of(&file.mime),
            file,
            state: FileState::Waiting,
            problem: None,
            task: None,
        };
        match view.display {
            FileDisplay::Pdf | FileDisplay::Image => view.load(cx),
            FileDisplay::Video => {}
            FileDisplay::None => {
                let problem = "Dit bestand kan niet in het dashboard worden getoond.";
                view.state = FileState::Problem(problem.into());
            }
        }
        view
    }

    /// A video opens in the program of the computer when it is there.
    fn load(&mut self, cx: &mut Context<Self>) {
        self.state = FileState::Loading;
        let reader = self.parts.reader.clone();
        let (student, portfolio, file) = (self.student, self.portfolio, self.file.id);
        let loading = cx.background_spawn(async move {
            let path = reader.shown_file(student, portfolio, file)?;
            if path.extension().is_none_or(|kind| kind != "pdf") {
                return Ok(Ready::Path(path));
            }
            let pdf = Pdf::open(&path).map(Ready::Pdf);
            pdf.ok_or_else(|| "Deze pdf kan niet worden getoond; download het bestand.".to_string())
        });
        self.task = Some(cx.spawn(async move |this, cx| {
            let loaded = loading.await;
            let _ = this.update(cx, |this, cx| {
                this.state = match loaded {
                    Ok(Ready::Pdf(pdf)) => {
                        let view = cx.new(|cx| PdfView::new(Arc::new(pdf), PANEL_PIXELS, cx));
                        FileState::Pdf(view)
                    }
                    Ok(Ready::Path(path)) if this.display == FileDisplay::Video => {
                        cx.open_with_system(&path);
                        FileState::Waiting
                    }
                    Ok(Ready::Path(path)) => FileState::Image(path),
                    Err(problem) => FileState::Problem(problem.into()),
                };
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// The original opens in the browser, which saves it.
    fn download(&mut self, cx: &mut Context<Self>) {
        let reader = self.parts.reader.clone();
        let (student, portfolio, file) = (self.student, self.portfolio, self.file.id);
        let loading = cx.background_spawn(async move { reader.original(student, portfolio, file) });
        cx.spawn(async move |this, cx| {
            let link = loading.await;
            let _ = this.update(cx, |this, cx| {
                this.problem = link.as_ref().err().map(|problem| problem.clone().into());
                if let Ok(link) = link {
                    cx.open_url(&link);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn enlarge(&self, cx: &mut Context<Self>) {
        let name = self.file.name.clone();
        let content = match &self.state {
            FileState::Image(path) => Large::Image(path.clone()),
            FileState::Pdf(view) => {
                let (pdf, page) = (view.read(cx).pdf().clone(), view.read(cx).page());
                let view = cx.new(|cx| {
                    let mut view = PdfView::new(pdf, LARGE_PIXELS, cx);
                    view.turn_to(page, cx);
                    view
                });
                Large::Pdf(view)
            }
            _ => return,
        };
        self.parts.large.update(cx, |large, cx| {
            large.shown = Some((name.into(), content));
            cx.notify();
        });
    }
}

impl Render for FileView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_large = matches!(self.state, FileState::Image(_) | FileState::Pdf(_));
        let enlarge = is_large.then(|| {
            button("Groot bekijken", Emphasis::Plain)
                .on_click(cx.listener(|this, _, _, cx| this.enlarge(cx)))
        });
        let play = matches!(self.state, FileState::Waiting).then(|| {
            button("Afspelen", Emphasis::Plain)
                .tooltip(tooltip([
                    "De video opent in het programma van je computer.",
                ]))
                .on_click(cx.listener(|this, _, _, cx| this.load(cx)))
        });
        let download = button("Downloaden", Emphasis::Plain)
            .on_click(cx.listener(|this, _, _, cx| this.download(cx)));
        let name = format!("bestand {}", self.file.name);
        let head = div()
            .debug_selector(|| name)
            .px(px(12.))
            .py(px(8.))
            .flex()
            .items_center()
            .gap(px(8.))
            .bg(theme::page())
            .child(
                div()
                    .id("name")
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(13.))
                    .child(self.file.name.clone())
                    .tooltip(tooltip([self.file.name.clone()])),
            )
            .children(enlarge)
            .children(play)
            .child(download);
        let content = match &self.state {
            FileState::Waiting => None,
            FileState::Loading => Some(muted("Bestand ophalen…").into_any_element()),
            FileState::Problem(problem) => {
                let selector = problem.to_string();
                let problem = muted(problem.clone()).debug_selector(|| selector);
                Some(problem.into_any_element())
            }
            FileState::Image(path) => Some(image_file(path, window, cx)),
            FileState::Pdf(view) => Some(view.clone().into_any_element()),
        };
        div()
            .flex()
            .flex_col()
            .rounded(px(8.))
            .border_1()
            .border_color(theme::border())
            .overflow_hidden()
            .child(head)
            .children(content.map(|content| div().p(px(12.)).child(content)))
            .children(
                self.problem
                    .clone()
                    .map(|problem| problem_line(problem).p(px(12.))),
            )
    }
}

/// GPUI keeps the image until it is removed.
fn image_file(path: &Path, window: &mut Window, cx: &mut App) -> AnyElement {
    let source = Resource::Path(path.into());
    match window.use_asset::<ImgResourceLoader>(&source, cx) {
        Some(Ok(image)) => picture(&image).into_any_element(),
        Some(Err(_)) => {
            let problem = "Deze afbeelding kan niet worden getoond; download het bestand.";
            muted(problem)
                .debug_selector(|| problem.into())
                .into_any_element()
        }
        None => muted("Bestand ophalen…").into_any_element(),
    }
}

enum Large {
    Image(PathBuf),
    Pdf(Entity<PdfView>),
}

/// A file over almost the whole window (spec 038, F1a).
#[derive(Default)]
pub struct LargeFile {
    shown: Option<(SharedString, Large)>,
}

impl LargeFile {
    /// False when there was nothing to close.
    pub fn close(&mut self, cx: &mut Context<Self>) -> bool {
        cx.notify();
        self.shown.take().is_some()
    }
}

impl Render for LargeFile {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some((name, content)) = &self.shown else {
            return div().into_any_element();
        };
        let content = match content {
            Large::Image(path) => image_file(path, window, cx),
            Large::Pdf(view) => view.clone().into_any_element(),
        };
        let close = button("Sluiten", Emphasis::Plain).on_click(cx.listener(|this, _, _, cx| {
            this.close(cx);
        }));
        let head = div()
            .flex_none()
            .px(px(20.))
            .py(px(12.))
            .flex()
            .items_center()
            .gap(px(12.))
            .border_b_1()
            .border_color(theme::border())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name.clone()),
            )
            .child(close);
        let sheet = div()
            .id("sheet")
            .debug_selector(|| "groot bestand".into())
            .occlude()
            .size_full()
            .flex()
            .flex_col()
            .rounded(px(12.))
            .bg(theme::card())
            .child(head)
            .child(
                div()
                    .id("content")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(16.))
                    .child(content),
            )
            .on_click(|_, _, cx| cx.stop_propagation());
        div()
            .id("large")
            .occlude()
            .absolute()
            .inset_0()
            .p(px(36.))
            .bg(theme::shade())
            .child(sheet)
            .on_click(cx.listener(|this, _, _, cx| {
                this.close(cx);
            }))
            .into_any_element()
    }
}
