//! Where the browsers are on this computer.

use std::env;
use std::path::PathBuf;

use super::Browser;

/// The program that starts this browser, if it is installed.
pub fn program(browser: Browser) -> Option<PathBuf> {
    candidates(browser)
        .into_iter()
        .find(|program| program.is_file())
}

fn candidates(browser: Browser) -> Vec<PathBuf> {
    if cfg!(target_os = "macos") {
        let program = match browser {
            Browser::Chrome => "Google Chrome.app/Contents/MacOS/Google Chrome",
            Browser::Edge => "Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
            Browser::Firefox => "Firefox.app/Contents/MacOS/firefox",
        };
        let home = env::home_dir().map(|home| home.join("Applications"));
        let folders = [Some(PathBuf::from("/Applications")), home];
        folders
            .into_iter()
            .flatten()
            .map(|folder| folder.join(program))
            .collect()
    } else if cfg!(windows) {
        let program = match browser {
            Browser::Chrome => "Google/Chrome/Application/chrome.exe",
            Browser::Edge => "Microsoft/Edge/Application/msedge.exe",
            Browser::Firefox => "Mozilla Firefox/firefox.exe",
        };
        let folders = ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"];
        folders
            .into_iter()
            .filter_map(env::var_os)
            .map(|f| PathBuf::from(f).join(program))
            .collect()
    } else {
        let programs: &[&str] = match browser {
            Browser::Chrome => &["google-chrome", "google-chrome-stable"],
            Browser::Edge => &["microsoft-edge", "microsoft-edge-stable"],
            Browser::Firefox => &["firefox"],
        };
        let path = env::var_os("PATH").unwrap_or_default();
        let folders: Vec<PathBuf> = env::split_paths(&path).collect();
        let in_folders =
            |program: &&str| folders.iter().map(|f| f.join(program)).collect::<Vec<_>>();
        programs.iter().flat_map(in_folders).collect()
    }
}
