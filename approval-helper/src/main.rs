#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! `lunaris-approval-helper`: the optional tray program of the person at a
//! computer whose Lunaris agent runs as a daemon (the Windows service; on
//! Linux `--cli`, e.g. a systemd user service), which cannot show anything
//! itself. It runs no agent: it connects to the agent's local channel (the
//! approval-channel crate), tries again every few seconds while there is
//! none, and shows the agent's "accept this connection?" questions,
//! sending the answers back. Without it the agent works the same, only the
//! password lets anyone in.
//!
//! Needs Qt 6 (Gui, Qml, Quick, QuickControls2, Widgets, Qt.labs.platform);
//! the agent needs none of it. Started at login: on Windows by the agent's
//! installer for every user (HKLM Run value `LunarisAgentApproval`); on
//! Linux by `lunaris-approval-helper.desktop` in /etc/xdg/autostart. It
//! exits at once where there is nothing to answer for (no agent service on
//! Windows, no desktop session on Linux) and starts Qt only once an agent
//! lets it answer. On Windows it must be in the agent's folder: the agent
//! only lets a helper from its own folder answer.

mod bridge;
mod helper;
mod launch;
mod pending;
mod permissions;
mod tray;

/// Started with `--join`: the "Join a server" window is shown at once, with
/// or without an agent that runs.
pub static JOIN_WANTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Where this program is inside Lunaris.app on macOS: a hidden app of its
/// own (scripts/packaging/macos/make-app.sh).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const MENU_APP: &str = "Lunaris Menu.app";

/// macOS: the Lunaris.app around this program
/// (`<app>/Contents/Helpers/Lunaris Menu.app/Contents/MacOS/<exe>`).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn outer_app(exe: &std::path::Path) -> Option<std::path::PathBuf> {
    let menu = exe.ancestors().nth(3).filter(|m| m.file_name().is_some_and(|n| n == MENU_APP))?;
    let helpers = menu.parent().filter(|h| h.file_name().is_some_and(|n| n == "Helpers"))?;
    let contents = helpers.parent().filter(|c| c.file_name().is_some_and(|n| n == "Contents"))?;
    Some(contents.parent()?.to_path_buf())
}

/// lunaris-agent of this program: beside it, on macOS in the app around it.
fn agent_of(exe: &std::path::Path) -> std::path::PathBuf {
    match outer_app(exe) {
        Some(app) => app.join("Contents/MacOS/lunaris-agent"),
        None => exe.with_file_name("lunaris-agent"),
    }
}

/// macOS: to 0.12 this program was Lunaris.app's own
/// (Contents/MacOS/lunaris-approval-helper), and the login start and the
/// update of those versions start it there still: a link to its place now.
/// Started through the link macOS takes it for Lunaris itself (an icon in
/// the Dock, and a click on Lunaris came to it instead of opening the
/// window, 2026-12-29): it starts again from its own place.
#[cfg(target_os = "macos")]
fn from_its_own_place() {
    use std::os::unix::process::CommandExt;
    let Ok(exe) = std::env::current_exe() else { return };
    let Ok(real) = exe.canonicalize() else { return };
    if outer_app(&exe).is_none() && outer_app(&real).is_some() {
        let e = std::process::Command::new(&real).args(std::env::args_os().skip(1)).exec();
        eprintln!("{}: {e}", real.display());
    }
}

/// macOS: Lunaris.app is made the program of lunaris:// links when another
/// one is: the viewer was an app of its own to 0.12 (dev.lunaris.viewer
/// inside this one, dev.lunaris.client in Applications to 0.10), and Launch
/// Services keeps the one it knew.
#[cfg(target_os = "macos")]
fn register_app() {
    const LSREGISTER: &str =
        "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";
    let Some(app) = std::env::current_exe().ok().as_deref().and_then(outer_app) else { return };
    if launch_services::default_handler("lunaris").as_deref() == Some(APP_ID) {
        return;
    }
    match std::process::Command::new(LSREGISTER).arg("-f").arg(&app).status() {
        Ok(s) if s.success() => tracing::info!("Registered: {}", app.display()),
        Ok(s) => tracing::warn!("lsregister {} exited with {}", app.display(), s),
        Err(e) => tracing::warn!("lsregister {}: {}", app.display(), e),
    }
    let status = launch_services::set_default_handler("lunaris", APP_ID);
    tracing::info!("lunaris:// links: {} (status {})", APP_ID, status);
}

/// macOS: started by the Lunaris app as it opened (`--with-app`,
/// client-qml/src/mac_app.rs). The icon that launchd starts at login is
/// started by launchd (nothing when it is there): true, and this one ends.
#[cfg(target_os = "macos")]
fn icon_is_launchds() -> bool {
    let Some(home) = std::env::var_os("HOME") else { return false };
    let Ok(meta) = std::fs::metadata(&home) else { return false };
    let job = format!("gui/{}/com.lunaris.approval-helper", std::os::unix::fs::MetadataExt::uid(&meta));
    std::process::Command::new("/bin/launchctl").args(["kickstart", &job]).output().is_ok_and(|o| o.status.success())
}

/// Whether the login start of the agent (its LaunchAgent, which runs
/// `current`) should move to the agent beside this program (`own`), a
/// Lunaris.app put in /Applications or ~/Applications (`home`): another
/// Lunaris.app, older (`current_version`) or gone, still started at login
/// after a newer one was installed elsewhere (2026-12-15: 0.11.0 in
/// /Applications, the agent still the one of ~/Applications). Never for an
/// app run from anywhere else (a build or test folder), nor between two of
/// the same version (no going back and forth).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn login_start_moves(
    own: &std::path::Path,
    own_version: &str,
    current: &std::path::Path,
    current_version: Option<&str>,
    home: &std::path::Path,
) -> bool {
    use std::path::Path;
    if own == current {
        return false;
    }
    // own: <dir>/Lunaris.app/Contents/MacOS/lunaris-agent
    let installed = own
        .ancestors()
        .nth(4)
        .is_some_and(|dir| dir == Path::new("/Applications") || dir == home.join("Applications"));
    if !installed {
        return false;
    }
    let parse = |v: &str| -> Option<Vec<u64>> { v.trim().split('.').map(|n| n.parse().ok()).collect() };
    match current_version.and_then(parse) {
        None => true,
        Some(theirs) => parse(own_version).is_some_and(|ours| ours > theirs),
    }
}

/// macOS: the agent's LaunchAgent (written when this computer joined a
/// server) moves to this Lunaris.app's agent when it named an older one
/// ([`login_start_moves`]): `lunaris-agent set autostart on` of this app
/// writes both LaunchAgents for it and starts its agent in place of the old
/// one. Nothing when the computer was never added (no LaunchAgent).
#[cfg(target_os = "macos")]
fn adopt_login_start() {
    let Ok(exe) = std::env::current_exe() else { return };
    let own = agent_of(&exe);
    let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) else { return };
    let plist = home.join("Library/LaunchAgents/com.lunaris.agent.plist");
    if !plist.exists() || !own.exists() {
        return;
    }
    let Ok(out) = std::process::Command::new("/usr/bin/plutil")
        .args(["-extract", "ProgramArguments.0", "raw", "-o", "-"])
        .arg(&plist)
        .output()
    else {
        return;
    };
    let current = std::path::PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    if !out.status.success() || current.as_os_str().is_empty() {
        return;
    }
    // <app>/Contents/MacOS/lunaris-agent -> <app>/Contents/Info.plist
    let current_version = current.parent().and_then(|m| m.parent()).and_then(|contents| {
        let o = std::process::Command::new("/usr/bin/plutil")
            .args(["-extract", "CFBundleShortVersionString", "raw", "-o", "-"])
            .arg(contents.join("Info.plist"))
            .output()
            .ok()?;
        o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
    });
    let current_version = if current.exists() { current_version } else { None };
    if !login_start_moves(&own, env!("CARGO_PKG_VERSION"), &current, current_version.as_deref(), &home) {
        return;
    }
    tracing::info!(
        "The agent started at login was {} ({:?}): now this app's, {} ({})",
        current.display(),
        current_version,
        own.display(),
        env!("CARGO_PKG_VERSION")
    );
    match std::process::Command::new(&own).args(["set", "autostart", "on"]).output() {
        Ok(o) if o.status.success() => tracing::info!("{}", String::from_utf8_lossy(&o.stdout).trim()),
        Ok(o) => tracing::warn!("lunaris-agent set autostart on: {}", String::from_utf8_lossy(&o.stderr).trim()),
        Err(e) => tracing::warn!("{}: {}", own.display(), e),
    }
}

/// macOS: Lunaris opened after "Stop sharing this Mac" (qt_app.cpp, which
/// took the agent's LaunchAgent out of launchd until the next login): the
/// agent is started again. Nothing when this Mac was never added (no
/// LaunchAgent) or the agent's job is there.
#[cfg(target_os = "macos")]
fn share_again() {
    let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) else { return };
    let plist = home.join("Library/LaunchAgents/com.lunaris.agent.plist");
    if !plist.exists() {
        return;
    }
    // This user's (the LaunchAgent is theirs: written by their agent).
    let Ok(meta) = std::fs::metadata(&home) else { return };
    let domain = format!("gui/{}", std::os::unix::fs::MetadataExt::uid(&meta));
    let loaded = std::process::Command::new("/bin/launchctl")
        .args(["print", &format!("{domain}/com.lunaris.agent")])
        .output()
        .is_ok_and(|o| o.status.success());
    if loaded {
        return;
    }
    match std::process::Command::new("/bin/launchctl").args(["bootstrap", &domain]).arg(&plist).output() {
        Ok(o) if o.status.success() => tracing::info!("The agent was stopped: started again"),
        Ok(o) => tracing::warn!("launchctl bootstrap com.lunaris.agent: {}", String::from_utf8_lossy(&o.stderr).trim()),
        Err(e) => tracing::warn!("launchctl: {}", e),
    }
}

/// Lunaris.app's bundle id (scripts/packaging/macos/Info.plist.in).
#[cfg(target_os = "macos")]
const APP_ID: &str = "dev.lunaris.agent";

/// Launch Services' handler of a URL scheme, by bundle id.
#[cfg(target_os = "macos")]
mod launch_services {
    use std::ffi::c_void;
    type CFStringRef = *const c_void;
    const UTF8: u32 = 0x0800_0100;

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFStringCreateWithBytes(alloc: *const c_void, bytes: *const u8, len: isize, encoding: u32, external: u8) -> CFStringRef;
        fn CFStringGetCString(s: CFStringRef, buffer: *mut u8, size: isize, encoding: u32) -> u8;
        fn CFRelease(p: *const c_void);
    }
    #[link(name = "CoreServices", kind = "framework")]
    extern "C" {
        fn LSCopyDefaultHandlerForURLScheme(scheme: CFStringRef) -> CFStringRef;
        fn LSSetDefaultHandlerForURLScheme(scheme: CFStringRef, handler: CFStringRef) -> i32;
    }

    /// A CFString of `s`, released when dropped.
    struct Text(CFStringRef);
    impl Text {
        fn new(s: &str) -> Option<Self> {
            // SAFETY: the bytes are valid UTF-8 for their length.
            let r = unsafe { CFStringCreateWithBytes(std::ptr::null(), s.as_ptr(), s.len() as isize, UTF8, 0) };
            (!r.is_null()).then_some(Self(r))
        }
    }
    impl Drop for Text {
        fn drop(&mut self) {
            // SAFETY: created by a Create function, released once.
            unsafe { CFRelease(self.0) }
        }
    }

    pub fn default_handler(scheme: &str) -> Option<String> {
        let scheme = Text::new(scheme)?;
        // SAFETY: a Copy function: the result is ours to release.
        let id = Text(unsafe { LSCopyDefaultHandlerForURLScheme(scheme.0) });
        if id.0.is_null() {
            std::mem::forget(id);
            return None;
        }
        let mut buf = [0u8; 512];
        // SAFETY: the buffer's size is given.
        let ok = unsafe { CFStringGetCString(id.0, buf.as_mut_ptr(), buf.len() as isize, UTF8) };
        if ok == 0 {
            return None;
        }
        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        Some(String::from_utf8_lossy(&buf[..end]).into_owned())
    }

    pub fn set_default_handler(scheme: &str, bundle_id: &str) -> i32 {
        let (Some(scheme), Some(id)) = (Text::new(scheme), Text::new(bundle_id)) else { return -1 };
        // SAFETY: both are valid CFStrings for the call.
        unsafe { LSSetDefaultHandlerForURLScheme(scheme.0, id.0) }
    }
}

fn main() -> std::process::ExitCode {
    #[cfg(target_os = "macos")]
    {
        from_its_own_place();
        // Qt brings a program to the front as it starts: the icon took the
        // keyboard from the window in use (Info.plist already makes this one
        // a menu bar program).
        std::env::set_var("QT_MAC_DISABLE_FOREGROUND_APPLICATION_TRANSFORM", "1");
    }
    let join = std::env::args().skip(1).any(|a| a == "--join");
    JOIN_WANTED.store(join, std::sync::atomic::Ordering::SeqCst);
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;
    let _ = tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(std::env::var("RUST_LOG").unwrap_or_else(|_| "info".into())))
        .with(tracing_subscriber::fmt::layer().with_writer(std::io::stderr))
        .try_init();
    #[cfg(target_os = "macos")]
    {
        register_app();
        adopt_login_start();
        share_again();
        if std::env::args().skip(1).any(|a| a == "--with-app") && icon_is_launchds() {
            return std::process::ExitCode::SUCCESS;
        }
    }
    if !join && !approval_channel::agent_may_listen() {
        tracing::info!("No Lunaris agent to answer for on this computer; exiting");
        return std::process::ExitCode::SUCCESS;
    }
    // "Lunaris Agent" of the applications menu: the app's page; the window
    // of this program only where the app is not installed. This one goes
    // on as the tray icon, or ends when there is one (create_tray).
    if join && launch::open_this_computer() {
        JOIN_WANTED.store(false, std::sync::atomic::Ordering::SeqCst);
    }
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<()>();
    let spawned = std::thread::Builder::new().name("approval-helper".into()).spawn(move || {
        match tokio::runtime::Builder::new_current_thread().enable_all().build() {
            Ok(rt) => rt.block_on(helper::run(move || {
                let _ = ready_tx.send(());
            })),
            Err(e) => tracing::error!("No async runtime: {}", e),
        }
    });
    if spawned.is_err() {
        return std::process::ExitCode::FAILURE;
    }
    // Qt at once: the tray icon is there with or without an agent that
    // runs (it says which), so the person always sees the agent's state.
    drop(ready_rx);
    unsafe {
        bridge::qobject::create_widgets_application();
        bridge::qobject::create_tray();
    }
    let mut engine = cxx_qt_lib::QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&cxx_qt_lib::QUrl::from("qrc:/Main.qml"));
    }
    unsafe { bridge::qobject::exec_widgets_application() };
    std::process::ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::{agent_of, login_start_moves, outer_app};
    use std::path::{Path, PathBuf};

    #[test]
    fn the_app_and_the_agent_are_found_around_the_menu_bar_program() {
        let exe = Path::new("/Applications/Lunaris.app/Contents/Helpers/Lunaris Menu.app/Contents/MacOS/lunaris-approval-helper");
        assert_eq!(outer_app(exe), Some(PathBuf::from("/Applications/Lunaris.app")));
        assert_eq!(agent_of(exe), Path::new("/Applications/Lunaris.app/Contents/MacOS/lunaris-agent"));
        // Through the link of older versions, or not in an app bundle (a
        // build folder, Linux, Windows): none.
        for exe in [
            "/Applications/Lunaris.app/Contents/MacOS/lunaris-approval-helper",
            "/home/a/target/release/lunaris-approval-helper",
            "lunaris-approval-helper",
        ] {
            assert_eq!(outer_app(Path::new(exe)), None);
            assert_eq!(agent_of(Path::new(exe)), Path::new(exe).with_file_name("lunaris-agent"));
        }
    }

    #[test]
    fn the_agent_started_at_login_moves_to_a_newer_installed_app() {
        let home = Path::new("/Users/a");
        let system = Path::new("/Applications/Lunaris.app/Contents/MacOS/lunaris-agent");
        let user = Path::new("/Users/a/Applications/Lunaris.app/Contents/MacOS/lunaris-agent");
        // A newer app in /Applications takes it from an older one in ~/Applications.
        assert!(login_start_moves(system, "0.11.0", user, Some("0.10.0"), home));
        assert!(login_start_moves(system, "0.11.0", user, Some("0.8.12"), home));
        // And the other way round.
        assert!(login_start_moves(user, "0.11.0", system, Some("0.9.9"), home));
        // The old one is gone, or its version unreadable: taken.
        assert!(login_start_moves(system, "0.11.0", user, None, home));
        // Already this one, the same version or older: left.
        assert!(!login_start_moves(system, "0.11.0", system, Some("0.10.0"), home));
        assert!(!login_start_moves(system, "0.11.0", user, Some("0.11.0"), home));
        assert!(!login_start_moves(system, "0.11.0", user, Some("0.12.0"), home));
        // 0.10 is newer than 0.9 (numbers, not text).
        assert!(!login_start_moves(system, "0.9.9", user, Some("0.10.0"), home));
        // An app run from a build or test folder never takes it.
        let test = Path::new("/Users/a/lunaris-dev/ci/Lunaris.app/Contents/MacOS/lunaris-agent");
        assert!(!login_start_moves(test, "0.11.0", system, Some("0.10.0"), home));
        let bare = Path::new("/Applications/lunaris-agent");
        assert!(!login_start_moves(bare, "0.11.0", user, Some("0.10.0"), home));
    }
}
