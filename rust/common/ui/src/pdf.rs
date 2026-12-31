//! Shows a pdf, one page at a time (spec 038).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{Context, Div, RenderImage, Stateful, Task, Window, div, img, px};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};
use image::{Frame, RgbaImage};

use crate::{Emphasis, button, theme};

/// A page that is much longer than wide would take too much memory.
const HIGHEST: f32 = 8000.;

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

pub struct PdfView {
    pdf: Arc<Pdf>,
    page: usize,
    /// In pixels of the screen.
    width: f32,
    image: Option<Arc<RenderImage>>,
    has_failed: bool,
    drawing: Option<Task<()>>,
}

impl PdfView {
    pub fn new(pdf: Arc<Pdf>, width: f32, cx: &mut Context<Self>) -> Self {
        cx.on_release(|this, cx| {
            if let Some(image) = this.image.take() {
                cx.drop_image(image, None);
            }
        })
        .detach();
        let mut view = Self {
            pdf,
            page: 0,
            width,
            image: None,
            has_failed: false,
            drawing: None,
        };
        view.turn_to(0, cx);
        view
    }

    pub fn turn_to(&mut self, page: usize, cx: &mut Context<Self>) {
        self.page = page;
        let (pdf, width) = (self.pdf.clone(), self.width);
        let drawing = cx.background_spawn(async move { pdf.draw(page, width) });
        self.drawing = Some(cx.spawn(async move |this, cx| {
            let image = drawing.await;
            let _ = this.update(cx, |this, cx| {
                this.has_failed = image.is_none();
                // The old image would stay in the memory of the graphics card.
                if let Some(old) = std::mem::replace(&mut this.image, image) {
                    cx.drop_image(old, None);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub fn page(&self) -> usize {
        self.page
    }

    pub fn pdf(&self) -> &Arc<Pdf> {
        &self.pdf
    }

    /// Nothing for a pdf of one page.
    fn turner(&self, cx: &mut Context<Self>) -> Option<Div> {
        let (page, pages) = (self.page, self.pdf.pages());
        let arrow = |label: &'static str,
                     to: Option<usize>,
                     cx: &mut Context<Self>|
         -> Stateful<Div> {
            let arrow = button(label, Emphasis::Plain);
            match to {
                Some(to) => arrow.on_click(cx.listener(move |this, _, _, cx| this.turn_to(to, cx))),
                None => arrow.opacity(0.4),
            }
        };
        let next = Some(page + 1).filter(|next| *next < pages);
        let turner = div()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .text_size(px(13.))
            .text_color(theme::text_muted())
            .child(arrow("‹", page.checked_sub(1), cx))
            .child(format!("Pagina {} van {pages}", page + 1))
            .child(arrow("›", next, cx));
        (pages > 1).then_some(turner)
    }
}

impl Render for PdfView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let turner = self.turner(cx);
        let page = match &self.image {
            Some(image) => picture(image).into_any_element(),
            None if self.has_failed => div()
                .child("Deze pagina kan niet worden getoond.")
                .into_any_element(),
            None => div().child("Pagina laden…").into_any_element(),
        };
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(turner)
            .child(page)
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
