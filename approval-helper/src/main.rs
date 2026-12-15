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
mod pending;
mod tray;

/// Started with `--join`: the "Join a server" window is shown at once, with
/// or without an agent that runs.
pub static JOIN_WANTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// macOS: the viewer inside Lunaris.app (Contents/Helpers/Lunaris
/// Client.app, which lunaris:// links open), from this program's path
/// (Contents/MacOS/lunaris-approval-helper).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn nested_viewer(exe: &std::path::Path) -> Option<std::path::PathBuf> {
    let contents = exe.parent()?.parent()?;
    (exe.parent()?.file_name()? == "MacOS").then(|| contents.join("Helpers").join("Lunaris Client.app"))
}

/// macOS registers an app copied into Applications, not the apps inside it:
/// the viewer is made known to Launch Services here, at every start (a
/// login, the person opening Lunaris), before anything else (on a computer
/// that only views others this program exits at once below), and made the
/// program of lunaris:// links when another one is (a "Lunaris Client.app"
/// of 0.10 or earlier still in Applications: registered alone it stayed the
/// one links opened, 2026-12-15).
#[cfg(target_os = "macos")]
fn register_viewer() {
    const LSREGISTER: &str =
        "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";
    let Some(viewer) = std::env::current_exe().ok().as_deref().and_then(nested_viewer) else { return };
    if !viewer.is_dir() {
        return;
    }
    match std::process::Command::new(LSREGISTER).arg("-f").arg(&viewer).status() {
        Ok(s) if s.success() => tracing::info!("Viewer registered: {}", viewer.display()),
        Ok(s) => tracing::warn!("lsregister {} exited with {}", viewer.display(), s),
        Err(e) => tracing::warn!("lsregister {}: {}", viewer.display(), e),
    }
    let now = launch_services::default_handler("lunaris");
    if now.as_deref() != Some(VIEWER_ID) {
        let status = launch_services::set_default_handler("lunaris", VIEWER_ID);
        tracing::info!("lunaris:// links: {:?} -> {} (status {})", now, VIEWER_ID, status);
    }
}

/// The viewer's bundle id (scripts/packaging/macos/ClientInfo.plist.in).
#[cfg(target_os = "macos")]
const VIEWER_ID: &str = "dev.lunaris.viewer";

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
    let join = std::env::args().skip(1).any(|a| a == "--join");
    JOIN_WANTED.store(join, std::sync::atomic::Ordering::SeqCst);
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::util::SubscriberInitExt;
    let _ = tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(std::env::var("RUST_LOG").unwrap_or_else(|_| "info".into())))
        .with(tracing_subscriber::fmt::layer().with_writer(std::io::stderr))
        .try_init();
    #[cfg(target_os = "macos")]
    register_viewer();
    if !join && !approval_channel::agent_may_listen() {
        tracing::info!("No Lunaris agent to answer for on this computer; exiting");
        return std::process::ExitCode::SUCCESS;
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
    use super::nested_viewer;
    use std::path::{Path, PathBuf};

    #[test]
    fn the_viewer_is_found_inside_the_app() {
        assert_eq!(
            nested_viewer(Path::new("/Applications/Lunaris.app/Contents/MacOS/lunaris-approval-helper")),
            Some(PathBuf::from("/Applications/Lunaris.app/Contents/Helpers/Lunaris Client.app"))
        );
        // Not in an app bundle (a build folder, Linux, Windows): none.
        assert_eq!(nested_viewer(Path::new("/home/a/target/release/lunaris-approval-helper")), None);
        assert_eq!(nested_viewer(Path::new("lunaris-approval-helper")), None);
    }
}
