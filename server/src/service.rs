#![cfg_attr(not(any(target_os = "linux", windows, target_os = "macos")), allow(dead_code))]
//! `lunaris-server install | uninstall | status`: run the server as a system
//! service (systemd on Linux, a Windows service on Windows, a launchd
//! LaunchDaemon on macOS).

const USAGE_INSTALL: &str = "lunaris-server install [--port <port>] [--show-setup-code]";

/// What `--show-setup-code` puts before the code (agent/src/own_server.rs
/// reads it).
#[cfg_attr(windows, allow(dead_code))]
const SETUP_CODE_LINE: &str = "setup-code: ";

/// Parses `--port <n>`. (`--show-setup-code` is `show_setup_code`'s.)
fn parse_port(args: &[String]) -> Result<Option<u16>, String> {
    let mut port = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--port" | "-p" => {
                let v = it.next().ok_or("--port needs a value")?;
                port = Some(v.parse::<u16>().map_err(|_| format!("invalid port: {v}"))?);
            }
            SHOW_CODE => {}
            other => return Err(format!("unknown option: {other}\nusage: {USAGE_INSTALL}")),
        }
    }
    Ok(port)
}

const SHOW_CODE: &str = "--show-setup-code";

/// For the app, which sets the server up for the person at the computer
/// (agent/src/own_server.rs) and opens its page with the code in the
/// address: the code as the last line, when there is one. Never printed
/// without the option.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn show_setup_code(args: &[String], data_dir: &std::path::Path) {
    if args.iter().any(|a| a == SHOW_CODE) {
        if let Ok(code) = std::fs::read_to_string(data_dir.join(crate::setup::CODE_FILE)) {
            println!("{SETUP_CODE_LINE}{}", code.trim());
        }
    }
}

fn default_env_file(port: u16) -> String {
    format!(
        "# Lunaris server settings (KEY=value). Restart the service after editing.\n\
         SERVER_PORT={port}\n\
         # Token agents use to register (generated on first start when unset):\n\
         # LUNARIS_TOKEN=\n\
         # Log level:\n\
         # RUST_LOG=info\n"
    )
}

/// Waits (up to `secs`) for a file the freshly started service writes, then returns it.
fn wait_for_file(path: &std::path::Path, secs: u64) -> Option<String> {
    for _ in 0..secs * 4 {
        if let Ok(s) = std::fs::read_to_string(path) {
            if !s.trim().is_empty() {
                return Some(s.trim().to_string());
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    None
}

fn print_summary(data_dir: &std::path::Path, env_file: &str, port: u16, existing_db: bool) {
    println!();
    println!("Lunaris server is running on port {port} (http://<this-machine>:{port}).");
    println!("  Settings: {env_file}");
    println!("  Data:     {}", data_dir.display());
    // The setup code itself is not printed (terminal output gets copied
    // into tickets and logs): only where it is.
    let code_file = data_dir.join(crate::setup::CODE_FILE);
    if existing_db && !code_file.exists() {
        println!("  Existing database kept; sign in with your current admin account.");
    } else if wait_for_file(&code_file, 15).is_some() {
        println!();
        println!("  First start: open http://<this-machine>:{port} and create the first admin");
        println!("  with the one-time setup code in {}", code_file.display());
        #[cfg(unix)]
        println!("    sudo cat {}", code_file.display());
        #[cfg(windows)]
        println!("  (readable by Administrators only)");
    } else {
        println!("  No setup code yet: when LUNARIS_ADMIN_PASSWORD is set in the settings, sign in");
        println!("  as admin with it; otherwise the code will be in {}.", code_file.display());
    }
    if let Some(token) = wait_for_file(&data_dir.join("server_token.txt"), 5) {
        println!("  Agent token:  {token}");
    }
}

// ───────────────────────────────── Linux (systemd) ─────────────────────────────────

#[cfg(target_os = "linux")]
mod imp {
    use super::*;
    use std::path::Path;
    use std::process::Command;

    const SERVICE: &str = "lunaris-server";
    const UNIT_PATH: &str = "/etc/systemd/system/lunaris-server.service";
    const BIN_PATH: &str = "/usr/local/bin/lunaris-server";
    const CONF_DIR: &str = "/etc/lunaris";
    const ENV_FILE: &str = "/etc/lunaris/server.env";
    const DATA_DIR: &str = "/var/lib/lunaris";
    /// The unit of the lunaris-server .deb (scripts/packaging/linux/make-server-deb.sh).
    const PACKAGE_UNIT: &str = "/usr/lib/systemd/system/lunaris-server.service";

    /// The packaged service is the package manager's: a second unit in /etc
    /// would hide it and run another binary with another user.
    fn refuse_if_packaged(what: &str) -> Result<(), String> {
        if Path::new(PACKAGE_UNIT).exists() {
            return Err(format!(
                "lunaris-server is installed from a package here, which already runs the \
                 `{SERVICE}` service; {what} (settings: {ENV_FILE}, data: {DATA_DIR})"
            ));
        }
        Ok(())
    }

    pub fn unit_file() -> String {
        format!(
            "[Unit]\n\
             Description=Lunaris remote desktop server\n\
             Documentation=https://github.com/collyn/lunaris\n\
             After=network-online.target\n\
             Wants=network-online.target\n\
             \n\
             [Service]\n\
             ExecStart={BIN_PATH} run\n\
             EnvironmentFile=-{ENV_FILE}\n\
             Environment=LUNARIS_DATA_DIR={DATA_DIR}\n\
             DynamicUser=yes\n\
             StateDirectory=lunaris\n\
             StateDirectoryMode=0700\n\
             AmbientCapabilities=CAP_NET_BIND_SERVICE\n\
             NoNewPrivileges=yes\n\
             ProtectSystem=strict\n\
             ProtectHome=yes\n\
             PrivateTmp=yes\n\
             Restart=always\n\
             RestartSec=3\n\
             \n\
             [Install]\n\
             WantedBy=multi-user.target\n"
        )
    }

    fn require_root() -> Result<(), String> {
        if unsafe { libc::geteuid() } != 0 {
            return Err("this command needs root: run it with sudo".into());
        }
        if !Path::new("/run/systemd/system").exists() {
            return Err("systemd is not running on this machine; run `lunaris-server` directly \
                        (or use the Docker image) instead"
                .into());
        }
        Ok(())
    }

    fn systemctl(args: &[&str]) -> Result<(), String> {
        let status = Command::new("systemctl")
            .args(args)
            .status()
            .map_err(|e| format!("systemctl: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("`systemctl {}` failed", args.join(" ")))
        }
    }

    fn env_port() -> Option<u16> {
        std::fs::read_to_string(ENV_FILE).ok()?.lines().find_map(|l| {
            l.trim().strip_prefix("SERVER_PORT=").and_then(|v| v.trim().parse().ok())
        })
    }

    pub fn install(args: &[String]) -> Result<(), String> {
        let port_arg = parse_port(args)?;
        refuse_if_packaged("change the port in the settings and run `systemctl restart lunaris-server`")?;
        require_root()?;

        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        if exe != Path::new(BIN_PATH) {
            // Copy to a temp name and rename, so upgrading a running binary works.
            let tmp = format!("{BIN_PATH}.new");
            std::fs::copy(&exe, &tmp).map_err(|e| format!("copy to {tmp}: {e}"))?;
            std::fs::rename(&tmp, BIN_PATH).map_err(|e| format!("install {BIN_PATH}: {e}"))?;
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(BIN_PATH, std::fs::Permissions::from_mode(0o755))
                .map_err(|e| e.to_string())?;
        }

        std::fs::create_dir_all(CONF_DIR).map_err(|e| format!("{CONF_DIR}: {e}"))?;
        if !Path::new(ENV_FILE).exists() {
            std::fs::write(ENV_FILE, default_env_file(port_arg.unwrap_or(8090)))
                .map_err(|e| format!("{ENV_FILE}: {e}"))?;
        } else if let Some(p) = port_arg {
            let text = std::fs::read_to_string(ENV_FILE).unwrap_or_default();
            let mut lines: Vec<String> = text
                .lines()
                .filter(|l| !l.trim().starts_with("SERVER_PORT="))
                .map(String::from)
                .collect();
            lines.push(format!("SERVER_PORT={p}"));
            std::fs::write(ENV_FILE, lines.join("\n") + "\n").map_err(|e| e.to_string())?;
        }

        std::fs::write(UNIT_PATH, unit_file()).map_err(|e| format!("{UNIT_PATH}: {e}"))?;
        let existing_db = Path::new(DATA_DIR).join("lunaris.db").exists();
        systemctl(&["daemon-reload"])?;
        systemctl(&["enable", SERVICE])?;
        // Updates from the web page (self_update.rs): a root service that a
        // request in the data folder starts.
        let units = std::fs::write(crate::self_update::SERVICE_UPDATE_UNIT, crate::self_update::service_update_unit(BIN_PATH))
            .and_then(|_| std::fs::write(crate::self_update::SERVICE_PATH_UNIT, crate::self_update::service_path_unit()));
        match units {
            Ok(()) => {
                let _ = systemctl(&["daemon-reload"]);
                let _ = systemctl(&["enable", "--now", "lunaris-server-update.path"]);
            }
            Err(e) => eprintln!("lunaris-server: the update service could not be written ({e}); updates from the web page stay off."),
        }
        systemctl(&["restart", SERVICE])?;
        // A server run by hand here: the service takes over its data when it
        // has no account yet (takeover.rs), also from where this was run.
        let mut extra: Vec<std::path::PathBuf> = std::env::current_dir().into_iter().collect();
        extra.extend(exe.parent().map(Path::to_path_buf));
        let existing_db = match crate::takeover::take_over(Path::new(DATA_DIR), &extra) {
            Ok(true) => {
                systemctl(&["start", SERVICE])?;
                true
            }
            Ok(false) => existing_db,
            Err(e) => {
                eprintln!("Could not take over the server run by hand: {e}");
                let _ = systemctl(&["start", SERVICE]);
                existing_db
            }
        };

        println!("Installed {BIN_PATH} and the `{SERVICE}` systemd service (starts at boot).");
        print_summary(Path::new(DATA_DIR), ENV_FILE, env_port().unwrap_or(8090), existing_db);
        println!();
        println!("Manage it with: systemctl status|restart|stop {SERVICE}   (logs: journalctl -u {SERVICE})");
        show_setup_code(args, Path::new(DATA_DIR));
        Ok(())
    }

    pub fn uninstall(args: &[String]) -> Result<(), String> {
        let purge = args.iter().any(|a| a == "--purge");
        refuse_if_packaged("remove it with `apt remove lunaris-server` (`apt purge` also deletes the data)")?;
        require_root()?;
        let _ = systemctl(&["disable", "--now", SERVICE, "lunaris-server-update.path"]);
        let _ = std::fs::remove_file(UNIT_PATH);
        let _ = std::fs::remove_file(crate::self_update::SERVICE_PATH_UNIT);
        let _ = std::fs::remove_file(crate::self_update::SERVICE_UPDATE_UNIT);
        let _ = systemctl(&["daemon-reload"]);
        let _ = std::fs::remove_file(BIN_PATH);
        if purge {
            // DynamicUser keeps the real directory under /var/lib/private.
            let _ = std::fs::remove_dir_all("/var/lib/private/lunaris");
            let _ = std::fs::remove_file(DATA_DIR);
            let _ = std::fs::remove_dir_all(DATA_DIR);
            let _ = std::fs::remove_dir_all(CONF_DIR);
            println!("Removed the service, {BIN_PATH}, {CONF_DIR} and all data.");
        } else {
            println!("Removed the service and {BIN_PATH}.");
            println!("Kept settings ({CONF_DIR}) and data ({DATA_DIR}); add --purge to delete them.");
        }
        Ok(())
    }

    pub fn status() -> Result<(), String> {
        let _ = Command::new("systemctl").args(["status", "--no-pager", SERVICE]).status();
        Ok(())
    }
}

// ───────────────────────────────── Windows (SCM) ─────────────────────────────────

#[cfg(windows)]
pub mod imp {
    use super::*;
    use std::ffi::{OsStr, OsString};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::time::Duration;
    use windows_service::{
        define_windows_service,
        service::{
            ServiceAccess, ServiceControl, ServiceControlAccept, ServiceErrorControl,
            ServiceExitCode, ServiceInfo, ServiceStartType, ServiceState, ServiceStatus,
            ServiceType,
        },
        service_control_handler::{self, ServiceControlHandlerResult},
        service_dispatcher,
        service_manager::{ServiceManager, ServiceManagerAccess},
    };

    const SERVICE: &str = "LunarisServer";
    const DISPLAY: &str = "Lunaris Server";
    const FIREWALL_RULE: &str = "Lunaris Server";

    /// `%ProgramData%\Lunaris`: the agent's service folder, where older
    /// servers kept their data too.
    fn shared_dir() -> PathBuf {
        let base = std::env::var_os("ProgramData").unwrap_or_else(|| "C:\\ProgramData".into());
        Path::new(&base).join("Lunaris")
    }

    /// `%ProgramData%\Lunaris\Server`: the server's own folder.
    pub fn data_dir() -> PathBuf {
        shared_dir().join("Server")
    }

    /// Makes the data folder for SYSTEM and Administrators only (refusing a
    /// link) and moves an older server's files into it from the shared
    /// folder (`paths::SERVER_FILES` only, never the agent's). The service
    /// must not be running (its database would be open). Returns the folder
    /// and the names moved.
    pub fn prepare_data_dir() -> Result<(PathBuf, Vec<String>), String> {
        let shared = shared_dir();
        // The parent: whoever controls it could swap the server's folder.
        // Locked as the agent's service locks it, unless it already is.
        if !crate::win_acl::is_locked_dir(&shared) {
            crate::win_acl::secure_dir(&shared)?;
        }
        let dir = data_dir();
        crate::win_acl::secure_dir(&dir)?;
        let moved = crate::paths::move_server_files(&shared, &dir, crate::win_acl::owned_by_admins);
        if !moved.is_empty() {
            // Moved files keep their old permissions: reset them.
            crate::win_acl::secure_dir(&dir)?;
        }
        Ok((dir, moved))
    }

    /// `lunaris-server prepare-data-dir` (server-installer.nsi, with the
    /// service stopped).
    pub fn prepare_data_dir_command() -> Result<(), String> {
        let (dir, moved) = prepare_data_dir()?;
        println!("Data folder: {}", dir.display());
        if !moved.is_empty() {
            println!("Moved from {}: {}", shared_dir().display(), moved.join(", "));
        }
        Ok(())
    }

    fn install_dir() -> PathBuf {
        let base = std::env::var_os("ProgramFiles").unwrap_or_else(|| "C:\\Program Files".into());
        Path::new(&base).join("Lunaris")
    }

    fn scm_err(e: windows_service::Error) -> String {
        format!("{e} (run this from an elevated Administrator prompt)")
    }

    fn env_port(env_file: &Path) -> Option<u16> {
        std::fs::read_to_string(env_file).ok()?.lines().find_map(|l| {
            l.trim().strip_prefix("SERVER_PORT=").and_then(|v| v.trim().parse().ok())
        })
    }

    fn stop_and_wait(service: &windows_service::service::Service) {
        if let Ok(s) = service.query_status() {
            if s.current_state != ServiceState::Stopped {
                let _ = service.stop();
                for _ in 0..40 {
                    std::thread::sleep(Duration::from_millis(250));
                    if matches!(service.query_status(), Ok(s) if s.current_state == ServiceState::Stopped) {
                        break;
                    }
                }
            }
        }
    }

    fn netsh(args: &[&str]) {
        let _ = std::process::Command::new("netsh")
            .args(args)
            .stdout(std::process::Stdio::null())
            .status();
    }

    pub fn install(args: &[String]) -> Result<(), String> {
        let port_arg = parse_port(args)?;
        let manager = ServiceManager::local_computer(
            None::<&str>,
            ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE,
        )
        .map_err(scm_err)?;

        // Stop an existing installation first so its binary can be replaced.
        let existing = manager
            .open_service(SERVICE, ServiceAccess::QUERY_STATUS | ServiceAccess::STOP | ServiceAccess::START)
            .ok();
        if let Some(svc) = &existing {
            stop_and_wait(svc);
        }

        let dir = install_dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let bin = dir.join("lunaris-server.exe");
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        if exe != bin {
            std::fs::copy(&exe, &bin).map_err(|e| format!("copy to {}: {e}", bin.display()))?;
        }

        let (data, moved) = prepare_data_dir()?;
        if !moved.is_empty() {
            println!("Moved the server's data from {} to {}: {}", shared_dir().display(), data.display(), moved.join(", "));
        }
        let env_file = data.join("server.env");
        if !env_file.exists() {
            std::fs::write(&env_file, default_env_file(port_arg.unwrap_or(8090)))
                .map_err(|e| e.to_string())?;
        } else if let Some(p) = port_arg {
            let text = std::fs::read_to_string(&env_file).unwrap_or_default();
            let mut lines: Vec<String> = text
                .lines()
                .filter(|l| !l.trim().starts_with("SERVER_PORT="))
                .map(String::from)
                .collect();
            lines.push(format!("SERVER_PORT={p}"));
            std::fs::write(&env_file, lines.join("\r\n") + "\r\n").map_err(|e| e.to_string())?;
        }

        let service = match existing {
            Some(svc) => svc,
            None => {
                let info = ServiceInfo {
                    name: OsString::from(SERVICE),
                    display_name: OsString::from(DISPLAY),
                    service_type: ServiceType::OWN_PROCESS,
                    start_type: ServiceStartType::AutoStart,
                    error_control: ServiceErrorControl::Normal,
                    executable_path: bin.clone(),
                    launch_arguments: vec![OsString::from("service")],
                    dependencies: vec![],
                    account_name: None, // LocalSystem
                    account_password: None,
                };
                let svc = manager
                    .create_service(&info, ServiceAccess::CHANGE_CONFIG | ServiceAccess::START)
                    .map_err(scm_err)?;
                let _ = svc.set_description("Lunaris remote desktop server (web UI, accounts, signaling)");
                svc
            }
        };

        let program = format!("program={}", bin.display());
        netsh(&["advfirewall", "firewall", "delete", "rule", &format!("name={FIREWALL_RULE}")]);
        netsh(&[
            "advfirewall", "firewall", "add", "rule", &format!("name={FIREWALL_RULE}"),
            "dir=in", "action=allow", &program, "enable=yes",
        ]);

        let existing_db = data.join("lunaris.db").exists();
        service.start(&[] as &[&OsStr]).map_err(scm_err)?;

        println!("Installed {} and the `{SERVICE}` Windows service (starts at boot).", bin.display());
        print_summary(&data, &env_file.display().to_string(), env_port(&env_file).unwrap_or(8090), existing_db);
        println!();
        println!("Logs: {}", data.join("server.log").display());
        Ok(())
    }

    pub fn uninstall(args: &[String]) -> Result<(), String> {
        let purge = args.iter().any(|a| a == "--purge");
        let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)
            .map_err(scm_err)?;
        if let Ok(svc) = manager.open_service(
            SERVICE,
            ServiceAccess::QUERY_STATUS | ServiceAccess::STOP | ServiceAccess::DELETE,
        ) {
            stop_and_wait(&svc);
            svc.delete().map_err(scm_err)?;
        }
        netsh(&["advfirewall", "firewall", "delete", "rule", &format!("name={FIREWALL_RULE}")]);
        let _ = std::fs::remove_dir_all(install_dir());
        if purge {
            // The server's own folder only: the agent's files are in the
            // folder above it.
            let _ = std::fs::remove_dir_all(data_dir());
            println!("Removed the service, program files and the server's data ({}).", data_dir().display());
        } else {
            println!("Removed the service and program files.");
            println!("Kept settings and data in {}; add --purge to delete them.", data_dir().display());
        }
        Ok(())
    }

    pub fn status() -> Result<(), String> {
        let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)
            .map_err(scm_err)?;
        match manager.open_service(SERVICE, ServiceAccess::QUERY_STATUS) {
            Ok(svc) => {
                let s = svc.query_status().map_err(scm_err)?;
                println!("{SERVICE}: {:?}", s.current_state);
            }
            Err(_) => println!("{SERVICE} is not installed."),
        }
        Ok(())
    }

    // ── Running under the Service Control Manager ──

    define_windows_service!(ffi_service_main, service_main);

    /// Entry point for `lunaris-server service` (what the SCM launches).
    pub fn run_dispatcher() -> Result<(), String> {
        service_dispatcher::start(SERVICE, ffi_service_main).map_err(|e| {
            format!("{e} — `service` is started by Windows; use `lunaris-server install` instead")
        })
    }

    fn service_main(_args: Vec<OsString>) {
        let _ = run_service();
    }

    /// Where the service says why it did not start when its data folder
    /// can't be used (its own log is in that folder), for SYSTEM and
    /// Administrators only, as the agent's service does.
    fn record_startup_error(message: &str) {
        let base = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        let path = Path::new(&base).join("Temp").join("LunarisServer-error.log");
        let _ = crate::win_acl::write_private(&path, format!("Lunaris server service did not start: {message}\r\n").as_bytes());
    }

    fn run_service() -> windows_service::Result<()> {
        let (data, moved) = match prepare_data_dir() {
            Ok(prepared) => prepared,
            Err(e) => {
                record_startup_error(&e);
                return Ok(());
            }
        };
        if std::env::var_os("LUNARIS_DATA_DIR").is_none() {
            std::env::set_var("LUNARIS_DATA_DIR", &data);
        }
        crate::paths::load_env_file(&data.join("server.env"));
        crate::init_logging(Some(&data.join("server.log")));
        if !moved.is_empty() {
            tracing::info!("Moved the server's data from {:?} to {:?}: {}", shared_dir(), data, moved.join(", "));
        }

        let stop = Arc::new(tokio::sync::Notify::new());
        let stop_handler = stop.clone();
        let status_handle = service_control_handler::register(SERVICE, move |control| match control {
            ServiceControl::Stop | ServiceControl::Shutdown => {
                stop_handler.notify_one();
                ServiceControlHandlerResult::NoError
            }
            ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
            _ => ServiceControlHandlerResult::NotImplemented,
        })?;

        let set = |state, accept, code| {
            let _ = status_handle.set_service_status(ServiceStatus {
                service_type: ServiceType::OWN_PROCESS,
                current_state: state,
                controls_accepted: accept,
                exit_code: ServiceExitCode::Win32(code),
                checkpoint: 0,
                wait_hint: Duration::from_secs(10),
                process_id: None,
            });
        };
        set(
            ServiceState::Running,
            ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN,
            0,
        );

        let code = match tokio::runtime::Runtime::new() {
            Ok(rt) => match rt.block_on(crate::run_server(async move { stop.notified().await })) {
                Ok(()) => 0,
                Err(e) => {
                    tracing::error!("Server stopped with an error: {e}");
                    1
                }
            },
            Err(e) => {
                tracing::error!("Cannot start the async runtime: {e}");
                1
            }
        };
        set(ServiceState::Stopped, ServiceControlAccept::empty(), code);
        Ok(())
    }
}

// ───────────────────────────────── macOS (launchd) ─────────────────────────────────

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use std::path::Path;
    use std::process::Command;

    pub(crate) const LABEL: &str = "dev.lunaris.server";
    const PLIST_PATH: &str = "/Library/LaunchDaemons/dev.lunaris.server.plist";
    const BIN_PATH: &str = "/usr/local/bin/lunaris-server";
    const CONF_DIR: &str = "/usr/local/etc/lunaris";
    const ENV_FILE: &str = "/usr/local/etc/lunaris/server.env";
    const DATA_DIR: &str = "/Library/Application Support/Lunaris Server";
    const LOG_FILE: &str = "/Library/Logs/lunaris-server.log";

    /// The LaunchDaemon: started at boot, kept running, its settings file
    /// read by the server itself (`LUNARIS_ENV_FILE`; launchd has no
    /// EnvironmentFile).
    pub fn plist() -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{BIN_PATH}</string>
        <string>run</string>
    </array>
    <key>EnvironmentVariables</key>
    <dict>
        <key>LUNARIS_DATA_DIR</key>
        <string>{DATA_DIR}</string>
        <key>LUNARIS_ENV_FILE</key>
        <string>{ENV_FILE}</string>
    </dict>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <true/>
    <key>ThrottleInterval</key>
    <integer>3</integer>
    <key>StandardOutPath</key>
    <string>{LOG_FILE}</string>
    <key>StandardErrorPath</key>
    <string>{LOG_FILE}</string>
</dict>
</plist>
"#
        )
    }

    fn require_root() -> Result<(), String> {
        if unsafe { libc::geteuid() } != 0 {
            return Err("this command needs root: run it with sudo".into());
        }
        Ok(())
    }

    fn launchctl(args: &[&str]) -> Result<(), String> {
        let out = Command::new("/bin/launchctl").args(args).output().map_err(|e| format!("launchctl: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            Err(format!("`launchctl {}` failed: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()))
        }
    }

    fn env_port() -> Option<u16> {
        std::fs::read_to_string(ENV_FILE).ok()?.lines().find_map(|l| {
            l.trim().strip_prefix("SERVER_PORT=").and_then(|v| v.trim().parse().ok())
        })
    }

    pub fn install(args: &[String]) -> Result<(), String> {
        use std::os::unix::fs::PermissionsExt;
        let port_arg = parse_port(args)?;
        require_root()?;

        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        if exe != Path::new(BIN_PATH) {
            std::fs::create_dir_all("/usr/local/bin").map_err(|e| format!("/usr/local/bin: {e}"))?;
            let tmp = format!("{BIN_PATH}.new");
            std::fs::copy(&exe, &tmp).map_err(|e| format!("copy to {tmp}: {e}"))?;
            // The copy keeps the mark of a download, with which launchd may
            // not start it. (Without the mark this fails: nothing to do.)
            let _ = Command::new("/usr/bin/xattr").args(["-d", "com.apple.quarantine", &tmp]).output();
            std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
            std::fs::rename(&tmp, BIN_PATH).map_err(|e| format!("install {BIN_PATH}: {e}"))?;
        }

        std::fs::create_dir_all(CONF_DIR).map_err(|e| format!("{CONF_DIR}: {e}"))?;
        if !Path::new(ENV_FILE).exists() {
            std::fs::write(ENV_FILE, default_env_file(port_arg.unwrap_or(8090))).map_err(|e| format!("{ENV_FILE}: {e}"))?;
        } else if let Some(p) = port_arg {
            let text = std::fs::read_to_string(ENV_FILE).unwrap_or_default();
            let mut lines: Vec<String> =
                text.lines().filter(|l| !l.trim().starts_with("SERVER_PORT=")).map(String::from).collect();
            lines.push(format!("SERVER_PORT={p}"));
            std::fs::write(ENV_FILE, lines.join("\n") + "\n").map_err(|e| e.to_string())?;
        }
        // The settings may hold secrets (LUNARIS_ADMIN_PASSWORD): root only.
        let _ = std::fs::set_permissions(ENV_FILE, std::fs::Permissions::from_mode(0o600));
        std::fs::create_dir_all(DATA_DIR).map_err(|e| format!("{DATA_DIR}: {e}"))?;
        std::fs::set_permissions(DATA_DIR, std::fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;

        std::fs::write(PLIST_PATH, plist()).map_err(|e| format!("{PLIST_PATH}: {e}"))?;
        std::fs::set_permissions(PLIST_PATH, std::fs::Permissions::from_mode(0o644)).map_err(|e| e.to_string())?;
        let existing_db = Path::new(DATA_DIR).join("lunaris.db").exists();
        // Replaced if it was loaded, then started.
        let _ = launchctl(&["bootout", &format!("system/{LABEL}")]);
        launchctl(&["bootstrap", "system", PLIST_PATH])?;
        println!("Installed {BIN_PATH} and the `{LABEL}` LaunchDaemon (starts at boot).");
        print_summary(Path::new(DATA_DIR), ENV_FILE, env_port().unwrap_or(8090), existing_db);
        println!();
        println!("Manage it with: sudo launchctl kickstart -k system/{LABEL} (restart), sudo lunaris-server status");
        println!("Log: {LOG_FILE}");
        show_setup_code(args, Path::new(DATA_DIR));
        Ok(())
    }

    pub fn uninstall(args: &[String]) -> Result<(), String> {
        let purge = args.iter().any(|a| a == "--purge");
        require_root()?;
        let _ = launchctl(&["bootout", &format!("system/{LABEL}")]);
        let _ = std::fs::remove_file(PLIST_PATH);
        let _ = std::fs::remove_file(BIN_PATH);
        if purge {
            let _ = std::fs::remove_dir_all(DATA_DIR);
            let _ = std::fs::remove_dir_all(CONF_DIR);
            let _ = std::fs::remove_file(LOG_FILE);
            println!("Removed the service, {BIN_PATH}, {CONF_DIR} and all data.");
        } else {
            println!("Removed the service and {BIN_PATH}.");
            println!("Kept settings ({CONF_DIR}) and data ({DATA_DIR}); add --purge to delete them.");
        }
        Ok(())
    }

    pub fn status() -> Result<(), String> {
        let _ = Command::new("/bin/launchctl").args(["print", &format!("system/{LABEL}")]).status();
        Ok(())
    }
}

// ───────────────────────────────── Other platforms ─────────────────────────────────

#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
mod imp {
    pub fn install(_: &[String]) -> Result<(), String> {
        Err("installing as a service is supported on Linux (systemd), Windows and macOS".into())
    }
    pub fn uninstall(_: &[String]) -> Result<(), String> {
        install(&[])
    }
    pub fn status() -> Result<(), String> {
        install(&[])
    }
}

pub use imp::{install, status, uninstall};
#[cfg(windows)]
pub use imp::{prepare_data_dir, prepare_data_dir_command, run_dispatcher};

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn unit_file_runs_the_installed_binary() {
        let unit = super::imp::unit_file();
        assert!(unit.contains("ExecStart=/usr/local/bin/lunaris-server run"));
        assert!(unit.contains("Environment=LUNARIS_DATA_DIR=/var/lib/lunaris"));
        assert!(unit.contains("StateDirectory=lunaris"));
    }

    #[test]
    fn parses_port_option() {
        assert_eq!(super::parse_port(&["--port".into(), "9000".into()]), Ok(Some(9000)));
        assert_eq!(super::parse_port(&[]), Ok(None));
        assert_eq!(super::parse_port(&["--show-setup-code".into(), "--port".into(), "9000".into()]), Ok(Some(9000)));
        assert!(super::parse_port(&["--bogus".into()]).is_err());
    }
}
