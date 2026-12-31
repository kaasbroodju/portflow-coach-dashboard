//! Where each character of a text is, once the text is broken into rows.

use std::ops::Range;
use std::sync::Arc;

use gpui::{Bounds, LineLayout, Pixels, Point, SharedString, WrappedLine, point, px, size};
use unicode_segmentation::UnicodeSegmentation;

/// What is on the screen from left to right. The places are in the whole text.
struct Row {
    range: Range<usize>,
    /// The last place for the cursor; what comes after it is on the next row.
    last: usize,
    /// Without the breaks that are only there because the field is not wider.
    line: Arc<LineLayout>,
    line_start: usize,
    /// Where this row starts in the line.
    left: Pixels,
}

pub(super) struct Rows {
    pub text: SharedString,
    pub line_height: Pixels,
    rows: Vec<Row>,
}

impl Rows {
    pub fn new(text: SharedString, lines: &[WrappedLine], line_height: Pixels) -> Self {
        let mut rows = Vec::new();
        let mut line_start = 0;
        for line in lines {
            let layout = &line.unwrapped_layout;
            let breaks = line.wrap_boundaries.iter().map(|place| {
                let glyph = &layout.runs[place.run_ix].glyphs[place.glyph_ix];
                (glyph.index, glyph.position.x)
            });
            let mut starts: Vec<_> = [(0, px(0.))].into_iter().chain(breaks).collect();
            starts.push((line.len(), layout.width));
            for (place, pair) in starts.windows(2).enumerate() {
                let range = line_start + pair[0].0..line_start + pair[1].0;
                let is_broken = place + 2 < starts.len();
                let end = text.get(range.clone()).unwrap_or_default();
                let last = end.graphemes(true).next_back().map_or(0, str::len);
                rows.push(Row {
                    last: range.end - if is_broken { last } else { 0 },
                    range,
                    line: layout.clone(),
                    line_start,
                    left: pair[0].1,
                });
            }
            line_start += line.len() + 1;
        }
        Self {
            text,
            line_height,
            rows,
        }
    }

    fn row_of(&self, index: usize) -> usize {
        let rows = self.rows.partition_point(|row| row.range.start <= index);
        rows.saturating_sub(1)
    }

    /// The top left corner of the character.
    pub fn position(&self, index: usize) -> Point<Pixels> {
        let place = self.row_of(index);
        let Some(row) = self.rows.get(place) else {
            return Point::default();
        };
        let x = row.line.x_for_index(index - row.line_start) - row.left;
        point(x, self.line_height * place as f32)
    }

    /// The nearest place for the cursor.
    pub fn index(&self, position: Point<Pixels>) -> usize {
        if position.y < px(0.) {
            return 0;
        }
        let Some(row) = self.rows.get((position.y / self.line_height) as usize) else {
            return self.text.len();
        };
        let index = row
            .line
            .closest_index_for_x(position.x.max(px(0.)) + row.left);
        (row.line_start + index).clamp(row.range.start, row.last)
    }

    /// The first and the last place on the row of this one.
    pub fn row_ends(&self, index: usize) -> (usize, usize) {
        let row = self.rows.get(self.row_of(index));
        row.map_or((0, 0), |row| (row.range.start, row.last))
    }

    pub fn width(&self) -> Pixels {
        let widths = self.rows.iter().map(|row| row.line.width);
        widths.fold(px(0.), Pixels::max)
    }

    pub fn height(&self) -> Pixels {
        self.line_height * self.rows.len() as f32
    }

    /// What to colour for this part of the text, in a field of this width.
    pub fn areas(&self, range: &Range<usize>, width: Pixels) -> Vec<Bounds<Pixels>> {
        let (start, end) = (self.position(range.start), self.position(range.end));
        let mut areas = Vec::new();
        for place in self.row_of(range.start)..=self.row_of(range.end) {
            let top = self.line_height * place as f32;
            let left = if top == start.y { start.x } else { px(0.) };
            let right = if top == end.y { end.x } else { width };
            if right > left {
                areas.push(Bounds::new(
                    point(left, top),
                    size(right - left, self.line_height),
                ));
            }
        }
        areas
    }
}
