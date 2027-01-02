//! A field for text of one or more lines. Based on the `input` example of GPUI (Apache-2.0).

mod rows;

use std::ops::Range;

use gpui::prelude::*;
use gpui::{
    App, Bounds, ClipboardItem, ContentMask, Context, CursorStyle, ElementId, ElementInputHandler,
    Entity, EntityInputHandler, EventEmitter, FocusHandle, Focusable, GlobalElementId, KeyBinding,
    LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point,
    ScrollEvent, SharedString, Style, TextAlign, TextRun, UTF16Selection, UnderlineStyle, Window,
    WrappedLine, actions, div, fill, point, px, relative, size,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::theme;
use rows::Rows;

actions!(
    text_field,
    [
        Backspace,
        Delete,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        Up,
        Down,
        SelectUp,
        SelectDown,
        NewLine,
        Send,
        SelectAll,
        Home,
        End,
        Paste,
        Cut,
        Copy,
        Next,
        Previous,
    ]
);

const CURSOR: Pixels = px(2.);

/// The keys that work in a text field; once per program.
pub(crate) fn bind_keys(cx: &mut App) {
    let field = Some("TextField");
    let lines = Some("TextField && lines");
    let [all, paste, copy, cut] = if cfg!(target_os = "macos") {
        ["cmd-a", "cmd-v", "cmd-c", "cmd-x"]
    } else {
        ["ctrl-a", "ctrl-v", "ctrl-c", "ctrl-x"]
    };
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, field),
        KeyBinding::new("delete", Delete, field),
        KeyBinding::new("left", Left, field),
        KeyBinding::new("right", Right, field),
        KeyBinding::new("shift-left", SelectLeft, field),
        KeyBinding::new("shift-right", SelectRight, field),
        KeyBinding::new("up", Up, lines),
        KeyBinding::new("down", Down, lines),
        KeyBinding::new("shift-up", SelectUp, lines),
        KeyBinding::new("shift-down", SelectDown, lines),
        KeyBinding::new("enter", NewLine, lines),
        KeyBinding::new("shift-enter", NewLine, lines),
        KeyBinding::new("enter", Send, Some("TextField && sends")),
        KeyBinding::new("home", Home, field),
        KeyBinding::new("end", End, field),
        KeyBinding::new(all, SelectAll, field),
        KeyBinding::new(paste, Paste, field),
        KeyBinding::new(copy, Copy, field),
        KeyBinding::new(cut, Cut, field),
        KeyBinding::new("tab", Next, field),
        KeyBinding::new("shift-tab", Previous, field),
    ]);
}

/// Enter was pressed in a field that `sends`.
pub struct Sent;

impl EventEmitter<Sent> for TextField {}

pub struct TextField {
    focus_handle: FocusHandle,
    content: SharedString,
    placeholder: SharedString,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_layout: Option<Rows>,
    last_bounds: Option<Bounds<Pixels>>,
    /// How far the text has moved to the left, or up when there are more lines.
    scroll: Point<Pixels>,
    /// Turning the wheel may move the cursor out of sight, until it is used again.
    shows_cursor: bool,
    /// Where the cursor goes back to on a longer row, when it goes up or down.
    column: Option<Pixels>,
    /// How many rows are in sight. With one, the text has no line breaks.
    rows: usize,
    /// Enter sends the text; Shift+Enter makes a new line.
    sends: bool,
    is_selecting: bool,
    is_compact: bool,
}

impl TextField {
    pub fn new(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle().tab_stop(true),
            content: SharedString::default(),
            placeholder: placeholder.into(),
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            scroll: Point::default(),
            shows_cursor: true,
            column: None,
            rows: 1,
            sends: false,
            is_selecting: false,
            is_compact: false,
        }
    }

    /// Low enough for a line of a table.
    pub fn compact(mut self) -> Self {
        self.is_compact = true;
        self
    }

    /// For a text of more lines.
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows;
        self
    }

    /// Enter gives `Sent`, and Shift+Enter a new line.
    pub fn sends(mut self) -> Self {
        self.sends = true;
        self
    }

    pub fn text(&self) -> &str {
        &self.content
    }

    pub fn set_placeholder(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.placeholder = text.into();
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.set_text("", cx);
    }

    /// With the cursor at the end.
    pub fn set_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.content = self.fitting(text.into());
        self.selected_range = self.content.len()..self.content.len();
        self.selection_reversed = false;
        self.marked_range = None;
        cx.notify();
    }

    fn fitting(&self, text: SharedString) -> SharedString {
        if !text.contains(['\n', '\r']) {
            return text;
        }
        let new_line = if self.rows > 1 { "\n" } else { " " };
        let text = text.replace("\r\n", "\n").replace(['\n', '\r'], new_line);
        text.into()
    }

    pub fn select_everything(&mut self, cx: &mut Context<Self>) {
        self.selected_range = 0..self.content.len();
        self.selection_reversed = false;
        cx.notify();
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.previous_boundary(self.cursor_offset()), window, cx);
        } else {
            self.move_to(self.selected_range.start, window, cx)
        }
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.next_boundary(self.selected_range.end), window, cx);
        } else {
            self.move_to(self.selected_range.end, window, cx)
        }
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_boundary(self.cursor_offset()), window, cx);
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor_offset()), window, cx);
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
        self.select_to(self.content.len(), window, cx)
    }

    /// The start and the end of the row with the cursor.
    fn row_ends(&self) -> (usize, usize) {
        match self.current_rows() {
            Some(rows) if self.rows > 1 => rows.row_ends(self.cursor_offset()),
            _ => (0, self.content.len()),
        }
    }

    fn home(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.row_ends().0, window, cx);
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.row_ends().1, window, cx);
    }

    /// Where the cursor comes a row lower, or higher with -1, and the column to keep.
    fn beside(&self, rows_down: f32) -> Option<(usize, Pixels)> {
        let rows = self.current_rows()?;
        let mut position = rows.position(self.cursor_offset());
        position.x = self.column.unwrap_or(position.x);
        // Halfway the row, so that rounding does not matter.
        position.y += rows.line_height * (rows_down + 0.5);
        Some((rows.index(position), position.x))
    }

    fn go_beside(
        &mut self,
        rows_down: f32,
        selects: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((offset, column)) = self.beside(rows_down) {
            if selects {
                self.select_to(offset, window, cx);
            } else {
                self.move_to(offset, window, cx);
            }
            self.column = Some(column);
        }
    }

    fn up(&mut self, _: &Up, window: &mut Window, cx: &mut Context<Self>) {
        self.go_beside(-1., false, window, cx);
    }

    fn down(&mut self, _: &Down, window: &mut Window, cx: &mut Context<Self>) {
        self.go_beside(1., false, window, cx);
    }

    fn select_up(&mut self, _: &SelectUp, window: &mut Window, cx: &mut Context<Self>) {
        self.go_beside(-1., true, window, cx);
    }

    fn select_down(&mut self, _: &SelectDown, window: &mut Window, cx: &mut Context<Self>) {
        self.go_beside(1., true, window, cx);
    }

    fn new_line(&mut self, _: &NewLine, window: &mut Window, cx: &mut Context<Self>) {
        self.replace_text_in_range(None, "\n", window, cx);
    }

    fn send(&mut self, _: &Send, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(Sent);
    }

    fn on_scroll(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let (Some(rows), Some(bounds)) = (&self.last_layout, self.last_bounds) else {
            return;
        };
        let furthest = (rows.height() - bounds.size.height).max(px(0.));
        let moved = self.scroll.y - event.delta.pixel_delta(rows.line_height).y;
        let moved = moved.clamp(px(0.), furthest);
        // At the end of the text the page moves on.
        if self.rows > 1 && moved != self.scroll.y {
            self.scroll.y = moved;
            self.shows_cursor = false;
            cx.stop_propagation();
            cx.notify();
        }
    }

    /// None when the text has changed since it was drawn.
    fn current_rows(&self) -> Option<&Rows> {
        let rows = self.last_layout.as_ref();
        rows.filter(|rows| rows.text == self.content)
    }

    fn cursor_moved(&mut self) {
        self.shows_cursor = true;
        self.column = None;
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let prev = self.previous_boundary(self.cursor_offset());
            if self.cursor_offset() == prev {
                window.play_system_bell();
                return;
            }
            self.select_to(prev, window, cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let next = self.next_boundary(self.cursor_offset());
            if self.cursor_offset() == next {
                window.play_system_bell();
                return;
            }
            self.select_to(next, window, cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.is_selecting = true;
        window.request_virtual_keyboard();

        if event.modifiers.shift {
            self.select_to(self.index_for_mouse_position(event.position), window, cx);
        } else {
            self.move_to(self.index_for_mouse_position(event.position), window, cx)
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _window: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }

    fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_selecting {
            self.select_to(self.index_for_mouse_position(event.position), window, cx);
        }
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.replace_text_in_range(None, &self.fitting(text.into()), window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }
    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_text_in_range(None, "", window, cx)
        }
    }

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.cursor_moved();
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify()
    }

    fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        if self.content.is_empty() {
            return 0;
        }

        let (Some(bounds), Some(rows)) = (self.last_bounds, self.current_rows()) else {
            return 0;
        };
        rows.index(position - bounds.origin + self.scroll)
    }

    fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>) {
        self.cursor_moved();
        if self.selection_reversed {
            self.selected_range.start = offset
        } else {
            self.selected_range.end = offset
        };
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify()
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;

        for ch in self.content.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }

        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;

        for ch in self.content.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }

        utf16_offset
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .rev()
            .find_map(|(idx, _)| (idx < offset).then_some(idx))
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .find_map(|(idx, _)| (idx > offset).then_some(idx))
            .unwrap_or(self.content.len())
    }
}

impl EntityInputHandler for TextField {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selected_range = self.range_from_utf16(&range_utf16);
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.content.encode_utf16().count())
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.cursor_moved();
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..])
                .into();
        self.selected_range = range.start + new_text.len()..range.start + new_text.len();
        self.selection_reversed = false;
        self.marked_range.take();
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.cursor_moved();
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..])
                .into();
        if !new_text.is_empty() {
            self.marked_range = Some(range.start..range.start + new_text.len());
        } else {
            self.marked_range = None;
        }
        let insertion_start_utf16 = self.offset_to_utf16(range.start);
        let inserted_length_utf16 = new_text.encode_utf16().count();
        self.selected_range = new_selected_range_utf16
            .map(|selected| {
                self.range_from_utf16(
                    &(insertion_start_utf16 + selected.start.min(inserted_length_utf16)
                        ..insertion_start_utf16 + selected.end.min(inserted_length_utf16)),
                )
            })
            .unwrap_or_else(|| range.start + new_text.len()..range.start + new_text.len());
        self.selection_reversed = false;

        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let rows = self.current_rows()?;
        let range = self.range_from_utf16(&range_utf16);
        let origin = bounds.origin - self.scroll;
        let (start, end) = (rows.position(range.start), rows.position(range.end));
        Some(Bounds::from_corners(
            origin + start,
            origin + end + point(px(0.), rows.line_height),
        ))
    }

    fn selection_bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        let range = self.range_from_utf16(&range_utf16);
        let areas = self
            .current_rows()
            .map(|rows| rows.areas(&range, bounds.size.width));
        let mut areas = areas.unwrap_or_default();
        for area in &mut areas {
            area.origin += bounds.origin - self.scroll;
        }
        areas
    }

    fn character_index_for_point(
        &mut self,
        point: gpui::Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        let line_point = self.last_bounds?.localize(&point)?;
        let index = self.current_rows()?.index(line_point + self.scroll);
        Some(self.offset_to_utf16(index))
    }
}

struct TextElement {
    input: Entity<TextField>,
}

struct PrepaintState {
    scroll: Point<Pixels>,
    lines: Vec<WrappedLine>,
    rows: Option<Rows>,
    cursor: Option<PaintQuad>,
    selection: Vec<PaintQuad>,
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        let rows = self.input.read(cx).rows as f32;
        style.size.height = (window.line_height() * rows).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let content = input.content.clone();
        let selected_range = input.selected_range.clone();
        let cursor = input.cursor_offset();
        let style = window.text_style();

        let (display_text, text_color) = if content.is_empty() {
            (input.placeholder.clone(), theme::text_muted().into())
        } else {
            (content, style.color)
        };

        let run = TextRun {
            len: display_text.len(),
            font: style.font(),
            color: text_color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = if let Some(marked_range) = input.marked_range.as_ref() {
            vec![
                TextRun {
                    len: marked_range.start,
                    ..run.clone()
                },
                TextRun {
                    len: marked_range.end - marked_range.start,
                    underline: Some(UnderlineStyle {
                        color: Some(run.color),
                        thickness: px(1.0),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun {
                    len: display_text.len() - marked_range.end,
                    ..run
                },
            ]
            .into_iter()
            .filter(|run| run.len > 0)
            .collect()
        } else {
            vec![run]
        };

        let font_size = style.font_size.to_pixels(window.rem_size());
        let has_lines = input.rows > 1;
        let wrap_width = has_lines.then_some(bounds.size.width - CURSOR);
        let lines = window
            .text_system()
            .shape_text(display_text.clone(), font_size, &runs, wrap_width, None)
            .map(|lines| lines.into_vec())
            .unwrap_or_default();
        let line_height = window.line_height();
        let rows = Rows::new(display_text, &lines, line_height);

        // A text that does not fit moves along with the cursor.
        let cursor_pos = rows.position(cursor);
        let mut scroll = input.scroll;
        if has_lines {
            scroll.x = px(0.);
            if input.shows_cursor {
                scroll.y = scroll
                    .y
                    .min(cursor_pos.y)
                    .max(cursor_pos.y + line_height - bounds.size.height);
            }
            let furthest = (rows.height() - bounds.size.height).max(px(0.));
            scroll.y = scroll.y.clamp(px(0.), furthest);
        } else {
            let furthest = (rows.width() + CURSOR - bounds.size.width).max(px(0.));
            let left = scroll.x.min(cursor_pos.x);
            let left = left.max(cursor_pos.x + CURSOR - bounds.size.width);
            scroll = point(left.clamp(px(0.), furthest), px(0.));
        }
        let origin = bounds.origin - scroll;
        let (selection, cursor) = if selected_range.is_empty() {
            let cursor = Bounds::new(origin + cursor_pos, size(CURSOR, line_height));
            (vec![], Some(fill(cursor, theme::text())))
        } else {
            let areas = rows.areas(&selected_range, bounds.size.width);
            let areas = areas.into_iter().map(|mut area| {
                area.origin += origin;
                fill(area, theme::selection())
            });
            (areas.collect(), None)
        };
        PrepaintState {
            scroll,
            lines,
            rows: Some(rows),
            cursor,
            selection,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        let mask = Some(ContentMask { bounds });
        window.with_content_mask(mask, |window| {
            for selection in prepaint.selection.drain(..) {
                window.paint_quad(selection);
            }
            let mut origin = bounds.origin - prepaint.scroll;
            let height = window.line_height();
            for line in &prepaint.lines {
                let _ = line.paint(origin, height, TextAlign::Left, None, window, cx);
                origin.y += line.size(height).height;
            }
            if focus_handle.is_focused(window)
                && let Some(cursor) = prepaint.cursor.take()
            {
                window.paint_quad(cursor);
            }
        });

        self.input.update(cx, |input, _cx| {
            input.last_layout = prepaint.rows.take();
            input.last_bounds = Some(bounds);
            input.scroll = prepaint.scroll;
        });
    }
}

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .key_context(match (self.rows, self.sends) {
                (1, _) => "TextField",
                (_, false) => "TextField lines",
                (_, true) => "TextField lines sends",
            })
            .track_focus(&self.focus_handle(cx))
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_all))
            .when(self.rows > 1, |field| {
                field
                    .on_action(cx.listener(Self::up))
                    .on_action(cx.listener(Self::down))
                    .on_action(cx.listener(Self::select_up))
                    .on_action(cx.listener(Self::select_down))
                    .on_action(cx.listener(Self::new_line))
                    .on_action(cx.listener(Self::send))
                    .on_scroll(cx.listener(Self::on_scroll))
            })
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_action(cx.listener(|_, _: &Next, window, cx| window.focus_next(cx)))
            .on_action(cx.listener(|_, _: &Previous, window, cx| window.focus_prev(cx)))
            .debug_selector(|| self.placeholder.to_string())
            .w_full()
            .px(px(if self.is_compact { 5. } else { 10. }))
            .py(px(if self.is_compact { 2. } else { 7. }))
            .rounded(px(8.))
            .border_1()
            .border_color(theme::border())
            .when(self.focus_handle.is_focused(window), |field| {
                field.border_color(theme::primary())
            })
            .bg(theme::card())
            .child(TextElement { input: cx.entity() })
    }
}

impl Focusable for TextField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Modifiers, TestAppContext, VisualTestContext};

    use super::*;

    fn open(cx: &mut TestAppContext) -> (Entity<TextField>, &mut VisualTestContext) {
        open_with(1, cx)
    }

    fn open_with(
        rows: usize,
        cx: &mut TestAppContext,
    ) -> (Entity<TextField>, &mut VisualTestContext) {
        cx.update(bind_keys);
        let (field, cx) = cx.add_window_view(|_, cx| TextField::new("Typ hier", cx).rows(rows));
        cx.run_until_parked();
        let place = cx.debug_bounds("Typ hier").unwrap().center();
        cx.simulate_click(place, Modifiers::none());
        (field, cx)
    }

    fn text(field: &Entity<TextField>, cx: &mut VisualTestContext) -> String {
        field.read_with(cx, |field, _| field.text().to_string())
    }

    #[gpui::test]
    fn types_and_deletes_whole_characters(cx: &mut TestAppContext) {
        let (field, cx) = open(cx);
        cx.simulate_input("Zoë 👩‍🎓!");
        cx.simulate_keystrokes("left backspace");
        assert_eq!(text(&field, cx), "Zoë !");
        cx.simulate_keystrokes("home delete");
        assert_eq!(text(&field, cx), "oë !");
    }

    #[gpui::test]
    fn copies_and_pastes_on_one_line(cx: &mut TestAppContext) {
        let (field, cx) = open(cx);
        cx.write_to_clipboard(ClipboardItem::new_string("een\ntwee".into()));
        cx.simulate_keystrokes("secondary-v");
        assert_eq!(text(&field, cx), "een twee");
        cx.simulate_keystrokes("secondary-a secondary-x");
        assert_eq!(text(&field, cx), "");
        cx.simulate_keystrokes("secondary-v secondary-v");
        assert_eq!(text(&field, cx), "een tweeeen twee");
    }

    #[gpui::test]
    fn a_long_text_keeps_the_cursor_in_view(cx: &mut TestAppContext) {
        let (field, cx) = open(cx);
        cx.simulate_input(&"abc.".repeat(500));
        cx.run_until_parked();
        assert!(field.read_with(cx, |field, _| field.scroll.x) > px(0.));
        cx.simulate_keystrokes("home");
        cx.run_until_parked();
        assert_eq!(field.read_with(cx, |field, _| field.scroll.x), px(0.));
    }

    #[gpui::test]
    fn enter_sends_and_shift_enter_makes_a_line(cx: &mut TestAppContext) {
        let (field, cx) = open_with(2, cx);
        field.update(cx, |field, _| field.sends = true);
        cx.run_until_parked();
        cx.simulate_input("een");
        cx.simulate_keystrokes("shift-enter");
        cx.simulate_input("twee");
        cx.simulate_keystrokes("enter");
        assert_eq!(text(&field, cx), "een\ntwee");
    }

    #[gpui::test]
    fn types_more_lines_and_goes_up_and_down(cx: &mut TestAppContext) {
        let (field, cx) = open_with(4, cx);
        cx.simulate_input("lange eerste");
        cx.simulate_keystrokes("enter");
        cx.simulate_input("kort");
        cx.simulate_keystrokes("enter enter");
        cx.simulate_input("nog een lange");
        assert_eq!(text(&field, cx), "lange eerste\nkort\n\nnog een lange");
        // The column is kept past the shorter rows.
        cx.simulate_keystrokes("home right right right right right up up up");
        cx.simulate_input("|");
        cx.simulate_keystrokes("down end");
        cx.simulate_input("!");
        cx.simulate_keystrokes("shift-up backspace");
        assert_eq!(text(&field, cx), "lange\n\nnog een lange");
    }

    #[gpui::test]
    fn keeps_the_lines_of_a_pasted_text(cx: &mut TestAppContext) {
        let (field, cx) = open_with(4, cx);
        cx.write_to_clipboard(ClipboardItem::new_string("een\r\ntwee\n".into()));
        cx.simulate_keystrokes("secondary-v");
        assert_eq!(text(&field, cx), "een\ntwee\n");
    }

    #[gpui::test]
    fn goes_through_the_rows_of_a_long_line(cx: &mut TestAppContext) {
        let (field, cx) = open_with(4, cx);
        cx.simulate_input(&"woord ".repeat(200));
        cx.run_until_parked();
        let state = |cx: &mut VisualTestContext| {
            field.read_with(cx, |field, _| (field.cursor_offset(), field.scroll.y))
        };
        let (end, bottom) = state(cx);
        assert!(bottom > px(0.), "the cursor is in sight");
        let mut offsets = vec![end];
        for _ in 0..200 {
            cx.simulate_keystrokes("up");
            cx.run_until_parked();
            offsets.push(state(cx).0);
        }
        let first = offsets.iter().position(|offset| *offset == 0).unwrap();
        assert!(first > 4, "more rows than there are in sight");
        assert!(offsets[..=first].is_sorted_by(|a, b| a > b), "no row twice");
        assert_eq!(state(cx).1, px(0.));
        cx.simulate_keystrokes("end");
        let (end_of_row, _) = state(cx);
        cx.simulate_keystrokes("right");
        cx.simulate_keystrokes("home");
        assert_eq!(state(cx).0, end_of_row + 1, "the next row");
    }

    #[gpui::test]
    fn the_wheel_moves_only_the_text(cx: &mut TestAppContext) {
        let (field, cx) = open_with(3, cx);
        for _ in 0..9 {
            cx.simulate_keystrokes("enter");
        }
        cx.run_until_parked();
        let before = field.read_with(cx, |field, _| field.scroll.y);
        let position = cx.debug_bounds("Typ hier").unwrap().center();
        cx.simulate_event(ScrollEvent {
            position,
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(30.))),
            ..ScrollEvent::default()
        });
        cx.run_until_parked();
        field.read_with(cx, |field, _| {
            assert_eq!(field.scroll.y, before - px(30.));
            assert_eq!(field.cursor_offset(), 9);
        });
    }
}
