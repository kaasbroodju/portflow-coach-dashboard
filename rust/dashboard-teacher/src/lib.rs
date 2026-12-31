//! The dashboard for coaches and guild masters.

use gpui::App;
use ui::{Welcome, open_main_window};

pub fn open(cx: &mut App) {
    open_main_window("Portflow coach dashboard", cx, |_, _| {
        Welcome::new("coach dashboard")
    });
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;

    #[gpui::test]
    fn opens_one_window_with_its_own_edition(cx: &mut TestAppContext) {
        cx.update(open);
        cx.run_until_parked();

        let windows = cx.windows();
        assert_eq!(windows.len(), 1);
        let welcome = windows[0].downcast::<Welcome>().unwrap();
        let edition = welcome.read_with(cx, |view, _| view.edition().to_string());
        assert_eq!(edition.unwrap(), "coach dashboard");
    }
}
