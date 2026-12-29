//! macOS: Lunaris is one app (scripts/packaging/macos/make-app.sh). This
//! program is what a click on it opens; the agent that shares this Mac and
//! the icon in the menu bar are inside it. The icon's program does what has
//! to be done once the app is opened (approval-helper/src/main.rs
//! `--with-app`): lunaris:// links open this app, sharing that was stopped
//! from the icon starts again, an older app's agent makes room for this
//! one's, and the icon is shown when this Mac has an agent.

use std::path::{Path, PathBuf};

/// The menu bar program of the app that holds `exe`
/// (`<app>/Contents/MacOS/<exe>`).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn menu_program(exe: &Path) -> Option<PathBuf> {
    let programs = exe.parent().filter(|dir| dir.ends_with("Contents/MacOS"))?;
    Some(programs.parent()?.join("Helpers/Lunaris Menu.app/Contents/MacOS/lunaris-approval-helper"))
}

/// The app was opened (its home window, not the window of one session).
#[cfg(target_os = "macos")]
pub fn opened() {
    use std::process::{Command, Stdio};
    let Some(program) = std::env::current_exe().ok().as_deref().and_then(menu_program).filter(|p| p.is_file()) else { return };
    match Command::new(&program).arg("--with-app").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        // Waited for, so that it leaves no defunct process behind.
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(e) => tracing::warn!("{}: {}", program.display(), e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_bar_program_is_inside_the_app() {
        assert_eq!(
            menu_program(Path::new("/Applications/Lunaris.app/Contents/MacOS/lunaris-client")),
            Some(PathBuf::from("/Applications/Lunaris.app/Contents/Helpers/Lunaris Menu.app/Contents/MacOS/lunaris-approval-helper"))
        );
        assert_eq!(menu_program(Path::new("/Users/a/lunaris/target/release/client-desktop")), None);
        assert_eq!(menu_program(Path::new("client-desktop")), None);
    }
}
