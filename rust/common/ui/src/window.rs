use gpui::prelude::*;
use gpui::{App, Bounds, Context, TitlebarOptions, Window, WindowBounds, WindowOptions, px, size};

use crate::{assets, text_field};

/// Opens the window of a dashboard. The program stops when it is closed, or cannot open.
pub fn open_main_window<V: Render>(
    title: &'static str,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static,
) {
    assets::load_fonts(cx);
    text_field::bind_keys(cx);
    let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(title.into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
    let opening = cx.open_window(options, |window, cx| cx.new(|cx| build(window, cx)));
    cx.spawn(async move |cx| match opening.await {
        Ok(_) => cx.update(|cx| cx.activate(true)),
        Err(error) => {
            eprintln!("Het venster kan niet openen: {error:#}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}
