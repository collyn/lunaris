//! The Lunaris server installed on this computer, for the app: whether
//! there is one, whether it runs, and turning it on or off. The server is a
//! program and a service of its own (server/src/service.rs): systemd's
//! `lunaris-server`, the Windows service `LunarisServer`, the LaunchDaemon
//! `dev.lunaris.server`. Reading asks nobody; a change is made by the
//! system's own tool, after its question for an administrator.
//!
//! The full packages of the app (Linux, macOS) carry the server's program
//! too, not installed: [`set_up`] runs its own `install`. From then on it is
//! a server like any other, with its own updates; a later update of the app
//! may leave the program out again.
//!
//! Off is stopped, and not started with the computer either; its data and
//! settings stay.

use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Is {
    On,
    Starting,
    Off,
    /// It ended with an error.
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnServer {
    pub is: Is,
    /// Of its web page on this computer (http).
    pub port: u16,
}

const DEFAULT_PORT: u16 = 8090;
/// A server ends its sessions first, and a large database takes a moment.
const CHANGE_WAIT: Duration = Duration::from_secs(30);

pub const MSG_NOT_THERE: &str = "There is no Lunaris server on this computer.";
pub const MSG_NOT_STARTED: &str = "The server did not start.";
pub const MSG_NOT_STOPPED: &str = "The server did not stop.";
pub const MSG_NOT_SET_UP: &str = "The server could not be set up.";
/// The server's line with its one-time setup code (server/src/service.rs).
#[cfg(any(target_os = "linux", target_os = "macos", test))]
const SETUP_CODE_LINE: &str = "setup-code: ";

/// None: no server is installed here.
pub fn look() -> Option<OwnServer> {
    imp::is().map(|is| OwnServer { is, port: imp::port().unwrap_or(DEFAULT_PORT) })
}

/// Blocks until it is done, the administrator's question included. The
/// error is a sentence for the person.
pub fn switch(on: bool) -> Result<(), String> {
    if imp::is().is_none() {
        return Err(MSG_NOT_THERE.into());
    }
    imp::switch(on)?;
    // What the service is afterwards counts, not what the tool said.
    let until = Instant::now() + CHANGE_WAIT;
    loop {
        match (on, imp::is()) {
            (true, Some(Is::On)) | (false, Some(Is::Off | Is::Failed) | None) => return Ok(()),
            (true, Some(Is::Failed)) => return Err(MSG_NOT_STARTED.into()),
            _ if Instant::now() > until => return Err(if on { MSG_NOT_STARTED } else { MSG_NOT_STOPPED }.into()),
            _ => std::thread::sleep(Duration::from_millis(400)),
        }
    }
}

/// The server's program in this app's package (the full one), for a
/// computer without a server.
pub fn bundled() -> Option<PathBuf> {
    imp::bundled().filter(|p| p.is_file())
}

/// Installs the bundled server as this computer's and starts it, after one
/// question for an administrator. Blocks until it answers. The address of
/// its page; while it has no administrator yet, with its setup code (the
/// part after the `#` is not sent, and the page removes it).
pub fn set_up() -> Result<String, String> {
    if imp::is().is_some() {
        // Set up in the meantime: nothing is installed over it.
        return look().map(|s| page_address(s.port, None)).ok_or_else(|| MSG_NOT_THERE.into());
    }
    let printed = imp::install(&bundled().ok_or(MSG_NOT_THERE)?)?;
    let port = imp::port().unwrap_or(DEFAULT_PORT);
    let until = Instant::now() + CHANGE_WAIT;
    let address = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    while std::net::TcpStream::connect_timeout(&address, Duration::from_secs(1)).is_err() {
        if Instant::now() > until {
            return Err(MSG_NOT_STARTED.into());
        }
        std::thread::sleep(Duration::from_millis(400));
    }
    Ok(page_address(port, setup_code(&printed)))
}

fn page_address(port: u16, code: Option<&str>) -> String {
    format!("http://localhost:{port}/{}", code.map(|c| format!("#setup-{c}")).unwrap_or_default())
}

/// (osascript ends its lines with a carriage return.)
#[cfg(any(target_os = "linux", target_os = "macos", test))]
fn setup_code(printed: &str) -> Option<&str> {
    let code = printed.split(['\n', '\r']).find_map(|l| l.strip_prefix(SETUP_CODE_LINE))?.trim();
    let ok = (8..=128).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    ok.then_some(code)
}

#[cfg(not(any(target_os = "linux", target_os = "macos", test)))]
fn setup_code(_: &str) -> Option<&str> {
    None
}

#[cfg(any(target_os = "linux", target_os = "macos", test))]
fn port_in(env_file: &str) -> Option<u16> {
    env_file.lines().find_map(|l| l.trim().strip_prefix("SERVER_PORT=")?.trim().trim_matches('"').parse().ok()).filter(|p| *p != 0)
}

/// What `systemctl show -p LoadState -p ActiveState` says.
#[cfg(any(target_os = "linux", test))]
fn unit_is(shown: &str) -> Option<Is> {
    let of = |key: &str| shown.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('=')).unwrap_or("");
    if of("LoadState") != "loaded" {
        return None;
    }
    Some(match of("ActiveState") {
        "active" | "reloading" => Is::On,
        "activating" => Is::Starting,
        "failed" => Is::Failed,
        _ => Is::Off,
    })
}

#[cfg(target_os = "linux")]
mod imp {
    use super::*;
    use crate::own_command::{MSG_FAILED, MSG_NOT_ADMIN};
    use std::process::{Command, Stdio};

    const UNIT: &str = "lunaris-server.service";
    /// Of the full packages (scripts/packaging/linux/make-full.sh).
    const BUNDLED: &str = "/usr/lib/lunaris/lunaris-server";

    pub fn bundled() -> Option<PathBuf> {
        // Its `install` makes a systemd service.
        std::path::Path::new("/run/systemd/system").exists().then(|| BUNDLED.into())
    }

    pub fn install(program: &std::path::Path) -> Result<String, String> {
        let out = Command::new("pkexec").arg(program).args(["install", "--show-setup-code"]).stdin(Stdio::null()).output().map_err(|e| {
            eprintln!("pkexec: {e}");
            MSG_NOT_SET_UP.to_string()
        })?;
        match out.status.code() {
            Some(0) => Ok(String::from_utf8_lossy(&out.stdout).into_owned()),
            Some(126 | 127) => Err(MSG_NOT_ADMIN.into()),
            _ => {
                eprintln!("lunaris-server install: {}", String::from_utf8_lossy(&out.stderr).trim());
                Err(MSG_NOT_SET_UP.into())
            }
        }
    }

    pub fn is() -> Option<Is> {
        let out = Command::new("systemctl").args(["show", UNIT, "-p", "LoadState", "-p", "ActiveState"]).stdin(Stdio::null()).output().ok()?;
        unit_is(&String::from_utf8_lossy(&out.stdout))
    }

    pub fn port() -> Option<u16> {
        port_in(&std::fs::read_to_string("/etc/lunaris/server.env").ok()?)
    }

    pub fn switch(on: bool) -> Result<(), String> {
        let systemctl = ["/usr/bin/systemctl", "/bin/systemctl"].into_iter().find(|p| std::path::Path::new(p).exists()).ok_or(MSG_FAILED)?;
        let out = Command::new("pkexec")
            .args([systemctl, if on { "enable" } else { "disable" }, "--now", UNIT])
            .stdin(Stdio::null())
            .output()
            .map_err(|e| {
                eprintln!("pkexec: {e}");
                MSG_FAILED.to_string()
            })?;
        match out.status.code() {
            Some(0) => Ok(()),
            // pkexec: 126 the question was closed, 127 not authorised.
            Some(126 | 127) => Err(MSG_NOT_ADMIN.into()),
            _ => {
                eprintln!("systemctl: {}", String::from_utf8_lossy(&out.stderr).trim());
                Err(if on { MSG_NOT_STARTED } else { MSG_NOT_STOPPED }.into())
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use crate::own_command::{MSG_FAILED, MSG_NOT_ADMIN};
    use std::process::{Command, Stdio};

    const LABEL: &str = "dev.lunaris.server";
    const PLIST: &str = "/Library/LaunchDaemons/dev.lunaris.server.plist";

    /// Lunaris.app/Contents/Helpers/lunaris-server (make-app.sh).
    pub fn bundled() -> Option<PathBuf> {
        let exe = std::env::current_exe().ok()?;
        Some(exe.parent()?.parent()?.join("Helpers").join("lunaris-server"))
    }

    pub fn install(program: &std::path::Path) -> Result<String, String> {
        // The path as an argument: nothing in it is read as script.
        let out = Command::new("/usr/bin/osascript")
            .args(["-e", "on run argv"])
            .args(["-e", "do shell script (quoted form of item 1 of argv) & \" install --show-setup-code\" with administrator privileges"])
            .args(["-e", "end run"])
            .arg(program)
            .stdin(Stdio::null())
            .output()
            .map_err(|_| MSG_NOT_SET_UP)?;
        if out.status.success() {
            return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
        }
        let why = String::from_utf8_lossy(&out.stderr);
        if why.contains("-128") {
            return Err(MSG_NOT_ADMIN.into());
        }
        eprintln!("lunaris-server install: {}", why.trim());
        Err(MSG_NOT_SET_UP.into())
    }

    pub fn is() -> Option<Is> {
        if !std::path::Path::new(PLIST).exists() {
            return None;
        }
        let out = Command::new("/bin/launchctl").args(["print", &format!("system/{LABEL}")]).stdin(Stdio::null()).output().ok()?;
        let said = String::from_utf8_lossy(&out.stdout);
        Some(match (out.status.success(), said.lines().any(|l| l.trim() == "state = running")) {
            (true, true) => Is::On,
            (true, false) => Is::Starting,
            _ => Is::Off,
        })
    }

    pub fn port() -> Option<u16> {
        // Readable for root only: the default port is shown then.
        port_in(&std::fs::read_to_string("/usr/local/etc/lunaris/server.env").ok()?)
    }

    pub fn switch(on: bool) -> Result<(), String> {
        let work = if on {
            format!("/bin/launchctl enable system/{LABEL}; /bin/launchctl bootstrap system {PLIST}")
        } else {
            format!("/bin/launchctl disable system/{LABEL}; /bin/launchctl bootout system/{LABEL}")
        };
        let out = Command::new("/usr/bin/osascript")
            .args(["-e", &format!("do shell script \"{work}\" with administrator privileges")])
            .stdin(Stdio::null())
            .output()
            .map_err(|_| MSG_FAILED)?;
        let why = String::from_utf8_lossy(&out.stderr);
        // -128: the question was closed.
        if why.contains("-128") {
            return Err(MSG_NOT_ADMIN.into());
        }
        if !out.status.success() {
            // launchctl also fails when it already is so: `super::switch` looks.
            eprintln!("launchctl: {}", why.trim());
        }
        Ok(())
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::os::windows::process::CommandExt;
    use windows_service::service::{ServiceAccess, ServiceExitCode, ServiceState};
    use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

    const SERVICE: &str = "LunarisServer";

    /// The installer sets the server up there (agent-installer.nsi).
    pub fn bundled() -> Option<PathBuf> {
        None
    }
    pub fn install(_: &std::path::Path) -> Result<String, String> {
        Err(MSG_NOT_SET_UP.into())
    }

    fn system32(program: &str) -> PathBuf {
        PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join("System32").join(program)
    }

    pub fn is() -> Option<Is> {
        let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT).ok()?;
        let status = manager.open_service(SERVICE, ServiceAccess::QUERY_STATUS).ok()?.query_status().ok()?;
        Some(match status.current_state {
            ServiceState::Running => Is::On,
            ServiceState::StartPending | ServiceState::ContinuePending => Is::Starting,
            // 1077: not started since the computer was.
            ServiceState::Stopped if !matches!(status.exit_code, ServiceExitCode::Win32(0 | 1077)) => Is::Failed,
            _ => Is::Off,
        })
    }

    /// As the server's installer wrote it down (server-installer.nsi).
    pub fn port() -> Option<u16> {
        let out = std::process::Command::new(system32("reg.exe"))
            .args(["query", r"HKLM\Software\Lunaris Server", "/v", "Port", "/reg:64"])
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .output()
            .ok()?;
        String::from_utf8_lossy(&out.stdout).split_whitespace().last()?.parse().ok().filter(|p| *p != 0)
    }

    pub fn switch(on: bool) -> Result<(), String> {
        let sc = system32("sc.exe");
        let sc = sc.display();
        let work = if on {
            format!("{sc} config {SERVICE} start= auto & {sc} start {SERVICE}")
        } else {
            format!("{sc} config {SERVICE} start= demand & {sc} stop {SERVICE}")
        };
        // What came of it is asked of the service by `super::switch`.
        crate::own_command::elevated(&system32("cmd.exe"), &format!("/d /c {work}")).map(|_| ())
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
mod imp {
    use super::*;
    pub fn is() -> Option<Is> {
        None
    }
    pub fn bundled() -> Option<PathBuf> {
        None
    }
    pub fn install(_: &std::path::Path) -> Result<String, String> {
        Err(MSG_NOT_SET_UP.into())
    }
    pub fn port() -> Option<u16> {
        None
    }
    pub fn switch(_: bool) -> Result<(), String> {
        Err(MSG_NOT_THERE.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setup_code_goes_into_the_address() {
        let printed = "Installed\n  Data: /var/lib/lunaris\nsetup-code: 0123456789abcdef\n";
        assert_eq!(setup_code(printed), Some("0123456789abcdef"));
        assert_eq!(setup_code(&printed.replace('\n', "\r")), Some("0123456789abcdef"));
        assert_eq!(setup_code("Existing database kept"), None);
        assert_eq!(setup_code("setup-code: a b\"&c12345"), None);
        assert_eq!(page_address(9000, Some("0123456789abcdef")), "http://localhost:9000/#setup-0123456789abcdef");
        assert_eq!(page_address(8090, None), "http://localhost:8090/");
    }

    #[test]
    fn what_systemd_says_of_the_service() {
        assert_eq!(unit_is("LoadState=loaded\nActiveState=active\n"), Some(Is::On));
        assert_eq!(unit_is("LoadState=loaded\nActiveState=activating\n"), Some(Is::Starting));
        assert_eq!(unit_is("LoadState=loaded\nActiveState=inactive\n"), Some(Is::Off));
        assert_eq!(unit_is("LoadState=loaded\nActiveState=failed\n"), Some(Is::Failed));
        // Not installed, masked, or no systemd at all.
        assert_eq!(unit_is("LoadState=not-found\nActiveState=inactive\n"), None);
        assert_eq!(unit_is("LoadState=masked\nActiveState=inactive\n"), None);
        assert_eq!(unit_is(""), None);
    }

    #[test]
    fn the_port_of_the_settings_file() {
        assert_eq!(port_in("# SERVER_PORT=1\nRUST_LOG=info\n SERVER_PORT=8190\n"), Some(8190));
        assert_eq!(port_in("SERVER_PORT=\"8191\"\n"), Some(8191));
        assert_eq!(port_in("SERVER_PORT=0\n"), None);
        assert_eq!(port_in("SERVER_PORT=x\n"), None);
    }
}
