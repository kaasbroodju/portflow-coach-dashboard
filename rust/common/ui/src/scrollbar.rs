use std::cell::Cell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    Along, App, Axis, Bounds, DispatchPhase, Div, Hitbox, HitboxBehavior, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, ScrollHandle, Stateful, Window, canvas,
    div, fill, point, px,
};

use crate::theme;

const THICKNESS: Pixels = px(10.);
const SHORTEST: Pixels = px(28.);

/// Where the thumb starts and how long it is, on a bar of this length. None when everything is
/// in view. `offset` is how far the content has moved, `hidden` how far it can move.
fn thumb(bar: Pixels, hidden: Pixels, offset: Pixels) -> Option<(Pixels, Pixels)> {
    if bar <= px(0.) || hidden < px(1.) {
        return None;
    }
    let length = (bar * (bar / (bar + hidden))).max(SHORTEST).min(bar);
    let start = (bar - length) * (offset / hidden).clamp(0., 1.);
    Some((start, length))
}

/// Shows that there is more, and how to get there. For the edge of a positioned parent.
#[derive(IntoElement)]
pub struct Scrollbar {
    name: &'static str,
    handle: ScrollHandle,
    axis: Axis,
}

impl Scrollbar {
    pub fn new(name: &'static str, handle: ScrollHandle, axis: Axis) -> Self {
        Self { name, handle, axis }
    }
}

impl RenderOnce for Scrollbar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Where on the thumb it was grabbed.
        let grabbed = window.use_keyed_state(self.name, cx, |_, _| Rc::new(Cell::new(None)));
        let grabbed: Rc<Cell<Option<Pixels>>> = grabbed.read(cx).clone();
        let Self { name, handle, axis } = self;
        let bar = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, _| paint(bounds, hitbox, handle, axis, grabbed, window),
        )
        .size_full();
        let place = div().debug_selector(|| name.into()).absolute();
        let place = match axis {
            Axis::Vertical => place.top_0().bottom_0().right_0().w(THICKNESS),
            Axis::Horizontal => place.left_0().right_0().bottom_0().h(THICKNESS),
        };
        place.child(bar)
    }
}

fn paint(
    bounds: Bounds<Pixels>,
    hitbox: Hitbox,
    handle: ScrollHandle,
    axis: Axis,
    grabbed: Rc<Cell<Option<Pixels>>>,
    window: &mut Window,
) {
    let bar = bounds.size.along(axis);
    let measure = {
        let handle = handle.clone();
        move || {
            let hidden = handle.max_offset().along(axis);
            (hidden, thumb(bar, hidden, -handle.offset().along(axis)))
        }
    };
    let Some((start, length)) = measure().1 else {
        return;
    };
    let mut shape = bounds;
    match axis {
        Axis::Vertical => {
            shape.origin.y += start;
            shape.size.height = length;
        }
        Axis::Horizontal => {
            shape.origin.x += start;
            shape.size.width = length;
        }
    }
    let shape = shape.inset(px(2.));
    window.paint_quad(fill(shape, theme::dot_grey()).corner_radii(px(3.)));

    let begin = bounds.origin.along(axis);
    let move_to = {
        let handle = handle.clone();
        let measure = measure.clone();
        move |mouse: Pixels, grip: Pixels, window: &mut Window| {
            let (hidden, Some((_, length))) = measure() else {
                return;
            };
            let room = (bar - length).max(px(1.));
            let part = ((mouse - begin - grip) / room).clamp(0f32, 1.);
            let offset = hidden * part;
            let old = handle.offset();
            handle.set_offset(match axis {
                Axis::Vertical => point(old.x, -offset),
                Axis::Horizontal => point(-offset, old.y),
            });
            window.refresh();
        }
    };
    let (dragging, released) = (grabbed.clone(), grabbed.clone());
    let jump = move_to.clone();
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble
            || event.button != MouseButton::Left
            || !hitbox.is_hovered(window)
        {
            return;
        }
        let (_, Some((start, length))) = measure() else {
            return;
        };
        let mouse = event.position.along(axis);
        let on_thumb = mouse - begin - start;
        // Beside the thumb: its middle comes to the mouse.
        let grip = if (px(0.)..=length).contains(&on_thumb) {
            on_thumb
        } else {
            length / 2.
        };
        grabbed.set(Some(grip));
        jump(mouse, grip, window);
        cx.stop_propagation();
    });
    window.on_mouse_event(move |event: &MouseMoveEvent, _, window, _| {
        if let Some(grip) = dragging.get() {
            move_to(event.position.along(axis), grip, window);
        }
    });
    window.on_mouse_event(move |_: &MouseUpEvent, _, _, _| released.set(None));
}

/// For a list inside a page that scrolls too: the wheel moves the page only when the list is at
/// its end. Goes around the list.
pub fn scrolls_first(list: Stateful<Div>, handle: ScrollHandle) -> Stateful<Div> {
    list.on_scroll(move |_, _, cx| {
        // The list has moved already, possibly past its end.
        let (moved, most) = (-handle.offset().y, handle.max_offset().y);
        if moved > px(0.) && moved < most {
            cx.stop_propagation();
        }
    })
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Modifiers, TestAppContext, size};

    use super::*;

    struct Page(ScrollHandle);

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let content = div()
                .id("content")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&self.0)
                .child(div().h(px(1000.)));
            let bar = Scrollbar::new("bar", self.0.clone(), Axis::Vertical);
            div().size_full().relative().child(content).child(bar)
        }
    }

    #[test]
    fn the_thumb_shows_which_part_is_in_view() {
        assert_eq!(thumb(px(100.), px(0.), px(0.)), None);
        let half = |offset| thumb(px(100.), px(100.), px(offset));
        assert_eq!(half(0.), Some((px(0.), px(50.))));
        assert_eq!(half(100.), Some((px(50.), px(50.))));
        assert_eq!(half(500.), half(100.));
        let (start, length) = thumb(px(100.), px(99900.), px(99900.)).unwrap();
        assert_eq!((start + length, length), (px(100.), SHORTEST));
    }

    #[gpui::test]
    fn dragging_moves_the_content(cx: &mut TestAppContext) {
        let handle = ScrollHandle::new();
        let shown = handle.clone();
        let (_, cx) = cx.add_window_view(|_, _| Page(shown));
        cx.simulate_resize(size(px(300.), px(200.)));
        cx.run_until_parked();
        // Drawn once more, now that the size of the content is known.
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let bar = cx.debug_bounds("bar").unwrap();
        let top = point(bar.center().x, px(5.));
        let none = Modifiers::none();
        cx.simulate_mouse_down(top, MouseButton::Left, none);
        cx.simulate_mouse_move(point(px(20.), px(85.)), MouseButton::Left, none);
        cx.simulate_mouse_up(point(px(20.), px(85.)), MouseButton::Left, none);
        // The bar is 200 long and the thumb 40, so 80 is half of the way.
        assert_eq!(handle.offset().y, px(-400.));
        cx.simulate_mouse_move(top, None, none);
        assert_eq!(handle.offset().y, px(-400.));
    }
}
