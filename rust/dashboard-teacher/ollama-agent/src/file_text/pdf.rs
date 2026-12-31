//! A pdf has letters at places, and no words or lines. Those follow from the distances.

use hayro::hayro_interpret::font::GlyphRun;
use hayro::hayro_interpret::hayro_cmap::BfString;
use hayro::hayro_interpret::{
    BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps,
    InterpreterCache, InterpreterSettings, SoftMask, interpret_page,
};
use hayro::hayro_syntax::Pdf;
use hayro::kurbo::{Affine, BezPath, Point, Rect};

pub fn text(file: Vec<u8>) -> Option<String> {
    let pdf = Pdf::new(file).ok()?;
    let cache = InterpreterCache::new();
    let pages = pdf.pages().iter().map(|page| {
        let anywhere = Rect::new(0., 0., 1., 1.);
        let settings = InterpreterSettings::default();
        let mut context = Context::new(Affine::IDENTITY, anywhere, &cache, pdf.xref(), settings);
        let mut letters = Letters::default();
        interpret_page(page, &mut context, &mut letters);
        letters.text
    });
    Some(pages.collect::<Vec<_>>().join("\n\n"))
}

#[derive(Default)]
struct Letters {
    text: String,
    /// Where the last letter starts, and where it ends.
    last: Option<(Point, Point)>,
}

impl Letters {
    fn add(&mut self, letter: &str, place: Affine, width: f64) {
        // A letter is a thousand high.
        let start = place * Point::ZERO;
        let end = place * Point::new(width, 0.);
        let right = place * Point::new(1000., 0.) - start;
        let height = (place * Point::new(0., 1000.) - start).hypot();
        if let Some((last_start, last_end)) = self.last
            && height > 0.
            && right.hypot() > 0.
        {
            if last_start.distance(start) < height * 0.01 && self.text.ends_with(letter) {
                // Drawn twice, to make it bold or to give it an edge.
                return;
            }
            let moved = start - last_end;
            let along = moved.dot(right) / right.hypot() / height;
            let across = moved.cross(right).abs() / right.hypot() / height;
            if across > 0.5 || along < -1. {
                self.text.push('\n');
            } else if along > 0.15 && !self.text.ends_with(' ') {
                self.text.push(' ');
            }
        }
        self.text += letter;
        self.last = Some((start, end));
    }
}

impl Device<'_> for Letters {
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, '_>, props: DrawProps<'_>, _: &DrawMode) {
        use hayro::hayro_interpret::font::Glyph;

        for glyph in run.glyphs() {
            let width = match &**glyph {
                Glyph::Outline(glyph) => glyph.advance_width(),
                Glyph::Type3(glyph) => glyph.advance_width(),
            };
            let letter = match glyph.as_unicode() {
                Some(BfString::Char(letter)) => letter.to_string(),
                Some(BfString::String(letters)) => letters,
                None => continue,
            };
            let place = props.transform * glyph.transform();
            self.add(&letter, place, width.unwrap_or(500.).into());
        }
    }

    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'_>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(
        &mut self,
        _: f32,
        _: Option<SoftMask<'_>>,
        _: BlendMode,
        _: bool,
        _: bool,
    ) {
    }
    fn draw_image(&mut self, _: Image<'_, '_>, _: ImageDrawProps<'_>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}
