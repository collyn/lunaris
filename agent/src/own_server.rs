//! The Lunaris server installed on this computer, for the app: whether
//! there is one, whether it runs, and turning it on or off. The server is a
//! program and a service of its own (server/src/service.rs): systemd's
//! `lunaris-server`, the Windows service `LunarisServer`, the LaunchDaemon
//! `dev.lunaris.server`. Reading asks nobody; a change is made by the
//! system's own tool, after its question for an administrator.
//!
//! Off is stopped, and not started with the computer either; its data and
//! settings stay.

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
    use std::path::PathBuf;
    use windows_service::service::{ServiceAccess, ServiceExitCode, ServiceState};
    use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

    const SERVICE: &str = "LunarisServer";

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
