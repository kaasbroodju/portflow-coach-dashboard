//! Shows a pdf, with its pages below each other (spec 038).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{App, Axis, Context, Div, RenderImage, ScrollHandle, Task, Window, div, img, px};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};
use image::{Frame, RgbaImage};

use crate::{Scrollbar, scrolls_first, theme};

/// A page that is much longer than wide would take too much memory.
const HIGHEST: f32 = 8000.;
/// So many pages before and after the ones in sight are ready.
const NEAR: usize = 1;
const PART_OF_WINDOW: f32 = 0.7;

pub struct Pdf(hayro::hayro_syntax::Pdf);

impl Pdf {
    /// None when it cannot be read. A pdf comes from someone else, so an error in the library
    /// must not stop the dashboard.
    pub fn open(path: &Path) -> Option<Self> {
        let bytes = std::fs::read(path).ok()?;
        let pdf = catch_unwind(move || hayro::hayro_syntax::Pdf::new(bytes).ok());
        let pdf = Self(pdf.ok()??);
        (pdf.pages() > 0).then_some(pdf)
    }

    pub fn pages(&self) -> usize {
        self.0.pages().len()
    }

    /// The width and the height of each page.
    fn sizes(&self) -> Vec<(f32, f32)> {
        let pages = self.0.pages().iter();
        pages.map(|page| page.render_dimensions()).collect()
    }

    /// The page as an image of so many pixels wide.
    pub fn draw(&self, page: usize, width: f32) -> Option<Arc<RenderImage>> {
        catch_unwind(AssertUnwindSafe(|| {
            let pages = self.0.pages();
            let page = pages.get(page)?;
            let (own_width, own_height) = page.render_dimensions();
            let scale = (width / own_width).min(HIGHEST / own_height);
            let size = PixmapSettings {
                x_scale: scale,
                y_scale: scale,
                bg_color: WHITE,
            };
            let drawn = render(
                page,
                &RenderCache::new(),
                &InterpreterSettings::default(),
                &RenderSettings::default(),
                &size,
            );
            let (width, height) = (drawn.width(), drawn.height());
            let mut pixels = drawn.data_as_u8_slice().to_vec();
            // GPUI has blue first.
            for pixel in pixels.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
            let image = RgbaImage::from_raw(width.into(), height.into(), pixels)?;
            Some(Arc::new(RenderImage::new(vec![Frame::new(image)])))
        }))
        .ok()?
    }
}

/// An image as wide as there is room for, but not larger than it is.
pub fn picture(image: &Arc<RenderImage>) -> Div {
    let size = image.size(0);
    let (width, height) = (size.width.0 as f32, size.height.0 as f32);
    div()
        .w_full()
        .max_w(px(width))
        .aspect_ratio(width / height)
        .child(img(image.clone()).size_full())
}

/// A page of the pdf in the window.
struct Sheet {
    /// Its width and height in the pdf.
    size: (f32, f32),
    image: Option<Arc<RenderImage>>,
    has_failed: bool,
}

/// All pages below each other. Only the ones near the page in sight are drawn, because an image
/// takes much memory.
pub struct PdfView {
    pdf: Arc<Pdf>,
    /// Of a page, in pixels of the screen.
    width: f32,
    /// It takes all the room there is, instead of a part of the window.
    fills: bool,
    sheets: Vec<Sheet>,
    drawing: Option<Task<()>>,
    scroll: ScrollHandle,
}

impl PdfView {
    pub fn new(pdf: Arc<Pdf>, width: f32, cx: &mut Context<Self>) -> Self {
        cx.on_release(|this, cx| {
            for sheet in &mut this.sheets {
                sheet.forget(cx);
            }
        })
        .detach();
        let sheets = pdf.sizes().into_iter().map(|size| Sheet {
            size,
            image: None,
            has_failed: false,
        });
        Self {
            width,
            fills: false,
            sheets: sheets.collect(),
            drawing: None,
            scroll: ScrollHandle::new(),
            pdf,
        }
    }

    /// Over the whole place, and it starts at this page.
    pub fn filling_from(mut self, page: usize) -> Self {
        self.fills = true;
        self.scroll.scroll_to_top_of_item(page);
        self
    }

    /// The page in sight.
    pub fn page(&self) -> usize {
        self.scroll.top_item()
    }

    pub fn pdf(&self) -> &Arc<Pdf> {
        &self.pdf
    }

    /// Draws the next page that is needed, one at a time, and forgets the ones far away.
    fn draw_near_pages(&mut self, cx: &mut Context<Self>) {
        let (first, last) = (self.scroll.top_item(), self.scroll.bottom_item());
        let near = first.saturating_sub(NEAR)..=last + NEAR;
        for (place, sheet) in self.sheets.iter_mut().enumerate() {
            if !near.contains(&place) {
                sheet.forget(cx);
            }
        }
        if self.drawing.is_some() {
            return;
        }
        // What is in sight goes first.
        let places = (first..=last).chain(near);
        let mut places = places.filter(|place| {
            let sheet = self.sheets.get(*place);
            sheet.is_some_and(|sheet| sheet.image.is_none() && !sheet.has_failed)
        });
        let Some(place) = places.next() else {
            return;
        };
        let (pdf, width) = (self.pdf.clone(), self.width);
        let drawing = cx.background_spawn(async move { pdf.draw(place, width) });
        self.drawing = Some(cx.spawn(async move |this, cx| {
            let image = drawing.await;
            let _ = this.update(cx, |this, cx| {
                this.drawing = None;
                let sheet = &mut this.sheets[place];
                sheet.has_failed = image.is_none();
                sheet.image = image;
                cx.notify();
            });
        }));
    }
}

impl Sheet {
    /// Otherwise the image would stay in the memory of the graphics card.
    fn forget(&mut self, cx: &mut App) {
        if let Some(image) = self.image.take() {
            cx.drop_image(image, None);
        }
    }

    /// It has its size before it is drawn, so that nothing moves.
    fn show(&self, width: f32) -> Div {
        let (own_width, own_height) = self.size;
        let sheet = div()
            .flex_none()
            .w_full()
            .max_w(px(width))
            .aspect_ratio(own_width / own_height)
            .border_1()
            .border_color(theme::border());
        match &self.image {
            Some(image) => sheet.child(img(image.clone()).size_full()),
            None => {
                let text = if self.has_failed {
                    "Deze pagina kan niet worden getoond."
                } else {
                    "Pagina laden…"
                };
                let text = div().text_color(theme::text_muted()).child(text);
                sheet.p(px(16.)).child(text)
            }
        }
    }
}

impl Render for PdfView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.draw_near_pages(cx);
        let count = self.sheets.len();
        let number = (count > 1).then(|| {
            let text = format!("Pagina {} van {count}", self.page() + 1);
            let selector = text.clone();
            div()
                .debug_selector(|| selector)
                .flex_none()
                .text_size(px(13.))
                .text_color(theme::text_muted())
                .child(text)
        });
        let sheets = self.sheets.iter().map(|sheet| sheet.show(self.width));
        let sheets = div()
            .id("sheets")
            .debug_selector(|| "pdf".into())
            .w_full()
            .pr(px(14.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(10.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .map(|sheets| {
                if self.fills {
                    sheets.h_full()
                } else {
                    sheets.max_h(window.viewport_size().height * PART_OF_WINDOW)
                }
            })
            .children(sheets);
        let scroll = self.scroll.clone();
        let place = scrolls_first(div().id("pdf"), scroll.clone())
            .relative()
            .w_full()
            .when(self.fills, |place| place.flex_1().min_h_0())
            .child(sheets)
            .child(Scrollbar::new("pdf-scrollbar", scroll, Axis::Vertical));
        div()
            .w_full()
            .when(self.fills, Styled::h_full)
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(number)
            .child(place)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One page of 100 by 200 points, of which the top half is red.
    const RED: &str = "%PDF-1.4
1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj
2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj
3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 100 200]/Contents 4 0 R>>endobj
4 0 obj<</Length 30>>stream
1 0 0 rg 0 100 100 100 re f   
endstream endobj
trailer<</Root 1 0 R>>";

    #[test]
    fn draws_a_page_with_the_right_colours() {
        let folder = std::env::temp_dir().join(format!("pcd-pdf-{}", std::process::id()));
        std::fs::write(&folder, RED).unwrap();
        let pdf = Pdf::open(&folder);
        std::fs::write(&folder, "geen pdf").unwrap();
        let broken = Pdf::open(&folder);
        std::fs::remove_file(&folder).unwrap();
        assert!(broken.is_none());

        let pdf = pdf.unwrap();
        assert_eq!(pdf.pages(), 1);
        let image = pdf.draw(0, 50.).unwrap();
        let size = image.size(0);
        assert_eq!((size.width.0, size.height.0), (50, 100));
        let pixels = image.as_bytes(0).unwrap();
        let pixel = |row: usize| &pixels[(row * 50 + 25) * 4..][..4];
        assert_eq!(pixel(10), [0, 0, 255, 255], "blue first");
        assert_eq!(pixel(90), [255; 4]);
        assert!(pdf.draw(1, 50.).is_none());
    }

    /// So many pages of 100 by 200 points.
    fn pages(count: usize) -> Pdf {
        let kids: String = (0..count)
            .map(|page| format!("{} 0 R ", page + 3))
            .collect();
        let mut text = format!(
            "%PDF-1.4
1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj
2 0 obj<</Type/Pages/Kids[{kids}]/Count {count}>>endobj
"
        );
        for page in 0..count {
            text += &format!(
                "{} 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 100 200]>>endobj\n",
                page + 3
            );
        }
        text += "trailer<</Root 1 0 R>>";
        Pdf(hayro::hayro_syntax::Pdf::new(text.into_bytes()).unwrap())
    }

    #[gpui::test]
    fn scrolls_through_the_pages(cx: &mut gpui::TestAppContext) {
        let pdf = Arc::new(pages(12));
        assert_eq!(pdf.pages(), 12);
        let (view, cx) = cx.add_window_view(|_, cx| PdfView::new(pdf, 100., cx));
        cx.simulate_resize(gpui::size(px(300.), px(400.)));
        cx.run_until_parked();
        let drawn = |cx: &mut gpui::VisualTestContext| -> Vec<usize> {
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
            view.read_with(cx, |view, _| {
                let sheets = view.sheets.iter().enumerate();
                let sheets = sheets.filter(|(_, sheet)| sheet.image.is_some());
                sheets.map(|(place, _)| place).collect()
            })
        };
        // 280 of the window: one page and a half, and the one after that.
        assert_eq!(drawn(cx), [0, 1, 2]);
        assert!(cx.debug_bounds("Pagina 1 van 12").is_some());
        let wheel = |cx: &mut gpui::VisualTestContext, lines: f32| {
            let position = cx.debug_bounds("pdf").unwrap().center();
            cx.simulate_event(gpui::ScrollEvent {
                position,
                delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(lines))),
                ..Default::default()
            });
            cx.run_until_parked();
        };
        wheel(cx, -1060.);
        assert_eq!(drawn(cx), [4, 5, 6, 7], "the others are forgotten");
        assert!(cx.debug_bounds("Pagina 6 van 12").is_some());
        wheel(cx, 1060.);
        assert_eq!(drawn(cx), [0, 1, 2]);
    }

    struct Page(Arc<RenderImage>);

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let shown = picture(&self.0).debug_selector(|| "picture".into());
            div().w(px(300.)).flex().flex_col().child(shown)
        }
    }

    #[gpui::test]
    fn a_picture_keeps_its_shape(cx: &mut gpui::TestAppContext) {
        for (width, shown) in [(600, (300., 600.)), (100, (100., 200.))] {
            let image = RgbaImage::new(width, width * 2);
            let image = Arc::new(RenderImage::new(vec![Frame::new(image)]));
            let (_, cx) = cx.add_window_view(|_, _| Page(image));
            cx.run_until_parked();
            let size = cx.debug_bounds("picture").unwrap().size;
            assert_eq!((size.width, size.height), (px(shown.0), px(shown.1)));
        }
    }
}
