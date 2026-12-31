//! What this computer has to offer a model.

use std::process::Command;
use std::thread::available_parallelism;

pub fn cores() -> usize {
    available_parallelism().map_or(1, |cores| cores.get())
}

pub fn system_name() -> &'static str {
    match std::env::consts::OS {
        "linux" => "Linux",
        "macos" => "macOS",
        "windows" => "Windows",
        other => other,
    }
}

/// None when it is not known.
pub fn memory_gb() -> Option<f64> {
    let bytes = match std::env::consts::OS {
        "linux" => {
            let about = std::fs::read_to_string("/proc/meminfo").ok()?;
            let line = about
                .lines()
                .find_map(|line| line.strip_prefix("MemTotal:"))?;
            // "MemTotal:       32594120 kB"
            line.trim().strip_suffix("kB")?.trim().parse::<f64>().ok()? * 1024.
        }
        "macos" => answer(Command::new("/usr/sbin/sysctl").args(["-n", "hw.memsize"]))?,
        "windows" => {
            let question = "(Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory";
            let mut shell = Command::new("powershell");
            shell.args(["-NoProfile", "-NonInteractive", "-Command", question]);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                // Without a console window.
                shell.creation_flags(0x0800_0000);
            }
            answer(&mut shell)?
        }
        _ => return None,
    };
    Some(bytes / 1024_f64.powi(3))
}

fn answer(command: &mut Command) -> Option<f64> {
    let output = command.output().ok()?;
    String::from_utf8(output.stdout).ok()?.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_computer_has_memory_and_cores() {
        assert!(memory_gb().is_none_or(|gb| gb > 0.1));
        assert!(cores() >= 1);
    }
}
