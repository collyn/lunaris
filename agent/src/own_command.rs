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
    // Words of this program only, never something typed: nothing to quote.
    if !args.iter().all(|a| !a.is_empty() && a.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')) {
        return Err(MSG_FAILED.into());
    }
    match elevated(&program().ok_or(MSG_NOT_INSTALLED)?, &format!("--system {}", args.join(" ")))? {
        0 => Ok(()),
        _ => Err(MSG_FAILED.into()),
    }
}

/// Runs `file` as administrator (one question of Windows), without a window,
/// and waits for it: its exit status.
#[cfg(windows)]
pub(crate) fn elevated(file: &std::path::Path, parameters: &str) -> Result<u32, String> {
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};

    let file = HSTRING::from(file.as_os_str());
    let parameters = HSTRING::from(parameters);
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
        Ok(code)
    }
}

/// What [`run_with`] answers when the server's account has two-step sign-in
/// and its code was not given (the agent's exit status 3).
pub const CODE_NEEDED: &str = "code";

/// Why the agent did not do it, from what it wrote: its last line.
fn why(stderr: &str) -> String {
    let last = stderr.lines().map(str::trim).filter(|l| !l.is_empty()).next_back().unwrap_or("");
    let last = last.strip_prefix("error: ").or_else(|| last.strip_prefix("Error: ")).unwrap_or(last);
    if last.is_empty() {
        return MSG_FAILED.into();
    }
    last.trim_matches('"').chars().take(300).collect()
}

/// Runs the agent's command with things a person typed. `secret` goes to
/// its standard input (on Windows through a file of this person's own, in
/// place of the argument `-`), never on the command line. `restart`: on
/// Windows the service starts again afterwards, in the same question for
/// an administrator. Blocks up to `wait`; what the agent printed, or why it
/// was not done ([`CODE_NEEDED`], or a sentence).
#[cfg(not(windows))]
pub fn run_with(args: &[&str], secret: Option<&str>, _restart: bool, wait: std::time::Duration) -> Result<String, String> {
    run_here(args, secret, wait)
}

/// What the agent's command prints, run as this person (nothing is changed,
/// nobody is asked).
pub fn read(args: &[&str], wait: std::time::Duration) -> Result<String, String> {
    run_here(args, None, wait)
}

fn run_here(args: &[&str], secret: Option<&str>, wait: std::time::Duration) -> Result<String, String> {
    use std::io::{Read, Write};
    use std::process::Stdio;
    let mut command = std::process::Command::new(program().ok_or(MSG_NOT_INSTALLED)?);
    command.args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
        command.current_dir(home);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = command.spawn().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => MSG_NOT_INSTALLED.to_string(),
        _ => MSG_FAILED.to_string(),
    })?;
    if let (Some(mut stdin), Some(secret)) = (child.stdin.take(), secret) {
        let _ = stdin.write_all(format!("{secret}\n").as_bytes());
    }
    fn reader(from: Option<impl Read + Send + 'static>) -> std::thread::JoinHandle<String> {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(from) = from {
                let _ = from.take(1 << 20).read_to_end(&mut bytes);
            }
            String::from_utf8_lossy(&bytes).into_owned()
        })
    }
    let (out, err) = (reader(child.stdout.take()), reader(child.stderr.take()));
    let until = std::time::Instant::now() + wait;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if std::time::Instant::now() < until => std::thread::sleep(std::time::Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(MSG_FAILED.into());
            }
        }
    };
    let (out, err) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
    match status.code() {
        Some(0) => Ok(out),
        Some(3) => Err(CODE_NEEDED.into()),
        _ => Err(why(&err)),
    }
}

/// See above. cmd.exe runs the agent, so that what it prints can be read
/// back: the elevated program gives this one nothing else.
#[cfg(windows)]
pub fn run_with(args: &[&str], secret: Option<&str>, restart: bool, wait: std::time::Duration) -> Result<String, String> {
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};

    // A folder of this person's own, gone when this is done.
    struct Folder(PathBuf);
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let folder = Folder(std::env::temp_dir().join(format!("lunaris-{}", id_handshake::hex::encode(&crate::id_viewer::new_secret()[..16]))));
    std::fs::create_dir(&folder.0).map_err(|_| MSG_FAILED)?;
    let file = |name: &str| folder.0.join(name).to_string_lossy().into_owned();
    let (input, out, err) = (file("in.txt"), file("out.txt"), file("err.txt"));
    if let Some(secret) = secret {
        std::fs::write(&input, secret).map_err(|_| MSG_FAILED)?;
    }
    let program = program().ok_or(MSG_NOT_INSTALLED)?.to_string_lossy().into_owned();
    let mut words = vec![program, "--system".to_string()];
    words.extend(args.iter().map(|a| if *a == "-" && secret.is_some() { format!("@{input}") } else { a.to_string() }));
    let command = cmd_line(&words, &out, &err, restart).ok_or("This contains a character that cannot be used here.")?;
    let system = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
    let shell = HSTRING::from(system.join("System32").join("cmd.exe").as_os_str());
    let parameters = HSTRING::from(command);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(shell.as_ptr()),
        lpParameters: PCWSTR(parameters.as_ptr()),
        nShow: 0, // SW_HIDE
        ..Default::default()
    };
    let mut code = 1u32;
    unsafe {
        if ShellExecuteExW(&mut info).is_err() || info.hProcess.is_invalid() {
            return Err(MSG_NOT_ADMIN.into());
        }
        WaitForSingleObject(info.hProcess, wait.as_millis().min(u32::MAX as u128 - 1) as u32);
        let _ = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
    }
    let read = |path: &str| std::fs::read(path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    match code {
        0 => Ok(read(&out)),
        3 => Err(CODE_NEEDED.into()),
        _ => Err(why(&read(&err))),
    }
}

/// cmd.exe's arguments that run `words`, its output to `out` and `err`.
/// None for a word cmd would read as more than itself: it expands `%` and
/// ends the quotes at `"`, whatever is done to them.
#[cfg(any(windows, test))]
fn cmd_line(words: &[String], out: &str, err: &str, restart: bool) -> Option<String> {
    let bad = |w: &str| w.is_empty() || w.ends_with('\\') || w.chars().any(|c| c == '"' || c == '%' || c.is_control());
    if words.iter().map(String::as_str).chain([out, err]).any(bad) {
        return None;
    }
    let mut line = words.iter().map(|w| format!("\"{w}\"")).collect::<Vec<_>>().join(" ");
    line += &format!(" > \"{out}\" 2> \"{err}\"");
    if restart {
        line += " && (net stop LunarisAgentService & net start LunarisAgentService)";
    }
    // /v:off: `!` is itself, whatever this computer's cmd is set to.
    Some(format!("/d /v:off /c \"{line}\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_went_wrong_is_the_last_line() {
        assert_eq!(why("warning: x\nerror: the password is wrong\n\n"), "the password is wrong");
        assert_eq!(why("Error: \"no such server\""), "no such server");
        assert_eq!(why(" \n"), MSG_FAILED);
    }

    #[test]
    fn cmd_gets_whole_words_or_nothing() {
        let words = |w: &[&str]| w.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            cmd_line(&words(&["C:\\Program Files\\a.exe", "--user", "a & b"]), "o", "e", false).unwrap(),
            "/d /v:off /c \"\"C:\\Program Files\\a.exe\" \"--user\" \"a & b\" > \"o\" 2> \"e\"\""
        );
        assert!(cmd_line(&words(&["a", "leave"]), "o", "e", true).unwrap().contains("&& (net stop"));
        for bad in ["a\" & calc \"", "%TEMP%", "a\nb", "", "a\\"] {
            assert!(cmd_line(&words(&["a", bad]), "o", "e", false).is_none(), "{bad:?}");
        }
    }
}
