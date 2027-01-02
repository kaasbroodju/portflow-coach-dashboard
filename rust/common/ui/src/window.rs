use std::sync::Arc;

use gpui::prelude::*;
use gpui::{App, Bounds, Context, TitlebarOptions, Window, WindowBounds, WindowOptions, px, size};

use crate::{assets, text_field};

/// Linux finds the name and the icon of the program with this, in the `.desktop` file.
const APP_ID: &str = "portflow-coach-dashboard";

/// For the task bar on X11. Wayland takes the one of the `.desktop` file.
fn program_icon() -> Option<Arc<image::RgbaImage>> {
    let icon = image::load_from_memory(include_bytes!("../assets/icon.png"));
    Some(Arc::new(icon.ok()?.into_rgba8()))
}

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
        app_id: Some(APP_ID.into()),
        icon: program_icon(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_program_has_an_icon() {
        assert_eq!(program_icon().unwrap().dimensions(), (192, 192));
    }

    #[test]
    fn linux_finds_the_icon_with_the_same_name() {
        let desktop =
            include_str!("../../../dashboard-teacher/linux/portflow-coach-dashboard.desktop");
        for key in ["Icon", "StartupWMClass"] {
            assert!(desktop.contains(&format!("\n{key}={APP_ID}\n")));
        }
    }
}
