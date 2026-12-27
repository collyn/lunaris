//! Runs this computer's own `lunaris-agent <arguments>` for the app: the
//! agent's settings are changed by the agent's program only. The same rules
//! as the tray's (`run_agent` in approval-helper/src/qt_app.cpp):
//!  * the program is the one installed beside the app;
//!  * it runs in the home folder: the agent takes an `agent_config.json` in
//!    its working folder over the per-user one;
//!  * on Windows the agent is the service, and its config (`--system`) is
//!    changed as administrator (one question of Windows).

use std::path::PathBuf;

pub const MSG_NOT_INSTALLED: &str = "The part of Lunaris that shares this computer is not installed.";
pub const MSG_FAILED: &str = "This setting could not be changed.";
pub const MSG_NOT_ADMIN: &str = "This needs an administrator, and the question was not accepted.";

/// The agent's program: beside this one, else (not on Windows, where the
/// name alone could be someone else's program) by its name.
fn program() -> Option<PathBuf> {
    let name = format!("lunaris-agent{}", std::env::consts::EXE_SUFFIX);
    let beside = std::env::current_exe().ok().map(|exe| exe.with_file_name(&name)).filter(|p| p.is_file());
    if cfg!(windows) {
        return beside;
    }
    beside.or_else(|| Some(PathBuf::from(name)))
}

/// Blocks until it is done. The error is a sentence for the person.
#[cfg(not(windows))]
pub fn run(args: &[&str]) -> Result<(), String> {
    let mut command = std::process::Command::new(program().ok_or(MSG_NOT_INSTALLED)?);
    command.args(args).stdin(std::process::Stdio::null());
    if let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
        command.current_dir(home);
    }
    match command.output() {
        Ok(out) if out.status.success() => Ok(()),
        Ok(out) => {
            // For the log; what the person reads stays one plain sentence.
            eprintln!("lunaris-agent {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim());
            Err(MSG_FAILED.into())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(MSG_NOT_INSTALLED.into()),
        Err(e) => {
            eprintln!("lunaris-agent: {e}");
            Err(MSG_FAILED.into())
        }
    }
}

/// Blocks until it is done. The error is a sentence for the person.
#[cfg(windows)]
pub fn run(args: &[&str]) -> Result<(), String> {
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};

    // Words of this program only, never something typed: nothing to quote.
    if !args.iter().all(|a| !a.is_empty() && a.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')) {
        return Err(MSG_FAILED.into());
    }
    let file = HSTRING::from(program().ok_or(MSG_NOT_INSTALLED)?.as_os_str());
    let parameters = HSTRING::from(format!("--system {}", args.join(" ")));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(parameters.as_ptr()),
        nShow: 0, // SW_HIDE
        ..Default::default()
    };
    unsafe {
        if ShellExecuteExW(&mut info).is_err() || info.hProcess.is_invalid() {
            return Err(MSG_NOT_ADMIN.into());
        }
        WaitForSingleObject(info.hProcess, 120_000);
        let mut code = 1u32;
        let _ = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        if code == 0 {
            Ok(())
        } else {
            Err(MSG_FAILED.into())
        }
    }
}
