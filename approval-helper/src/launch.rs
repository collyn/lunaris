//! Starting the Lunaris app (the viewer: sign-in and the computers of a
//! server, the window of each) from the tray's "Open Lunaris" and "Manage…". Started
//! without arguments it shows its home window; when it runs already, the
//! copy started here only tells the running one to come forward
//! (client-qml/src/single_instance.rs).
//!
//! The app is found beside this program, as each system's package puts it:
//!
//! * Linux: `lunaris-client` in the same folder (`/usr/bin`, the .deb, .rpm
//!   and Arch packages; scripts/packaging/linux/stage.sh).
//! * Windows: `lunaris-client.exe` in the same folder (the install folder;
//!   scripts/packaging/agent-installer.nsi).
//! * macOS: `Contents/Helpers/Lunaris Client.app` of the Lunaris.app this
//!   program is in (scripts/packaging/macos/make-app.sh), opened through
//!   Launch Services like a click on it (its own Dock icon and permissions;
//!   one that runs already comes forward).
//!
//! In a build folder (`target/release`) the app is `client-desktop`.

use std::path::{Path, PathBuf};

/// The system whose layout is meant (a parameter, so every layout is
/// tested on any system).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    Linux,
    Windows,
    Macos,
}

impl Os {
    pub fn current() -> Option<Os> {
        if cfg!(target_os = "linux") {
            Some(Os::Linux)
        } else if cfg!(target_os = "windows") {
            Some(Os::Windows)
        } else if cfg!(target_os = "macos") {
            Some(Os::Macos)
        } else {
            None
        }
    }
}

/// How the app is started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum App {
    /// A program, run without arguments.
    Program(PathBuf),
    /// A macOS app bundle, opened with `/usr/bin/open`.
    Bundle(PathBuf),
}

impl App {
    pub fn path(&self) -> &Path {
        match self {
            App::Program(p) | App::Bundle(p) => p,
        }
    }
}

/// Where the app of the helper at `helper_exe` may be, the installed place
/// first.
pub fn candidates(os: Os, helper_exe: &Path) -> Vec<App> {
    let mut found = Vec::new();
    if os == Os::Macos {
        if let Some(bundle) = crate::nested_viewer(helper_exe) {
            found.push(App::Bundle(bundle));
        }
    }
    let suffix = if os == Os::Windows { ".exe" } else { "" };
    if helper_exe.parent().is_some_and(|dir| !dir.as_os_str().is_empty()) {
        for name in ["lunaris-client", "client-desktop"] {
            found.push(App::Program(helper_exe.with_file_name(format!("{name}{suffix}"))));
        }
    }
    found
}

/// The first of `candidates` that `exists` (a bundle is a folder, a program
/// a file: `exists` is asked with the path and whether a folder is meant).
pub fn pick(candidates: Vec<App>, exists: impl Fn(&Path, bool) -> bool) -> Option<App> {
    candidates.into_iter().find(|app| exists(app.path(), matches!(app, App::Bundle(_))))
}

/// The app of this helper, when it is installed with it.
pub fn find() -> Option<App> {
    let exe = std::env::current_exe().ok()?;
    pick(candidates(Os::current()?, &exe), |path, folder| if folder { path.is_dir() } else { path.is_file() })
}

/// The page of the app that manages this computer's agent
/// (client-qml/src/lib.rs `PAGE_LINK`).
const THIS_COMPUTER: &str = "lunaris://this-computer";

/// The command that starts `app`, at `page` when there is one.
pub fn command(app: &App, page: Option<&str>) -> std::process::Command {
    match app {
        App::Program(path) => {
            let mut program = std::process::Command::new(path);
            program.args(page);
            program
        }
        App::Bundle(path) => {
            let mut open = std::process::Command::new("/usr/bin/open");
            if page.is_some() {
                open.arg("-a");
            }
            open.arg(path).args(page);
            open
        }
    }
}

/// Starts the app (its home window; one that runs comes forward). False
/// when there is none or it could not be started.
pub fn open() -> bool {
    open_at(None)
}

/// The same, at the page that manages this computer's agent.
pub fn open_this_computer() -> bool {
    open_at(Some(THIS_COMPUTER))
}

fn open_at(page: Option<&str>) -> bool {
    let Some(app) = find() else {
        tracing::warn!("The Lunaris app is not installed beside this program");
        return false;
    };
    let mut cmd = command(&app, page);
    cmd.stdin(std::process::Stdio::null());
    match cmd.spawn() {
        Ok(mut child) => {
            tracing::info!("Started the Lunaris app: {}", app.path().display());
            // Waited for, so that it leaves no defunct process behind.
            let _ = std::thread::Builder::new().name("lunaris-app".into()).spawn(move || {
                let _ = child.wait();
            });
            true
        }
        Err(e) => {
            tracing::warn!("The Lunaris app ({}) did not start: {}", app.path().display(), e);
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_the_app_is_beside_the_helper() {
        let found = candidates(Os::Linux, Path::new("/usr/bin/lunaris-approval-helper"));
        assert_eq!(
            found,
            [App::Program("/usr/bin/lunaris-client".into()), App::Program("/usr/bin/client-desktop".into())]
        );
        // The package's program wins; a build folder has client-desktop only.
        assert_eq!(pick(found.clone(), |_, folder| !folder), Some(App::Program("/usr/bin/lunaris-client".into())));
        let built = candidates(Os::Linux, Path::new("/src/target/release/lunaris-approval-helper"));
        assert_eq!(
            pick(built, |p, _| p.ends_with("client-desktop")),
            Some(App::Program("/src/target/release/client-desktop".into()))
        );
        // Not installed (a headless computer's package without it): none.
        assert_eq!(pick(found, |_, _| false), None);
    }

    #[test]
    fn windows_the_app_is_in_the_install_folder() {
        let exe = Path::new("C:/Program Files/Lunaris Agent/lunaris-approval-helper.exe");
        let found = candidates(Os::Windows, exe);
        assert_eq!(found[0], App::Program("C:/Program Files/Lunaris Agent/lunaris-client.exe".into()));
        assert_eq!(found[1], App::Program("C:/Program Files/Lunaris Agent/client-desktop.exe".into()));
        assert_eq!(found.len(), 2);
    }

    #[test]
    fn macos_the_app_is_the_viewer_inside_lunaris_app() {
        let exe = Path::new("/Applications/Lunaris.app/Contents/MacOS/lunaris-approval-helper");
        let found = candidates(Os::Macos, exe);
        let bundle = PathBuf::from("/Applications/Lunaris.app/Contents/Helpers/Lunaris Client.app");
        assert_eq!(found[0], App::Bundle(bundle.clone()));
        // A bundle is looked for as a folder, and opened by Launch Services.
        let picked = pick(found, |p, folder| folder && p == bundle).unwrap();
        let cmd = command(&picked, None);
        assert_eq!(cmd.get_program(), "/usr/bin/open");
        assert_eq!(cmd.get_args().collect::<Vec<_>>(), [bundle.as_os_str()]);
        let at_page = command(&picked, Some(THIS_COMPUTER));
        assert_eq!(at_page.get_args().collect::<Vec<_>>(), ["-a".as_ref(), bundle.as_os_str(), THIS_COMPUTER.as_ref()]);
        // A build folder: no bundle, the program beside the helper.
        let built = candidates(Os::Macos, Path::new("/Users/a/lunaris/target/release/lunaris-approval-helper"));
        assert_eq!(built[0], App::Program("/Users/a/lunaris/target/release/lunaris-client".into()));
    }

    #[test]
    fn a_program_is_started_without_arguments_or_at_a_page() {
        let app = App::Program("/usr/bin/lunaris-client".into());
        assert_eq!(command(&app, Some(THIS_COMPUTER)).get_args().collect::<Vec<_>>(), [THIS_COMPUTER]);
        let cmd = command(&app, None);
        assert_eq!(cmd.get_program(), "/usr/bin/lunaris-client");
        assert_eq!(cmd.get_args().count(), 0);
    }

    #[test]
    fn a_helper_without_a_folder_has_no_app() {
        assert!(candidates(Os::Linux, Path::new("lunaris-approval-helper")).is_empty());
    }
}
