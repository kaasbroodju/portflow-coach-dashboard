//! The charts of evaluations in time (specs 029, 051, 056 and 057).

use std::rc::Rc;

use domain::{
    BlockKind, Category, Dot, SWARM_RADIUS, SWARM_WIDTH, Swarm, WeekCount, Workload, round_step,
};
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, Div, FontWeight, PathBuilder, Pixels, Rgba, Stateful, Window, canvas,
    div, point, px, relative,
};
use jiff::civil::Date;
use ui::{theme, tooltip};

use crate::level_colours::LevelColours;
use crate::parts::muted;

pub const NOTHING: &str = "Nog geen evaluaties in deze semesterperiode.";
pub const ALL_HIDDEN: &str = "Alle soorten staan uit. Zet een vinkje aan om evaluaties te zien.";

/// The numbers at the left of a chart.
const AXIS: f32 = 30.;
const HEIGHT: f32 = 190.;
/// So many weeks can have their number and date below them.
const MOST_LABELS: usize = 26;

/// What a click on a kind in the legend does.
pub type OnKind = Rc<dyn Fn(BlockKind, &mut Window, &mut App)>;

pub fn empty(text: &'static str) -> Div {
    muted(text).debug_selector(|| text.into())
}

/// The number and the date below each week.
pub fn week_labels(mondays: &[Date]) -> impl Iterator<Item = Div> {
    let step = mondays.len().saturating_sub(1) / MOST_LABELS + 1;
    mondays.iter().enumerate().map(move |(place, monday)| {
        let label = (place % step == 0).then(|| {
            let day = format!("{}/{}", monday.day(), monday.month());
            div()
                .flex()
                .flex_col()
                .items_center()
                .child(format!("W{}", place + 1))
                .child(div().text_color(theme::text_muted()).child(day))
        });
        div()
            .flex_1()
            .min_w_0()
            .h(px(42.))
            .pt(px(4.))
            .children(label)
    })
}

/// A box with a tick in it, in front of a text.
pub fn tick(is_on: bool) -> Div {
    let colour = if is_on {
        theme::primary()
    } else {
        theme::text_muted()
    };
    div()
        .size(px(14.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(3.))
        .border_1()
        .border_color(colour)
        .text_size(px(10.))
        .text_color(theme::sidebar_text_strong())
        .when(is_on, |tick| tick.bg(theme::primary()).child("✓"))
}

fn swatch(colour: Rgba) -> Div {
    div().size(px(12.)).flex_none().rounded(px(3.)).bg(colour)
}

pub fn swatch_with(colour: Rgba, label: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(5.))
        .child(swatch(colour))
        .child(label)
}

fn legend() -> Div {
    div()
        .flex()
        .flex_wrap()
        .gap_x(px(18.))
        .gap_y(px(4.))
        .text_size(px(13.))
        .text_color(theme::text_muted())
}

/// The kinds, each with a tick to switch it off (spec 051, F1).
pub fn kinds_legend(
    hidden: &[BlockKind],
    on_click: &OnKind,
    shown: impl Fn(BlockKind) -> AnyElement,
) -> Div {
    let kinds = BlockKind::ALL.map(|kind| {
        let on_click = on_click.clone();
        div()
            .id(kind.label())
            .debug_selector(|| format!("soort {}", kind.label()))
            .flex()
            .items_center()
            .gap(px(6.))
            .cursor_pointer()
            .child(tick(!hidden.contains(&kind)))
            .child(shown(kind))
            .on_click(move |_, window, cx| on_click(kind, window, cx))
    });
    legend().children(kinds)
}

fn kind_colour(kind: BlockKind, colours: &LevelColours) -> Rgba {
    let colour = colours.waiting_block(kind);
    colour.unwrap_or(theme::achieved_bar())
}

/// The numbers at the left and the lines behind the chart; `places` are parts of the height, from
/// above.
fn axis(ticks: impl IntoIterator<Item = (usize, f32)>) -> (Div, Vec<Div>) {
    let mut lines = Vec::new();
    let numbers = ticks.into_iter().map(|(value, place)| {
        let line = div()
            .absolute()
            .left_0()
            .right_0()
            .top(relative(place))
            .h(px(1.))
            .bg(theme::border());
        lines.push(line);
        div()
            .absolute()
            .right(px(6.))
            .top(relative(place))
            .mt(px(-8.))
            .child(value.to_string())
    });
    let numbers: Vec<Div> = numbers.collect();
    let numbers = div()
        .relative()
        .w(px(AXIS))
        .h_full()
        .flex_none()
        .text_size(px(11.))
        .text_color(theme::text_muted())
        .children(numbers);
    (numbers, lines)
}

/// The numbers, the plot and the weeks below it.
fn with_weeks(numbers: Div, plot: Div, height: f32, mondays: &[Date]) -> Div {
    div()
        .child(
            div()
                .h(px(height))
                .flex()
                .child(numbers)
                .child(plot.relative().flex_1().min_w_0().h_full()),
        )
        .child(
            div()
                .pl(px(AXIS))
                .flex()
                .text_size(px(11.))
                .children(week_labels(mondays)),
        )
}

/// "Evaluaties per week" of a group of students (spec 029, F1-F5).
pub fn week_bars(
    weeks: &[WeekCount],
    hidden: &[BlockKind],
    colours: &LevelColours,
    on_kind: &OnKind,
) -> AnyElement {
    if weeks.iter().all(|week| week.total(&[]) == 0) {
        return empty(NOTHING).into_any_element();
    }
    let legend = kinds_legend(hidden, on_kind, |kind| {
        swatch_with(kind_colour(kind, colours), kind.label()).into_any_element()
    });
    let highest = weeks.iter().map(|week| week.total(hidden)).max();
    let highest = highest.unwrap_or_default();
    let content = div().flex().flex_col().gap(px(10.));
    if highest == 0 {
        return content
            .child(empty(ALL_HIDDEN))
            .child(legend)
            .into_any_element();
    }
    let step = round_step(highest, 5);
    let top = highest.div_ceil(step) * step;
    let part = |count: usize| count as f32 / top as f32;
    let ticks = (0..=top / step).map(|place| (place * step, 1. - part(place * step)));
    let (numbers, lines) = axis(ticks);
    let bars = weeks.iter().enumerate().map(|(place, week)| {
        let total = week.total(hidden);
        // From above to below.
        let kinds = BlockKind::ALL.into_iter().rev();
        let kinds = kinds.filter(|kind| !hidden.contains(kind) && week.count(*kind) > 0);
        let parts = kinds.map(|kind| {
            let height = week.count(kind) as f32 / total as f32;
            div().h(relative(height)).bg(kind_colour(kind, colours))
        });
        let bar = div()
            .relative()
            .w_full()
            .max_w(px(34.))
            .h(relative(part(total)))
            .child(
                div()
                    .absolute()
                    .top(px(-19.))
                    .w_full()
                    .flex()
                    .justify_center()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(total.to_string()),
            )
            .child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .rounded_t(px(3.))
                    .children(parts),
            );
        let selector = format!("staaf W{} {total}", week.number);
        div()
            .id(("bar", place))
            .debug_selector(|| selector)
            .flex_1()
            .min_w_0()
            .h_full()
            .px(px(3.))
            .flex()
            .flex_col()
            .items_center()
            .justify_end()
            .when(total > 0, |column| {
                column.child(bar).tooltip(tooltip([week.text(hidden)]))
            })
    });
    let bars = div().absolute().inset_0().flex().children(bars);
    let plot = div().children(lines).child(bars);
    let mondays: Vec<Date> = weeks.iter().map(|week| week.monday).collect();
    content
        // Room for the total above the highest bar.
        .child(with_weeks(numbers, plot, HEIGHT, &mondays).pt(px(18.)))
        .child(legend.pl(px(AXIS)))
        .into_any_element()
}

/// The dots of a swarm. `highlighted` is the student whose name has the mouse; `click` makes the
/// dot of a request something to click.
pub fn swarm_dots(
    swarm: &Swarm,
    mondays: &[Date],
    width: f32,
    highlighted: Option<i64>,
    click: impl Fn(Stateful<Div>, i64) -> Stateful<Div>,
) -> Div {
    let scale = (width / SWARM_WIDTH).clamp(0.5, 1.6);
    let radius = SWARM_RADIUS * scale;
    let height = swarm.height * scale;
    let shown = |(place, dot): (usize, &Dot)| {
        let is_other = highlighted.is_some_and(|student| student != dot.student);
        let is_chosen = highlighted == Some(dot.student);
        let colour = if is_other {
            theme::dimmed()
        } else {
            theme::category(dot.category)
        };
        let line = if is_chosen {
            theme::text()
        } else {
            theme::card()
        };
        let selector = format!("bolletje {}", dot.details);
        let shown = div()
            .id(("dot", place))
            .debug_selector(|| selector)
            .absolute()
            .left(relative(dot.x / SWARM_WIDTH))
            .ml(px(-radius))
            .top(px(dot.y * scale - radius))
            .size(px(2. * radius))
            .rounded_full()
            .border_1()
            .border_color(line)
            .bg(colour)
            .tooltip(tooltip([dot.details.clone()]));
        match dot.request {
            Some(request) => click(
                shown
                    .cursor_pointer()
                    .hover(|style| style.border_color(theme::text())),
                request,
            ),
            None => shown,
        }
    };
    let count = mondays.len() as f32;
    let lines = (0..mondays.len()).map(|place| {
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(relative(place as f32 / count))
            .w(px(1.))
            .bg(theme::border())
    });
    let plot = div()
        .border_b_1()
        .border_color(theme::dot_grey())
        .children(lines)
        .children(swarm.dots.iter().enumerate().map(shown));
    with_weeks(div().flex_none().w(px(AXIS)), plot, height, mondays).ml(px(-AXIS))
}

/// Below a swarm: the categories, and the kinds without a colour (spec 056, F2, F3).
pub fn swarm_legend(hidden: &[BlockKind], on_kind: &OnKind) -> Div {
    let categories = [
        (Category::Product, "productvaardigheden"),
        (Category::Social, "sociale vaardigheden"),
        (Category::Personal, "persoonsvormende vaardigheden"),
    ];
    let categories = categories.map(|(category, label)| {
        let dot = swatch(theme::category(category)).rounded_full();
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(dot)
            .child(label)
    });
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(legend().children(categories))
        .child(kinds_legend(hidden, on_kind, |kind| {
            kind.label().into_any_element()
        }))
}

/// "Mijn werkvoorraad" (spec 057, F3, F4).
pub fn workload_chart(work: &Workload) -> Div {
    let (above, below) = work.highest();
    let above = above.max(1);
    let step = round_step(above.max(below), 4);
    let above = above.div_ceil(step) * step;
    let below = below.div_ceil(step) * step;
    let height = (above + below) as f32;
    // The same scale on both sides of the line.
    let up = move |count: usize| (above as f32 - count as f32) / height;
    let down = move |count: usize| (above + count) as f32 / height;
    let ticks = (0..=above / step).map(|place| (place * step, up(place * step)));
    let lower = (1..=below / step).map(|place| (place * step, down(place * step)));
    let (numbers, lines) = axis(ticks.chain(lower));

    let weeks = work.weeks.len() as f32;
    let middle = |place: usize| (place as f32 + 0.5) / weeks;
    let area = |value: &dyn Fn(usize) -> f32| {
        let last = middle(work.weeks.len().saturating_sub(1));
        let tops = (0..work.weeks.len()).map(|place| (middle(place), value(place)));
        [(middle(0), up(0))]
            .into_iter()
            .chain(tops)
            .chain([(last, up(0))])
            .collect::<Vec<_>>()
    };
    let came_in = area(&|place| up(work.weeks[place].came_in));
    let assessed = area(&|place| down(work.weeks[place].assessed));
    let first = work.weeks.first().map(|week| week.monday);
    let open = work.open.iter().filter_map(|(day, count)| {
        let days = (*day - first?).get_days();
        Some(((days as f32 + 0.5) / (7. * weeks), up(*count)))
    });
    let open: Vec<(f32, f32)> = open.collect();
    let zero = up(0);
    let drawing = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            fill_area(&came_in, theme::came_in(), bounds, window);
            fill_area(&assessed, theme::assessed_area(), bounds, window);
            let line = [(0., zero), (1., zero)];
            draw_line(&line, px(1.), bounds, window);
            draw_line(&open, px(2.), bounds, window);
        },
    )
    .absolute()
    .size_full();
    let hovers = work.weeks.iter().enumerate().map(|(place, week)| {
        let selector = format!("werk {}", week.text());
        div()
            .id(("work", place))
            .debug_selector(|| selector)
            .flex_1()
            .h_full()
            .hover(|style| style.bg(theme::hovered_week()))
            .tooltip(tooltip([week.text()]))
    });
    let hovers = div().absolute().inset_0().flex().children(hovers);
    let plot = div().children(lines).child(drawing).child(hovers);
    let mondays: Vec<Date> = work.weeks.iter().map(|week| week.monday).collect();
    let open = div()
        .flex()
        .items_center()
        .gap(px(5.))
        .child(div().w(px(16.)).h(px(2.)).bg(theme::text()))
        .child("open");
    let legend = legend()
        .pl(px(AXIS))
        .child(swatch_with(theme::came_in(), "binnen"))
        .child(swatch_with(theme::assessed_area(), "nagekeken"))
        .child(open);
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(with_weeks(numbers, plot, HEIGHT, &mondays).pt(px(8.)))
        .child(legend)
}

/// A place in the chart, as parts of its width and height.
fn at((x, y): (f32, f32), bounds: Bounds<Pixels>) -> gpui::Point<Pixels> {
    bounds.origin + point(bounds.size.width * x, bounds.size.height * y)
}

fn fill_area(points: &[(f32, f32)], colour: Rgba, bounds: Bounds<Pixels>, window: &mut Window) {
    let points: Vec<_> = points.iter().map(|place| at(*place, bounds)).collect();
    let mut path = PathBuilder::fill();
    path.add_polygon(&points, true);
    // Without an area there is nothing to draw.
    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

fn draw_line(points: &[(f32, f32)], width: Pixels, bounds: Bounds<Pixels>, window: &mut Window) {
    let points: Vec<_> = points.iter().map(|place| at(*place, bounds)).collect();
    let mut path = PathBuilder::stroke(width);
    path.add_polygon(&points, false);
    if let Ok(path) = path.build() {
        window.paint_path(path, theme::text());
    }
}
