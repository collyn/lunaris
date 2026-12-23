//! This computer's screens covered while a viewer works on them (a viewer
//! asks, `{"type":"privacy","value":1}`): the tray helper, in the user's
//! session, puts a window with a picture and the administrator's words over
//! every screen, kept out of the captures (Windows 10 2004 and later) and
//! letting clicks through, so the viewer still sees and works on the
//! screens while the people here do not see what is done.
//!
//! The words are in the config (`cover_text`), the picture a file of its
//! own ([`image_path`]) the helper can read. Both are set from the server's
//! computer settings (settings.rs).

use std::path::PathBuf;
use std::sync::Mutex;

use approval_channel::Cover;

type Sink = Box<dyn Fn(Cover) + Send + Sync>;

/// The helpers that cover screens (one answers at a time; kept by token),
/// and whether each keeps its covers out of the captures.
static SINKS: Mutex<Vec<(u64, bool, Sink)>> = Mutex::new(Vec::new());
/// The sessions that want the screens covered.
static PRIVATE: Mutex<usize> = Mutex::new(0);
static NEXT_TOKEN: Mutex<u64> = Mutex::new(1);
/// The cover as it is now (also told to a helper that comes later).
static CURRENT: Mutex<Option<Cover>> = Mutex::new(None);

/// The picture's folder. Windows: `%ProgramData%\Lunaris\cover`, which the
/// users may read (the rest of `%ProgramData%\Lunaris` they may not); else
/// beside the config.
fn image_dir() -> PathBuf {
    #[cfg(windows)]
    {
        let program_data = std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into());
        PathBuf::from(program_data).join("Lunaris").join("cover")
    }
    #[cfg(not(windows))]
    {
        let config = PathBuf::from(crate::pairing::config_path());
        config.parent().map(|d| d.join("cover")).unwrap_or_else(|| PathBuf::from("cover"))
    }
}

const NAMES: [&str; 2] = ["cover.png", "cover.jpg"];

/// The picture set for covered screens, if any.
pub fn image_path() -> Option<PathBuf> {
    NAMES.iter().map(|n| image_dir().join(n)).find(|p| p.is_file())
}

/// Sets the picture (`Some((bytes, "png" | "jpg"))`) or takes it away.
pub fn set_image(image: Option<(&[u8], &str)>) -> Result<(), String> {
    let dir = image_dir();
    for name in NAMES {
        let _ = std::fs::remove_file(dir.join(name));
    }
    let Some((bytes, ext)) = image else {
        return Ok(());
    };
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join(format!("cover.{ext}"));
    std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    let_users_read(&dir, &path);
    Ok(())
}

/// The helper runs as the user logged on: it reads the picture.
#[cfg(windows)]
fn let_users_read(dir: &std::path::Path, _path: &std::path::Path) {
    use std::os::windows::process::CommandExt;
    // Users (S-1-5-32-545): read the folder and what is in it.
    let _ = std::process::Command::new("icacls")
        .arg(dir)
        .args(["/grant", "*S-1-5-32-545:(OI)(CI)RX", "/Q"])
        .stdout(std::process::Stdio::null())
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .status();
}

#[cfg(not(windows))]
fn let_users_read(dir: &std::path::Path, path: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755));
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o644));
}

/// Tells the helpers that can show it: a hidden cover only to one that
/// keeps it out of the captures (another's would be seen by the viewer).
fn tell(cover: Cover) {
    *CURRENT.lock().unwrap_or_else(|e| e.into_inner()) = Some(cover.clone());
    for (_, hidden, sink) in SINKS.lock().unwrap_or_else(|e| e.into_inner()).iter() {
        if *hidden || !cover.hidden || !cover.on {
            sink(cover.clone());
        }
    }
}

/// Covers every screen, hidden from the captures; false when no helper can
/// (none runs in the user's session, an older one, or Windows before 2004).
fn show_hidden() -> bool {
    let able = SINKS.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|(_, hidden, _)| *hidden);
    let text = crate::pairing::load_config(crate::pairing::config_path())
        .map(|c| c.cover_text)
        .unwrap_or_default();
    let image = image_path().map(|p| p.to_string_lossy().into_owned());
    // Told even with no helper able: one that comes later puts it up.
    tell(Cover { on: true, text, image, keep: Vec::new(), hidden: true });
    able
}

/// Takes the covers down.
fn hide() {
    let shown = CURRENT.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|c| c.on);
    if shown {
        tell(Cover::default());
    }
}

/// One session's wish for the screens covered (`{"type":"privacy"}`):
/// the first covers them, the last takes the covers down, a session that
/// ends lets go of its own.
#[derive(Default)]
pub struct SessionPrivacy(Mutex<bool>);

impl SessionPrivacy {
    pub fn set(&self, on: bool) {
        let mut wanted = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if *wanted != on {
            *wanted = on;
            change(on);
        }
    }
}

impl Drop for SessionPrivacy {
    fn drop(&mut self) {
        if *self.0.get_mut().unwrap_or_else(|e| e.into_inner()) {
            change(false);
        }
    }
}

fn change(on: bool) {
    let mut users = PRIVATE.lock().unwrap_or_else(|e| e.into_inner());
    let before = *users;
    *users = if on { before + 1 } else { before.saturating_sub(1) };
    // Under the lock: covering and uncovering never overlap.
    if before == 0 && *users == 1 {
        if show_hidden() {
            log::info!("[cover] this computer's screens are covered");
        } else {
            log::warn!("[cover] asked to cover the screens, but no tray helper here can keep a cover out of the picture (it needs Windows 10 2004 or later)");
        }
    } else if before == 1 && *users == 0 {
        hide();
        log::info!("[cover] the covers are down");
    }
}

/// A helper covers screens from now on (approval.rs), `hidden`: out of the
/// captures; it is told the cover as it is now, if it can show it.
pub fn attach(sink: Sink, hidden: bool) -> u64 {
    let token = {
        let mut next = NEXT_TOKEN.lock().unwrap_or_else(|e| e.into_inner());
        *next += 1;
        *next
    };
    if let Some(cover) = CURRENT.lock().unwrap_or_else(|e| e.into_inner()).clone().filter(|c| c.on && (hidden || !c.hidden)) {
        sink(cover);
    }
    SINKS.lock().unwrap_or_else(|e| e.into_inner()).push((token, hidden, sink));
    token
}

pub fn detach(token: u64) {
    SINKS.lock().unwrap_or_else(|e| e.into_inner()).retain(|(t, _, _)| *t != token);
}
