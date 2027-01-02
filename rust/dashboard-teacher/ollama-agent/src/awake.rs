//! Keeps the laptop from going to sleep by itself (spec 090, F6). The screen may go off.

#[cfg(windows)]
pub use windows::Awake;
#[cfg(not(windows))]
pub use with_a_program::Awake;

#[cfg(not(windows))]
mod with_a_program {
    use std::process::{Child, Command, Stdio};

    /// As long as this exists. Without the program the laptop may still go to sleep.
    pub struct Awake(Option<Child>);

    impl Awake {
        pub fn new() -> Self {
            let mut command = if cfg!(target_os = "macos") {
                let mut command = Command::new("caffeinate");
                command.arg("-i");
                command
            } else {
                let mut command = Command::new("systemd-inhibit");
                let who = ["--who=Portflow coach dashboard", "--why=Vooruit werken"];
                command.arg("--what=idle").args(who);
                command
            };
            // It runs as long as `cat`, which ends when its input closes: also when the
            // dashboard closes.
            let started = command
                .arg("cat")
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            Self(started.ok())
        }
    }

    impl Drop for Awake {
        fn drop(&mut self) {
            if let Some(child) = &mut self.0 {
                drop(child.stdin.take());
                let _ = child.wait();
            }
        }
    }
}

#[cfg(windows)]
mod windows {
    const SYSTEM_REQUIRED: u32 = 0x0000_0001;
    const CONTINUOUS: u32 = 0x8000_0000;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        safe fn SetThreadExecutionState(flags: u32) -> u32;
    }

    /// As long as this exists, on the thread that made it.
    pub struct Awake(());

    impl Awake {
        pub fn new() -> Self {
            SetThreadExecutionState(CONTINUOUS | SYSTEM_REQUIRED);
            Self(())
        }
    }

    impl Drop for Awake {
        fn drop(&mut self) {
            SetThreadExecutionState(CONTINUOUS);
        }
    }
}
