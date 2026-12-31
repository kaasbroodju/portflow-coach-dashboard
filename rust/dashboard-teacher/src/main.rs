use std::process::ExitCode;

use dashboard_teacher::{Dashboard, data_folder};

fn main() -> ExitCode {
    let dashboard = match Dashboard::load(&data_folder()) {
        Ok(dashboard) => dashboard,
        Err(error) => {
            eprintln!("Het dashboard kan niet starten: {error}");
            return ExitCode::FAILURE;
        }
    };
    gpui_platform::application()
        .with_assets(ui::Assets)
        .run(|cx| dashboard.open(cx));
    ExitCode::SUCCESS
}
