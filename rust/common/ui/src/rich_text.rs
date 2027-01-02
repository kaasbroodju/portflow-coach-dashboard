//! Texts from Portflow with their simple formatting.

use std::ops::Range;
use std::rc::Rc;

use domain::TextBlock;
use gpui::prelude::*;
use gpui::{
    App, Div, ElementId, FontStyle, FontWeight, HighlightStyle, InteractiveText, Stateful,
    StyledText, UnderlineStyle, Window, div, px,
};

use crate::theme;

/// Called with the id of the evidence that was clicked on.
pub type OnEvidence = Rc<dyn Fn(i64, &mut Window, &mut App)>;

/// What a click on a part of the text opens.
enum Target {
    Address(String),
    Evidence(i64),
}

/// The id has to be unique in its parent. A click on a link opens it in the browser.
pub fn rich_text(id: impl Into<ElementId>, blocks: &[TextBlock]) -> Stateful<Div> {
    text(id, blocks, None)
}

/// The evidence that the text names can be opened.
pub fn rich_text_with_evidence(
    id: impl Into<ElementId>,
    blocks: &[TextBlock],
    on_evidence: OnEvidence,
) -> Stateful<Div> {
    text(id, blocks, Some(on_evidence))
}

fn text(
    id: impl Into<ElementId>,
    blocks: &[TextBlock],
    on_evidence: Option<OnEvidence>,
) -> Stateful<Div> {
    let blocks = blocks
        .iter()
        .enumerate()
        .map(|(place, shown)| block(place, shown, on_evidence.clone()));
    div()
        .id(id)
        .flex()
        .flex_col()
        .gap(px(6.))
        .text_size(px(14.))
        .children(blocks)
}

fn block(place: usize, block: &TextBlock, on_evidence: Option<OnEvidence>) -> Div {
    if block.is_rule {
        return div().h(px(1.)).my(px(4.)).bg(theme::border());
    }
    let mut text = String::new();
    let mut looks: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
    let mut links: Vec<(Range<usize>, Target)> = Vec::new();
    for span in &block.spans {
        let start = text.len();
        text += &match span.evidence {
            Some(_) if on_evidence.is_none() => format!("[{}]", span.text),
            _ => span.text.clone(),
        };
        let range = start..text.len();
        let is_link = span.link.is_some() || (span.evidence.is_some() && on_evidence.is_some());
        let look = HighlightStyle {
            font_weight: span.is_bold.then_some(FontWeight::SEMIBOLD),
            font_style: span.is_italic.then_some(FontStyle::Italic),
            background_color: match (span.is_marked, span.is_code) {
                (true, _) => Some(theme::marked().into()),
                (_, true) => Some(theme::page().into()),
                _ => None,
            },
            color: is_link.then(|| theme::primary().into()),
            underline: is_link.then(|| UnderlineStyle {
                thickness: px(1.),
                ..UnderlineStyle::default()
            }),
            ..HighlightStyle::default()
        };
        if look != HighlightStyle::default() {
            looks.push((range.clone(), look));
        }
        let target = match (&span.link, span.evidence) {
            (_, Some(evidence)) if on_evidence.is_some() => Some(Target::Evidence(evidence)),
            (Some(link), _) => Some(Target::Address(link.clone())),
            _ => None,
        };
        links.extend(target.map(|target| (range, target)));
    }
    let text = StyledText::new(text).with_highlights(looks);
    let (ranges, targets): (Vec<_>, Vec<Target>) = links.into_iter().unzip();
    let text =
        InteractiveText::new(place, text).on_click(ranges, move |place, window, cx| match &targets
            [place]
        {
            Target::Address(address) => cx.open_url(address),
            Target::Evidence(evidence) => {
                if let Some(on_evidence) = &on_evidence {
                    on_evidence(*evidence, window, cx);
                }
            }
        });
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
