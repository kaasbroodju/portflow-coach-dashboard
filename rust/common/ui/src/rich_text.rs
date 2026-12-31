//! Texts from Portflow with their simple formatting.

use std::ops::Range;

use domain::TextBlock;
use gpui::prelude::*;
use gpui::{
    Div, ElementId, FontStyle, FontWeight, HighlightStyle, InteractiveText, StyledText,
    UnderlineStyle, div, px,
};

use crate::theme;

/// The id has to be unique in its parent. A click on a link opens it in the browser.
pub fn rich_text(id: impl Into<ElementId>, blocks: &[TextBlock]) -> gpui::Stateful<Div> {
    let blocks = blocks
        .iter()
        .enumerate()
        .map(|(place, shown)| block(place, shown));
    div()
        .id(id)
        .flex()
        .flex_col()
        .gap(px(6.))
        .text_size(px(14.))
        .children(blocks)
}

fn block(place: usize, block: &TextBlock) -> Div {
    let mut text = String::new();
    let mut looks: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
    let mut links: Vec<(Range<usize>, String)> = Vec::new();
    for span in &block.spans {
        let start = text.len();
        text += &span.text;
        let range = start..text.len();
        let look = HighlightStyle {
            font_weight: span.is_bold.then_some(FontWeight::SEMIBOLD),
            font_style: span.is_italic.then_some(FontStyle::Italic),
            color: span.link.is_some().then(|| theme::primary().into()),
            underline: span.link.is_some().then(|| UnderlineStyle {
                thickness: px(1.),
                ..UnderlineStyle::default()
            }),
            ..HighlightStyle::default()
        };
        if look != HighlightStyle::default() {
            looks.push((range.clone(), look));
        }
        links.extend(span.link.clone().map(|link| (range, link)));
    }
    let text = StyledText::new(text).with_highlights(looks);
    let (ranges, addresses): (Vec<_>, Vec<String>) = links.into_iter().unzip();
    let text = InteractiveText::new(place, text)
        .on_click(ranges, move |link, _, cx| cx.open_url(&addresses[link]));
    let marker = (block.depth > 0).then(|| {
        div()
            .w(px(18.))
            .flex_none()
            .child(block.marker.clone().unwrap_or_default())
    });
    let indent = block.depth.saturating_sub(1) as f32 * 18.;
    div()
        .pl(px(indent))
        .flex()
        .when(block.is_heading, |shown| {
            shown.font_weight(FontWeight::SEMIBOLD)
        })
        .when(block.is_quote, |shown| {
            shown
                .pl(px(10.))
                .border_l_2()
                .border_color(theme::border())
                .text_color(theme::text_muted())
        })
        .children(marker)
        .child(div().flex_1().min_w_0().child(text))
}
