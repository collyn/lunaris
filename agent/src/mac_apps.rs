//! macOS applications: the `.app` bundles in the Applications folders
//! (offered to add), their icons, starting one, and the programs running.
//! An application's `path` in apps.json is its bundle
//! (`/System/Applications/TextEdit.app`); its windows are told by the
//! bundle their process runs from (lunaris-media capture/macos_windows.rs).
//!
//! Info.plist is read with `plutil`, icons are made PNG by `sips`: both are
//! part of macOS.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use base64::Engine as _;

fn folders() -> Vec<PathBuf> {
    let mut list: Vec<PathBuf> = ["/Applications", "/Applications/Utilities", "/System/Applications", "/System/Applications/Utilities"]
        .iter()
        .map(PathBuf::from)
        .collect();
    if let Some(home) = dirs::home_dir() {
        list.push(home.join("Applications"));
    }
    list
}

/// A bundle's Info.plist as JSON.
fn info(bundle: &Path) -> Option<serde_json::Value> {
    let plist = bundle.join("Contents/Info.plist");
    let out = Command::new("/usr/bin/plutil").args(["-convert", "json", "-o", "-"]).arg(&plist).output().ok()?;
    if !out.status.success() {
        return None;
    }
    serde_json::from_slice(&out.stdout).ok()
}

fn text<'a>(info: &'a serde_json::Value, key: &str) -> Option<&'a str> {
    info.get(key)?.as_str().filter(|s| !s.trim().is_empty())
}

/// The name people know an application by.
fn name_of(bundle: &Path, info: &serde_json::Value) -> String {
    text(info, "CFBundleDisplayName")
        .or_else(|| text(info, "CFBundleName"))
        .map(str::to_string)
        .unwrap_or_else(|| bundle.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default())
}

/// The bundle a path is in, or is (`…/TextEdit.app`).
pub fn bundle_of(path: &str) -> Option<PathBuf> {
    if path.ends_with(".app") || path.ends_with(".app/") {
        return Some(PathBuf::from(path.trim_end_matches('/')));
    }
    let end = path.find(".app/")?;
    Some(PathBuf::from(&path[..end + 4]))
}

/// The `.app` bundles directly in `dir` (and in its folders that are not
/// bundles, one level down).
fn bundles_in(dir: &Path, depth: u32, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let path = e.path();
        if path.extension().is_some_and(|x| x == "app") {
            found.push(path);
        } else if depth == 0 && path.is_dir() && !path.ends_with("Utilities") {
            bundles_in(&path, 1, found);
        }
    }
}

/// The applications installed (not the agents and helpers that show no
/// window of their own), with their icons.
pub fn installed() -> Vec<common::AppSuggestion> {
    let mut bundles = Vec::new();
    for folder in folders() {
        bundles_in(&folder, 0, &mut bundles);
    }
    let mut seen = std::collections::HashSet::new();
    let mut list = Vec::new();
    for bundle in bundles {
        let Some(info) = info(&bundle) else { continue };
        let background = ["LSUIElement", "LSBackgroundOnly"]
            .iter()
            .any(|k| info.get(*k).is_some_and(|v| v.as_bool() == Some(true) || v.as_str() == Some("1")));
        if background {
            continue;
        }
        let id = text(&info, "CFBundleIdentifier").unwrap_or_default().to_string();
        if !seen.insert(if id.is_empty() { bundle.to_string_lossy().into_owned() } else { id }) {
            continue;
        }
        let path = bundle.to_string_lossy().into_owned();
        list.push(common::AppSuggestion {
            name: name_of(&bundle, &info),
            process_names: Vec::new(),
            icon: icon_of(&path),
            path,
            args: Vec::new(),
            working_dir: None,
            running: false,
        });
    }
    list.sort_by_key(|a| a.name.to_lowercase());
    list
}

/// Icons made already, by bundle (sips takes ~50 ms each).
static ICONS: Mutex<Option<HashMap<PathBuf, Option<String>>>> = Mutex::new(None);

/// An application's icon as a PNG data URL (128 px): its `.icns` turned
/// into a PNG by `sips`.
pub fn icon_of(path: &str) -> Option<String> {
    let bundle = bundle_of(path)?;
    if let Some(known) = ICONS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).get(&bundle) {
        return known.clone();
    }
    let icon = make_icon(&bundle);
    ICONS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(bundle, icon.clone());
    icon
}

fn make_icon(bundle: &Path) -> Option<String> {
    let info = info(bundle)?;
    let resources = bundle.join("Contents/Resources");
    let named = |n: &str| {
        let file = if n.ends_with(".icns") { n.to_string() } else { format!("{n}.icns") };
        Some(resources.join(file)).filter(|p| p.is_file())
    };
    let icns = text(&info, "CFBundleIconFile")
        .and_then(named)
        .or_else(|| text(&info, "CFBundleIconName").and_then(named))
        .or_else(|| named("AppIcon"))?;
    let out = std::env::temp_dir().join(format!("lunaris-icon-{}.png", std::process::id()));
    let ok = Command::new("/usr/bin/sips")
        .args(["-s", "format", "png", "-Z", "128"])
        .arg(&icns)
        .arg("--out")
        .arg(&out)
        .output()
        .is_ok_and(|o| o.status.success());
    let bytes = ok.then(|| std::fs::read(&out).ok()).flatten();
    let _ = std::fs::remove_file(&out);
    let bytes = bytes?;
    bytes.starts_with(b"\x89PNG").then(|| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

/// Starts an application (or, running, asks it for a window: `open` sends
/// it "reopen", which most applications answer with a new window).
pub fn launch(app: &crate::apps::AppEntry) -> Result<(), String> {
    let mut cmd = Command::new("/usr/bin/open");
    cmd.arg("-a").arg(&app.path);
    if !app.args.is_empty() {
        cmd.arg("--args").args(&app.args);
    }
    let out = cmd.output().map_err(|e| format!("open: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("open -a {}: {}", app.path, String::from_utf8_lossy(&out.stderr).trim()))
    }
}

/// The program of process `pid`.
pub fn program_of(pid: u32) -> Option<String> {
    let mut buf = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: a buffer of the size given.
    let n = unsafe { libc::proc_pidpath(pid as i32, buf.as_mut_ptr() as *mut libc::c_void, buf.len() as u32) };
    (n > 0).then(|| String::from_utf8_lossy(&buf[..n as usize]).into_owned())
}

/// The programs running now, and the bundles they run from.
pub fn running_programs() -> Vec<String> {
    let mut pids = vec![0i32; 8192];
    // SAFETY: a buffer of the size given (in bytes).
    let n = unsafe { libc::proc_listallpids(pids.as_mut_ptr() as *mut libc::c_void, (pids.len() * 4) as i32) };
    let n = (n.max(0) as usize).min(pids.len());
    let mut list: Vec<String> = Vec::new();
    for pid in &pids[..n] {
        if let Some(p) = program_of(*pid as u32) {
            if let Some(b) = bundle_of(&p) {
                list.push(b.to_string_lossy().into_owned());
            }
            list.push(p);
        }
    }
    list.sort();
    list.dedup();
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundles_of_paths() {
        assert_eq!(bundle_of("/System/Applications/TextEdit.app"), Some(PathBuf::from("/System/Applications/TextEdit.app")));
        assert_eq!(bundle_of("/Applications/Safari.app/Contents/MacOS/Safari"), Some(PathBuf::from("/Applications/Safari.app")));
        assert_eq!(bundle_of("/usr/bin/vim"), None);
    }

    #[test]
    fn the_systems_own_applications_are_offered_with_icons() {
        let list = installed();
        let edit = list.iter().find(|a| a.path == "/System/Applications/TextEdit.app").expect("TextEdit is offered");
        assert_eq!(edit.name, "TextEdit");
        assert!(edit.icon.as_deref().is_some_and(|i| i.starts_with("data:image/png;base64,")), "its icon as a PNG");
        // Sorted by name, one entry per bundle id.
        let names: Vec<String> = list.iter().map(|a| a.name.to_lowercase()).collect();
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(names, sorted);
        let paths: std::collections::HashSet<&str> = list.iter().map(|a| a.path.as_str()).collect();
        assert_eq!(paths.len(), list.len());
    }

    #[test]
    fn a_background_helper_is_not_offered() {
        // Agents and helpers (LSUIElement, LSBackgroundOnly) show no window
        // of their own.
        for a in &installed() {
            let info = info(Path::new(&a.path)).expect("an Info.plist");
            for key in ["LSUIElement", "LSBackgroundOnly"] {
                assert_ne!(info.get(key).and_then(|v| v.as_bool()), Some(true), "{} {key}", a.path);
            }
        }
    }

    #[test]
    fn an_icon_is_made_once() {
        let first = icon_of("/System/Applications/TextEdit.app");
        assert!(first.is_some());
        let started = std::time::Instant::now();
        assert_eq!(icon_of("/System/Applications/TextEdit.app/Contents/MacOS/TextEdit"), first, "the program's bundle's icon");
        assert!(started.elapsed() < std::time::Duration::from_millis(20), "kept, not made again");
        assert_eq!(icon_of("/usr/bin/true"), None, "no bundle, no icon");
    }

    #[test]
    fn starting_a_missing_application_says_why() {
        let app = crate::apps::AppEntry {
            id: 1,
            name: "Gone".into(),
            path: "/Applications/Lunaris Test Missing.app".into(),
            args: vec![],
            working_dir: None,
            process_names: vec![],
        };
        let err = launch(&app).unwrap_err();
        assert!(err.contains("Lunaris Test Missing.app"), "{err}");
    }

    #[test]
    fn this_program_is_seen_running() {
        let me = std::env::current_exe().unwrap().to_string_lossy().into_owned();
        assert_eq!(program_of(std::process::id()).as_deref(), Some(me.as_str()));
        assert!(running_programs().contains(&me));
        assert_eq!(program_of(0x7fff_fff0), None, "no such process");
    }
}
