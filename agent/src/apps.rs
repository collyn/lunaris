//! Applications this computer offers one at a time, each window streamed on
//! its own (client-qml's app windows mode), like Sunshine's application list.
//!
//! The list is `apps.json` next to `agent_config.json`:
//!
//! ```json
//! { "apps": [
//!   { "id": 1, "name": "Notepad", "path": "C:\\Windows\\notepad.exe" },
//!   { "id": 2, "name": "Game", "path": "D:\\Games\\game.exe", "args": ["-windowed"],
//!     "working_dir": "D:\\Games", "process_names": ["game-win64.exe"] }
//! ] }
//! ```
//!
//! An application's windows are the visible top-level windows of processes
//! whose program is `path` or one of `process_names` (a launcher that starts
//! the real program). Id 0 is always the whole desktop.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// An application of apps.json (common.rs: the server reads and changes
/// the list as it is).
pub use common::AppConfigEntry as AppEntry;

#[derive(Serialize, Deserialize, Debug, Default)]
struct AppsFile {
    #[serde(default)]
    apps: Vec<AppEntry>,
}

/// `apps.json` beside the agent's configuration.
pub fn apps_path() -> PathBuf {
    let config = PathBuf::from(crate::pairing::config_path());
    config.parent().map(|d| d.join("apps.json")).unwrap_or_else(|| PathBuf::from("apps.json"))
}

/// The configured applications (ids 0 and duplicates dropped).
pub fn load() -> Vec<AppEntry> {
    let Ok(text) = std::fs::read_to_string(apps_path()) else { return Vec::new() };
    match serde_json::from_str::<AppsFile>(&text) {
        Ok(file) => {
            let mut seen = std::collections::HashSet::new();
            file.apps
                .into_iter()
                .filter(|a| a.id != 0 && !a.path.trim().is_empty() && seen.insert(a.id))
                .collect()
        }
        Err(e) => {
            log::warn!("{} is not valid: {e}", apps_path().display());
            Vec::new()
        }
    }
}

pub fn find(id: u32) -> Option<AppEntry> {
    load().into_iter().find(|a| a.id == id)
}

/// Lower-case file name of a path, for matching programs.
fn file_name_lower(path: &str) -> String {
    // Windows paths, also where tests run on Linux.
    path.rsplit(['\\', '/']).next().unwrap_or(path).to_lowercase()
}

trait OwnsProgram {
    fn owns_program(&self, program: &str) -> bool;

    /// A window of its program, or of a program it started (a launcher's:
    /// Riot Client Services starts the Riot Client, which shows the window).
    fn owns_window(&self, w: &platform::WindowEntry) -> bool {
        self.owns_program(&w.program) || w.started_by.iter().any(|p| self.owns_program(p))
    }
}

/// Programs whose children are not taken for their own windows: everything
/// a person starts comes from them.
#[cfg_attr(not(windows), allow(dead_code))]
fn starts_everything(program: &str) -> bool {
    let name = file_name_lower(program);
    name.starts_with("lunaris") || ["explorer.exe", "svchost.exe", "services.exe", "cmd.exe", "powershell.exe", "pwsh.exe", "conhost.exe", "sihost.exe", "userinit.exe", "winlogon.exe"].contains(&name.as_str())
}

impl OwnsProgram for AppEntry {
    fn owns_program(&self, program: &str) -> bool {
        let program_lower = program.to_lowercase();
        if program_lower == self.path.to_lowercase() {
            return true;
        }
        let name = file_name_lower(program);
        name == file_name_lower(&self.path) || self.process_names.iter().any(|p| p.to_lowercase() == name)
    }
}

/// The list as the server is told it, with the applications' icons; when
/// `suggestions`, with programs to add: those with a window open now, then
/// the Start Menu's.
pub fn apps_msg(suggestions: bool) -> common::AppsMsg {
    let apps = load();
    let paths: Vec<String> = apps.iter().map(|a| a.path.clone()).collect();
    let icons = crate::app_icons::icons_of(&paths)
        .into_iter()
        .zip(&apps)
        .filter_map(|(icon, app)| Some((app.id, icon?)))
        .collect();
    let suggestions = if suggestions {
        let mut seen = std::collections::HashSet::new();
        let running: Vec<(String, String)> = platform::top_level_windows()
            .into_iter()
            .filter(|w| !apps.iter().any(|a| a.owns_window(w)))
            .filter(|w| !file_name_lower(&w.program).starts_with("lunaris"))
            .filter(|w| seen.insert(w.program.to_lowercase()))
            .map(|w| (suggested_name(&w.title, &w.program), w.program))
            .collect();
        let running_paths: Vec<String> = running.iter().map(|(_, p)| p.clone()).collect();
        let mut list: Vec<common::AppSuggestion> = running
            .into_iter()
            .zip(crate::app_icons::icons_of(&running_paths))
            .map(|((name, path), icon)| common::AppSuggestion { name, path, icon, running: true, ..Default::default() })
            .collect();
        list.sort_by_key(|s| s.name.to_lowercase());
        // The Start Menu's: not one already listed (nor running: the
        // shortcut's name is the better one, and its arguments).
        let installed: Vec<common::AppSuggestion> = crate::app_icons::installed_programs()
            .into_iter()
            .filter(|s| !apps.iter().any(|a| a.path.eq_ignore_ascii_case(&s.path) && a.args == s.args))
            .collect();
        list.retain(|r| !installed.iter().any(|i| i.path.eq_ignore_ascii_case(&r.path)));
        list.extend(installed);
        list
    } else {
        Vec::new()
    };
    common::AppsMsg { apps, suggestions, windows: open_windows(), icons, supported: platform::supported() }
}

/// The windows a person could open on their own now: an application's
/// window with a title, not Lunaris's, not the desktop's, not tiny; the
/// focused one first, then by title.
fn open_windows() -> Vec<common::OpenWindow> {
    let mut windows: Vec<platform::WindowEntry> = platform::top_level_windows()
        .into_iter()
        .filter(|w| !file_name_lower(&w.program).starts_with("lunaris"))
        .filter(|w| w.title != "Program Manager" && !w.title.trim().is_empty())
        .filter(|w| w.width >= 120 && w.height >= 80)
        .collect();
    windows.sort_by_key(|w| (std::cmp::Reverse(w.focused), w.title.to_lowercase()));
    windows.truncate(60);
    let programs: Vec<String> = windows.iter().map(|w| w.program.clone()).collect();
    windows
        .into_iter()
        .zip(crate::app_icons::icons_of(&programs))
        .map(|(w, icon)| common::OpenWindow {
            id: format!("window:{}", w.hwnd),
            name: suggested_name("", &w.program),
            title: w.title,
            icon,
        })
        .collect()
}

/// A name for a program: the last part of its window's title ("Untitled -
/// Notepad": Notepad), else its file name without ".exe".
fn suggested_name(title: &str, program: &str) -> String {
    let from_title = title.rsplit(" - ").next().unwrap_or(title).trim();
    if !from_title.is_empty() && from_title.chars().count() <= 40 {
        return from_title.to_string();
    }
    let file = program.rsplit(['\\', '/']).next().unwrap_or(program);
    file.strip_suffix(".exe").or_else(|| file.strip_suffix(".EXE")).unwrap_or(file).to_string()
}

/// Replaces the list (checked: `common::apps_error`); new applications (id
/// 0) are numbered after the others. The list as saved.
pub fn save(mut apps: Vec<AppEntry>) -> Result<Vec<AppEntry>, String> {
    if let Some(error) = common::apps_error(&apps) {
        return Err(error);
    }
    let mut next = apps.iter().map(|a| a.id).max().unwrap_or(0);
    for app in apps.iter_mut() {
        app.name = app.name.trim().to_string();
        app.path = app.path.trim().to_string();
        app.working_dir = app.working_dir.take().map(|d| d.trim().to_string()).filter(|d| !d.is_empty());
        app.process_names.retain(|p| !p.trim().is_empty());
        if app.id == 0 {
            next += 1;
            app.id = next;
        }
    }
    let path = apps_path();
    let text = serde_json::to_string_pretty(&AppsFile { apps: apps.clone() }).map_err(|e| e.to_string())?;
    // Whole or not at all: written beside it, then put in its place.
    let partial = path.with_extension("json.new");
    std::fs::write(&partial, text).and_then(|_| std::fs::rename(&partial, &path)).map_err(|e| {
        log::warn!("{} could not be saved: {e}", path.display());
        "The list of applications could not be saved".to_string()
    })?;
    Ok(apps)
}

/// The list for `GetAppList`: the desktop, then each application with its
/// open windows (the largest first).
pub fn app_list() -> Vec<common::AppInfo> {
    let mut list = vec![common::AppInfo { id: 0, title: "Desktop".to_string(), icon_base64: None, windows: Vec::new() }];
    let entries = load();
    if entries.is_empty() {
        return list;
    }
    let windows = platform::top_level_windows();
    for app in entries {
        let mut mine: Vec<&platform::WindowEntry> = windows.iter().filter(|w| app.owns_window(w)).collect();
        mine.sort_by_key(|w| std::cmp::Reverse(w.width as u64 * w.height as u64));
        list.push(common::AppInfo {
            id: app.id,
            title: app.name.clone(),
            icon_base64: None,
            windows: mine
                .into_iter()
                .map(|w| common::AppWindowInfo {
                    id: format!("window:{}", w.hwnd),
                    title: w.title.clone(),
                    width: w.width,
                    height: w.height,
                    fullscreen: w.fullscreen,
                    focused: w.focused,
                })
                .collect(),
        });
    }
    list
}

/// The window a session for `app` shows: the focused one, else the largest.
pub fn main_window(app: &AppEntry) -> Option<String> {
    let windows = platform::top_level_windows();
    let mut mine: Vec<&platform::WindowEntry> = windows.iter().filter(|w| app.owns_window(w)).collect();
    mine.sort_by_key(|w| (std::cmp::Reverse(w.focused), std::cmp::Reverse(w.width as u64 * w.height as u64)));
    mine.first().map(|w| format!("window:{}", w.hwnd))
}

/// Windows shown by a session now (an application's window, its dialogs):
/// the only ones a viewer's window commands and pointer may name.
static SESSION_WINDOWS: std::sync::Mutex<Option<std::collections::HashMap<String, usize>>> = std::sync::Mutex::new(None);

pub fn note_session_window(id: &str) {
    *SESSION_WINDOWS.lock().unwrap().get_or_insert_with(Default::default).entry(id.to_string()).or_default() += 1;
}

pub fn forget_session_window(id: &str) {
    let mut windows = SESSION_WINDOWS.lock().unwrap();
    if let Some(map) = windows.as_mut() {
        if let Some(n) = map.get_mut(id) {
            *n -= 1;
            if *n == 0 {
                map.remove(id);
            }
        }
    }
}

pub fn session_window(id: &str) -> bool {
    SESSION_WINDOWS.lock().unwrap().as_ref().is_some_and(|m| m.contains_key(id))
}

/// When each application was last started: a viewer asks again while it
/// shows no window yet (a launcher, a game's updater), and is not given
/// another copy each time.
static LAUNCHED: std::sync::Mutex<Option<std::collections::HashMap<u32, std::time::Instant>>> = std::sync::Mutex::new(None);

/// The application each shown window was opened for ("window:<hwnd>": id).
static SHOWN_FOR: std::sync::Mutex<Vec<(String, u32)>> = std::sync::Mutex::new(Vec::new());

/// The name and icon (a PNG data URL) of the application `window` is
/// shown for: its viewer's window shows them (its taskbar button).
pub fn icon_for(window: &str) -> Option<(String, String)> {
    let app = SHOWN_FOR.lock().unwrap().iter().find(|(w, _)| w == window).map(|(_, a)| *a)?;
    let app = find(app)?;
    let icon = crate::app_icons::icons_of(std::slice::from_ref(&app.path)).into_iter().next()??;
    Some((app.name, icon))
}

/// `window` is shown for application `app_id`.
pub fn shown_for(window: &str, app_id: u32) {
    let mut shown = SHOWN_FOR.lock().unwrap();
    shown.retain(|(w, _)| w != window);
    shown.push((window.to_string(), app_id));
    if shown.len() > 64 {
        shown.remove(0);
    }
}

/// A shown window closed: its application is not started again for a
/// while, as it may be showing another window (a launcher's: the Riot
/// Client closes its own when it starts League of Legends), which its
/// viewer asks for.
pub fn window_closed(window: &str) {
    // A macOS application keeps running with no window: started again
    // (`open -a`, as a click on its Dock icon) it shows a new one at once.
    if cfg!(target_os = "macos") {
        return;
    }
    let app = SHOWN_FOR.lock().unwrap().iter().find(|(w, _)| w == window).map(|(_, a)| *a);
    if let Some(app) = app {
        LAUNCHED.lock().unwrap().get_or_insert_with(Default::default).insert(app, std::time::Instant::now());
    }
}

/// The application `window` was shown for still runs (a launcher that
/// closed its window to start the program's: its next window may come).
/// Not known: true.
pub fn app_running(window: &str) -> bool {
    // A UAC prompt: its application waits for the answer (its window
    // comes once it is given).
    if PROMPTS.lock().unwrap().iter().any(|w| w == window) {
        return true;
    }
    let app = SHOWN_FOR.lock().unwrap().iter().find(|(w, _)| w == window).map(|(_, a)| *a);
    let Some(app) = app.and_then(find) else { return true };
    let programs = platform::running_programs();
    programs.is_empty() || programs.iter().any(|p| app.owns_program(p))
}

/// UAC prompts shown in a session (`window:<hwnd>`).
static PROMPTS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// The prompt on the secure desktop (UAC's "Do you want to allow this app
/// to make changes", asked by an application starting or by one it
/// starts), as `window:<hwnd>`: shown to the viewer in place of the
/// application's window, which cannot show until it is answered.
pub fn secure_prompt() -> Option<String> {
    let id = format!("window:{}", platform::secure_prompt()?);
    note_prompt(&id);
    Some(id)
}

fn note_prompt(id: &str) {
    let mut prompts = PROMPTS.lock().unwrap();
    if !prompts.iter().any(|p| p == id) {
        if prompts.len() >= 16 {
            prompts.remove(0);
        }
        prompts.push(id.to_string());
    }
}

/// Not started again within this of the last start. On macOS a few
/// seconds: `open -a` on a running application only asks it for a window
/// (it gives none while it is still starting), never starts another copy.
const RELAUNCH_AFTER: std::time::Duration =
    std::time::Duration::from_secs(if cfg!(target_os = "macos") { 6 } else { 60 });

/// Starts `app` for the user at the console (not when it was started in
/// the last minute and shows no window yet: it is still starting).
pub fn launch(app: &AppEntry) -> Result<(), String> {
    {
        let mut launched = LAUNCHED.lock().unwrap();
        let launched = launched.get_or_insert_with(Default::default);
        // Not while it is starting; started again at once when it exited
        // (closed, or a start that failed).
        let runs = || platform::running_programs().iter().any(|p| app.owns_program(p));
        if let Some(at) = launched.get(&app.id).filter(|at| at.elapsed() < RELAUNCH_AFTER && runs()) {
            log::info!("\"{}\" was started {} s ago: not started again yet", app.name, at.elapsed().as_secs());
            return Ok(());
        }
        launched.insert(app.id, std::time::Instant::now());
    }
    log::info!("Starting application \"{}\" ({})", app.name, app.path);
    let result = platform::launch(app);
    if result.is_err() {
        LAUNCHED.lock().unwrap().get_or_insert_with(Default::default).remove(&app.id);
    }
    result
}

/// Shows display id `window:<hwnd>` again when it is minimised: a
/// minimised window draws nothing, its capture would stay black. True when
/// it was.
pub fn restore_if_minimized(display_id: &str) -> bool {
    display_id
        .strip_prefix("window:")
        .and_then(|h| h.parse::<isize>().ok())
        .is_some_and(platform::restore_if_minimized)
}

/// Brings display id `window:<hwnd>` to the front (keyboard input goes there).
pub fn bring_to_front(display_id: &str) {
    if let Some(hwnd) = display_id.strip_prefix("window:").and_then(|h| h.parse::<isize>().ok()) {
        platform::bring_to_front(hwnd);
    }
}

/// What a viewer of a `window:<hwnd>` stream is told about its window
/// (`{"type":"window_state",...}` on the general channel), so its own window
/// looks like the application's: title, fullscreen, and the dialogs it opened.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct WindowState {
    pub title: String,
    /// The window, or another window of the application, covers its
    /// monitor.
    pub fullscreen: bool,
    /// The window is maximised on the host (its viewer's window is
    /// maximised as well, on the viewer's screen).
    pub maximized: bool,
    /// The window is minimised on the host (its viewer's window is
    /// minimised too; shown again, it shows the window again).
    pub minimized: bool,
    /// The monitor that window covers when fullscreen: its display id and
    /// size (its viewer opens a session of the whole screen for it).
    pub monitor: Option<(String, u32, u32)>,
    /// The application's other windows (another window it opened, as
    /// Notepad's "New Window") and the dialogs of all of them.
    pub others: Vec<OtherWindow>,
}

/// A window shown next to an application's window.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct OtherWindow {
    pub info: common::AppWindowInfo,
    /// A dialog: the window it belongs to ("window:<hwnd>"). None: a window
    /// of the application's program.
    pub owner: Option<String>,
}

fn hwnd_of(display_id: &str) -> Option<isize> {
    display_id.strip_prefix("window:").and_then(|h| h.parse::<isize>().ok())
}

/// None when the window is gone.
pub fn window_state(display_id: &str) -> Option<WindowState> {
    platform::window_state(hwnd_of(display_id)?)
}

/// The session window under the host's pointer ("window:<hwnd>", its top
/// window) and the part of it there: "caption", "min", "max", "close",
/// "left", "right", "top", "bottom", "topleft", "topright", "bottomleft",
/// "bottomright", or "client" (anything else: the application's).
pub fn hit_under_pointer() -> Option<(String, &'static str)> {
    let (hwnd, code) = platform::hit_under_pointer()?;
    Some((format!("window:{hwnd}"), hit_name(code)))
}

/// The window of `ids` being moved or resized on the host now (its
/// program's own title bar was dragged: Windows moves it in a loop of its
/// own until the button is released).
pub fn moving_window(ids: &[String]) -> Option<String> {
    /// Where each window was at the last look, and whether the left button
    /// was down then.
    type Places = Vec<(String, (i32, i32, i32, i32))>;
    static LAST: std::sync::Mutex<(Places, bool)> = std::sync::Mutex::new((Vec::new(), false));
    let mut last = LAST.lock().unwrap();
    let down = platform::left_button_down();
    let at: Vec<(String, (i32, i32, i32, i32))> =
        ids.iter().filter_map(|id| Some((id.clone(), platform::origin(hwnd_of(id)?)?))).collect();
    // Windows's own move loop (a title bar Windows draws), or the window
    // moving while the button stays down: the program moves it itself
    // (League of Legends, a title bar it draws).
    let moving = ids.iter().find(|id| hwnd_of(id).is_some_and(platform::in_move_size)).cloned().or_else(|| {
        (down && last.1)
            // Moved at the same size: not resized by a left or top edge. The
            // same within 2 px: KWin's places are fractional, rounded each
            // time (a window moved there may change its size by a pixel).
            .then(|| {
                let same_size = |q: &(i32, i32, i32, i32), p: &(i32, i32, i32, i32)| {
                    (q.2 - p.2).abs() <= 2 && (q.3 - p.3).abs() <= 2
                };
                at.iter()
                    .find(|(id, p)| last.0.iter().any(|(i, q)| i == id && (q.0, q.1) != (p.0, p.1) && same_size(q, p)))
                    .map(|(id, _)| id.clone())
            })
            .flatten()
    });
    // Linux: a maximised window dragged by its title bar is unmaximised
    // first (another size), the button held: a move too.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    let moving = {
        static MAXIMISED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
        let mut was = MAXIMISED.lock().unwrap();
        let now: Vec<String> = ids.iter().filter(|id| hwnd_of(id).is_some_and(platform::maximized)).cloned().collect();
        let unmaximised = (down && last.1).then(|| was.iter().find(|id| !now.contains(id) && ids.contains(id)).cloned()).flatten();
        *was = now;
        moving.or(unmaximised)
    };
    if moving.is_none() && down && last.1 {
        for (id, p) in &at {
            if let Some((_, q)) = last.0.iter().find(|(i, q)| i == id && (q.0, q.1) != (p.0, p.1)) {
                log::info!("Window {id}: moved from {q:?} to {p:?} with the button held: not taken as a move");
            }
        }
    }
    if !down {
        // Kept on its monitor: a program draws only what is on a screen
        // (the rest of its picture would stay as it was).
        for id in ids {
            if let Some(h) = hwnd_of(id) {
                platform::keep_on_screen(h);
            }
        }
    }
    *last = (at, down);
    moving
}

/// macOS: a title bar's close, minimise and zoom buttons (its left end),
/// as WM_NCHITTEST answers (20, 8, 9); None elsewhere, and for a window
/// without a title bar (`client` starting where `frame` does). While the
/// window is streamed macOS draws a "shared" button over them, whose menu
/// (another program's) is not in the picture: the viewer draws the three
/// buttons there (each a third of the box, the gaps included).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn title_button_hit(frame: (i32, i32, u32, u32), client: (i32, i32, u32, u32), p: (i32, i32)) -> Option<i64> {
    let (x, y) = (p.0 - frame.0, p.1 - frame.1);
    if client.1 <= frame.1 || !(3..26).contains(&y) || !(6..62).contains(&x) {
        return None;
    }
    Some(if x < 25 { 20 } else if x < 43 { 8 } else { 9 })
}

/// A WM_NCHITTEST answer by name.
fn hit_name(code: i64) -> &'static str {
    match code {
        2 => "caption",
        8 => "min",
        9 => "max",
        20 => "close",
        10 => "left",
        11 => "right",
        12 => "top",
        13 => "topleft",
        14 => "topright",
        15 => "bottom",
        16 => "bottomleft",
        17 => "bottomright",
        _ => "client",
    }
}

/// Gives the window a client area of `width` x `height` (the viewer's
/// window was resized); `maximized`: maximised there, the window is
/// maximised too (drawn as maximised: no border, its restore button).
pub fn resize(display_id: &str, width: u32, height: u32, maximized: bool) {
    if let Some(h) = hwnd_of(display_id) {
        platform::resize(h, width.clamp(64, 16384), height.clamp(64, 16384), maximized);
    }
}

/// The window goes full screen or back (the viewer's full-screen button).
/// Only macOS has a full screen of its own for any window; elsewhere the
/// viewer maximises it.
pub fn set_fullscreen(display_id: &str, on: bool) {
    if let Some(h) = hwnd_of(display_id) {
        platform::set_fullscreen(h, on);
    }
}

/// Asks the window to close, as its close button does.
pub fn close(display_id: &str) {
    if let Some(h) = hwnd_of(display_id) {
        platform::close(h);
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use super::AppEntry;

    pub fn supported() -> bool {
        true
    }
    use windows::core::{BOOL, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, ERROR_ELEVATION_REQUIRED, HANDLE, HWND, LPARAM};
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::*;

    pub struct WindowEntry {
        pub hwnd: isize,
        pub title: String,
        pub program: String,
        /// The programs of the processes that started its process (its
        /// parent, its parent's...), nearest first.
        pub started_by: Vec<String>,
        pub width: u32,
        pub height: u32,
        pub fullscreen: bool,
        pub focused: bool,
    }

    /// Each process's parent (process id: parent's id), at most a second
    /// old: the windows are looked at ten times a second, the processes
    /// change far less often.
    fn parents() -> std::sync::Arc<std::collections::HashMap<u32, u32>> {
        type Parents = std::sync::Arc<std::collections::HashMap<u32, u32>>;
        static CACHE: std::sync::Mutex<Option<(std::time::Instant, Parents)>> = std::sync::Mutex::new(None);
        let mut cache = CACHE.lock().unwrap();
        if let Some((at, map)) = cache.as_ref() {
            if at.elapsed() < std::time::Duration::from_secs(1) {
                return map.clone();
            }
        }
        let map = std::sync::Arc::new(snapshot_parents());
        *cache = Some((std::time::Instant::now(), map.clone()));
        map
    }

    /// The file names of the programs running now.
    pub fn running_programs() -> Vec<String> {
        use windows::Win32::System::Diagnostics::ToolHelp::*;
        let mut names = Vec::new();
        unsafe {
            let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return names };
            let mut entry = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut ok = Process32FirstW(snapshot, &mut entry).is_ok();
            while ok {
                let len = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(entry.szExeFile.len());
                names.push(String::from_utf16_lossy(&entry.szExeFile[..len]));
                ok = Process32NextW(snapshot, &mut entry).is_ok();
            }
            let _ = CloseHandle(snapshot);
        }
        names
    }

    fn snapshot_parents() -> std::collections::HashMap<u32, u32> {
        use windows::Win32::System::Diagnostics::ToolHelp::*;
        let mut map = std::collections::HashMap::new();
        unsafe {
            let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return map };
            let mut entry = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut ok = Process32FirstW(snapshot, &mut entry).is_ok();
            while ok {
                map.insert(entry.th32ProcessID, entry.th32ParentProcessID);
                ok = Process32NextW(snapshot, &mut entry).is_ok();
            }
            let _ = CloseHandle(snapshot);
        }
        map
    }

    fn program_of(pid: u32) -> Option<String> {
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
            let _ = CloseHandle(process);
            ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
        }
    }

    /// Windows a person would call an application window: visible, not
    /// cloaked (another virtual desktop, a suspended UWP app), with a title,
    /// not a tool window, and not owned by another window (dialogs stay
    /// with their owner's stream for now).
    fn is_app_window(hwnd: HWND) -> bool {
        unsafe {
            if !IsWindowVisible(hwnd).as_bool() {
                return false;
            }
            let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            if ex & WS_EX_TOOLWINDOW.0 != 0 {
                return false;
            }
            if let Ok(owner) = GetWindow(hwnd, GW_OWNER) {
                if !owner.is_invalid() && ex & WS_EX_APPWINDOW.0 == 0 {
                    return false;
                }
            }
            if is_cloaked(hwnd) {
                return false;
            }
            GetWindowTextLengthW(hwnd) > 0
        }
    }

    pub fn top_level_windows() -> Vec<WindowEntry> {
        unsafe extern "system" fn each(hwnd: HWND, lp: LPARAM) -> BOOL {
            let found = &mut *(lp.0 as *mut Vec<isize>);
            if is_app_window(hwnd) {
                found.push(hwnd.0 as isize);
            }
            true.into()
        }
        let mut handles: Vec<isize> = Vec::new();
        unsafe {
            let _ = EnumWindows(Some(each), LPARAM(&mut handles as *mut Vec<isize> as isize));
        }
        let foreground = unsafe { GetForegroundWindow() }.0 as isize;
        let mut programs = std::collections::HashMap::new();
        let parents = parents();
        handles
            .into_iter()
            .filter_map(|h| {
                let hwnd = HWND(h as *mut _);
                let mut pid = 0u32;
                unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
                let program = programs.entry(pid).or_insert_with(|| program_of(pid)).clone()?;
                // Up to three starters, not past one that starts everything.
                let mut started_by = Vec::new();
                let mut at = pid;
                for _ in 0..3 {
                    let Some(&parent) = parents.get(&at) else { break };
                    if parent == 0 || parent == at {
                        break;
                    }
                    let Some(p) = programs.entry(parent).or_insert_with(|| program_of(parent)).clone() else { break };
                    if super::starts_everything(&p) {
                        break;
                    }
                    started_by.push(p);
                    at = parent;
                }
                let mut buf = [0u16; 256];
                let len = unsafe { GetWindowTextW(hwnd, &mut buf) };
                let (l, t, r, b) = lunaris_media::capture::windows_wgc::window_frame_rect(h)?;
                if r - l < 32 || b - t < 32 {
                    return None;
                }
                Some(WindowEntry {
                    hwnd: h,
                    title: String::from_utf16_lossy(&buf[..len.max(0) as usize]),
                    program,
                    started_by,
                    width: (r - l) as u32,
                    height: (b - t) as u32,
                    fullscreen: lunaris_media::capture::windows_wgc::fullscreen_monitor_rect(h).is_some(),
                    focused: h == foreground,
                })
            })
            .collect()
    }

    pub fn window_state(hwnd: isize) -> Option<super::WindowState> {
        use lunaris_media::capture::windows_wgc::{fullscreen_monitor_rect, window_exists, window_frame_rect};
        if !window_exists(hwnd) {
            return None;
        }
        let h = HWND(hwnd as *mut _);
        let title = text_of(h);
        let foreground = unsafe { GetForegroundWindow() }.0 as isize;
        let pid_of = |w: isize| {
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(HWND(w as *mut _), Some(&mut pid)) };
            pid
        };
        let main_pid = pid_of(hwnd);
        let main_program = program_of(main_pid).map(|p| p.to_lowercase());

        unsafe extern "system" fn each(w: HWND, lp: LPARAM) -> BOOL {
            (*(lp.0 as *mut Vec<isize>)).push(w.0 as isize);
            true.into()
        }
        let mut all: Vec<isize> = Vec::new();
        unsafe {
            let _ = EnumWindows(Some(each), LPARAM(&mut all as *mut Vec<isize> as isize));
        }

        // The program's other windows: in its process, in another run of
        // the same program (Notepad starts one for "New Window"), or in a
        // process started by the program that started it (a launcher's:
        // League of Legends's game, started by the client beside it).
        let mut programs: std::collections::HashMap<u32, Option<String>> = std::collections::HashMap::new();
        let parents = parents();
        let launcher = parents
            .get(&main_pid)
            .copied()
            .filter(|&p| p != 0 && program_of(p).is_some_and(|prog| !super::starts_everything(&prog)));
        let started_by = |pid: u32, by: u32| {
            let mut at = pid;
            for _ in 0..3 {
                match parents.get(&at) {
                    Some(&p) if p == by => return true,
                    Some(&p) if p != 0 && p != at => at = p,
                    _ => return false,
                }
            }
            false
        };
        let windows: Vec<isize> = all
            .iter()
            .copied()
            .filter(|&w| w != hwnd && is_app_window(HWND(w as *mut _)))
            .filter(|&w| {
                let pid = pid_of(w);
                pid == main_pid
                    || started_by(pid, main_pid)
                    || launcher.is_some_and(|l| started_by(pid, l))
                    || (main_program.is_some()
                        && programs.entry(pid).or_insert_with(|| program_of(pid).map(|p| p.to_lowercase())).as_ref()
                            == main_program.as_ref())
            })
            .collect();

        // Dialogs (a title bar) owned by one of them: menus, lists and
        // tooltips are drawn into their owner's picture (windows_wgc.rs).
        let shown = |w: isize| w == hwnd || windows.contains(&w);
        let dialogs: Vec<(isize, isize)> = all
            .iter()
            .copied()
            .filter_map(|w| unsafe {
                let h = HWND(w as *mut _);
                if !IsWindowVisible(h).as_bool() {
                    return None;
                }
                let style = GetWindowLongW(h, GWL_STYLE) as u32;
                let owner = GetWindow(h, GW_OWNER).unwrap_or_default();
                let mut class = [0u16; 16];
                let n = GetClassNameW(h, &mut class);
                let menu = String::from_utf16_lossy(&class[..n.max(0) as usize]) == "#32768";
                (!menu && style & WS_CAPTION.0 == WS_CAPTION.0 && !owner.is_invalid() && shown(owner.0 as isize))
                    .then_some((w, owner.0 as isize))
            })
            .collect();

        let others: Vec<super::OtherWindow> = windows
            .into_iter()
            .map(|w| (w, None))
            .chain(dialogs.into_iter().map(|(w, o)| (w, Some(o))))
            .filter(|(w, _)| !is_cloaked(HWND(*w as *mut _)))
            .filter_map(|(w, owner)| {
                let (l, t, r, b) = window_frame_rect(w)?;
                (r - l >= 32 && b - t >= 32).then(|| super::OtherWindow {
                    info: common::AppWindowInfo {
                        id: format!("window:{w}"),
                        title: text_of(HWND(w as *mut _)),
                        width: (r - l) as u32,
                        height: (b - t) as u32,
                        fullscreen: owner.is_none() && fullscreen_monitor_rect(w).is_some(),
                        focused: w == foreground,
                    },
                    owner: owner.map(|o| format!("window:{o}")),
                })
            })
            .collect();
        // A UAC prompt (on the secure desktop, so in none of the lists
        // above): shown as a dialog of the window, which waits for it.
        let mut others = others;
        if let Some(prompt) = lunaris_media::capture::windows_wgc::secure_desktop_prompt().filter(|&p| p != hwnd) {
            if let Some((l, t, r, b)) = window_frame_rect(prompt) {
                let id = format!("window:{prompt}");
                super::note_prompt(&id);
                others.push(super::OtherWindow {
                    info: common::AppWindowInfo {
                        id,
                        title: text_of(HWND(prompt as *mut _)),
                        width: (r - l) as u32,
                        height: (b - t) as u32,
                        fullscreen: false,
                        focused: true,
                    },
                    owner: Some(format!("window:{hwnd}")),
                });
            }
        }
        // The window, or another window of the application (the game a
        // launcher started) covers its screen.
        let rect = fullscreen_monitor_rect(hwnd).or_else(|| {
            others
                .iter()
                .filter(|o| o.info.fullscreen)
                .find_map(|o| super::hwnd_of(&o.info.id).and_then(fullscreen_monitor_rect))
        });
        let monitor = rect.and_then(|r| Some((monitor_display(r)?, (r.2 - r.0) as u32, (r.3 - r.1) as u32)));
        let maximized = unsafe { IsZoomed(h) }.as_bool();
        let minimized = unsafe { IsIconic(h) }.as_bool();
        Some(super::WindowState { title, fullscreen: rect.is_some(), maximized, minimized, monitor, others })
    }

    /// The display id of the monitor at `rect`: remembered (finding it
    /// makes a Direct3D device), as monitors seldom change.
    fn monitor_display(rect: (i32, i32, i32, i32)) -> Option<String> {
        static KNOWN: std::sync::Mutex<Vec<((i32, i32, i32, i32), String)>> = std::sync::Mutex::new(Vec::new());
        if let Some((_, id)) = KNOWN.lock().unwrap().iter().find(|(r, _)| *r == rect) {
            return Some(id.clone());
        }
        let id = lunaris_media::capture::windows::dxgi_output_for_rect(rect)?;
        let mut known = KNOWN.lock().unwrap();
        known.retain(|(_, i)| *i != id);
        known.push((rect, id.clone()));
        Some(id)
    }

    fn text_of(h: HWND) -> String {
        let mut buf = [0u16; 256];
        let len = unsafe { GetWindowTextW(h, &mut buf) };
        String::from_utf16_lossy(&buf[..len.max(0) as usize])
    }

    fn is_cloaked(h: HWND) -> bool {
        let mut cloaked = 0u32;
        unsafe {
            windows::Win32::Graphics::Dwm::DwmGetWindowAttribute(
                h,
                windows::Win32::Graphics::Dwm::DWMWA_CLOAKED,
                &mut cloaked as *mut u32 as *mut _,
                4,
            )
            .is_ok()
                && cloaked != 0
        }
    }

    pub fn resize(hwnd: isize, width: u32, height: u32, maximized: bool) {
        use windows::Win32::Foundation::RECT;
        let h = HWND(hwnd as *mut _);
        unsafe {
            if IsIconic(h).as_bool() || (!maximized && IsZoomed(h).as_bool()) {
                let _ = ShowWindow(h, SW_RESTORE);
            }
            if maximized && !IsZoomed(h).as_bool() {
                let _ = ShowWindow(h, SW_MAXIMIZE);
            }
            let mut outer = RECT::default();
            if GetWindowRect(h, &mut outer).is_err() {
                return;
            }
            // What the viewer sees (the window's visible frame) gets the
            // size asked for; its invisible resize borders keep theirs.
            let Some(content) = lunaris_media::capture::windows_wgc::window_content_rect(hwnd) else { return };
            let w = width as i32 + (outer.right - outer.left) - (content.2 - content.0);
            let hgt = height as i32 + (outer.bottom - outer.top) - (content.3 - content.1);
            let _ = SetWindowPos(h, None, 0, 0, w, hgt, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    pub fn hit_under_pointer() -> Option<(isize, i64)> {
        use windows::Win32::Foundation::{LPARAM, POINT, WPARAM};
        unsafe {
            let mut p = POINT::default();
            GetCursorPos(&mut p).ok()?;
            let under = WindowFromPoint(p);
            if under.is_invalid() {
                return None;
            }
            let top = GetAncestor(under, GA_ROOT);
            if top.is_invalid() || !super::session_window(&format!("window:{}", top.0 as isize)) {
                return None;
            }
            let lparam = LPARAM(((p.y as u16 as u32) << 16 | p.x as u16 as u32) as i32 as isize);
            // Asked of the window under the pointer, as Windows does (a
            // ribbon, a toolbar: a window inside); one that lets it through
            // (HTTRANSPARENT) hands it to its parent.
            let mut window = under;
            for _ in 0..16 {
                let mut result = 0usize;
                let answered = SendMessageTimeoutW(
                    window,
                    WM_NCHITTEST,
                    WPARAM(0),
                    lparam,
                    SMTO_ABORTIFHUNG | SMTO_BLOCK,
                    50,
                    Some(&mut result),
                );
                if answered.0 == 0 {
                    return None;
                }
                let code = result as i32 as i64;
                if code != -1 || window == top {
                    return Some((top.0 as isize, code));
                }
                let parent = GetAncestor(window, GA_PARENT);
                if parent.is_invalid() {
                    return Some((top.0 as isize, code));
                }
                window = parent;
            }
            None
        }
    }

    pub fn left_button_down() -> bool {
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
        unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000 != 0 }
    }

    /// The window's place on the screen: left, top, width, height.
    pub fn origin(hwnd: isize) -> Option<(i32, i32, i32, i32)> {
        let mut r = windows::Win32::Foundation::RECT::default();
        unsafe { GetWindowRect(HWND(hwnd as *mut _), &mut r) }.ok()?;
        Some((r.left, r.top, r.right - r.left, r.bottom - r.top))
    }

    /// Moves a window that is partly off its monitor's work area back onto
    /// it (not a maximized or minimized one; its invisible borders may
    /// stay out).
    pub fn keep_on_screen(hwnd: isize) {
        use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
        unsafe {
            let h = HWND(hwnd as *mut _);
            if IsZoomed(h).as_bool() || IsIconic(h).as_bool() || !IsWindowVisible(h).as_bool() {
                return;
            }
            let Some((l, t, r, b)) = lunaris_media::capture::windows_wgc::window_frame_rect(hwnd) else { return };
            let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut info).as_bool() {
                return;
            }
            let work = info.rcWork;
            let fit = |start: i32, end: i32, lo: i32, hi: i32| -> i32 {
                if end - start >= hi - lo || start < lo {
                    lo - start
                } else if end > hi {
                    hi - end
                } else {
                    0
                }
            };
            let (dx, dy) = (fit(l, r, work.left, work.right), fit(t, b, work.top, work.bottom));
            if dx == 0 && dy == 0 {
                return;
            }
            let mut w = windows::Win32::Foundation::RECT::default();
            if GetWindowRect(h, &mut w).is_err() {
                return;
            }
            log::debug!("Window {hwnd}: partly off its screen, moved back onto it ({dx}, {dy})");
            let _ = SetWindowPos(h, None, w.left + dx, w.top + dy, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    pub fn in_move_size(hwnd: isize) -> bool {
        unsafe {
            let h = HWND(hwnd as *mut _);
            let thread = GetWindowThreadProcessId(h, None);
            if thread == 0 {
                return false;
            }
            let mut info = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() };
            GetGUIThreadInfo(thread, &mut info).is_ok()
                && info.flags.contains(GUI_INMOVESIZE)
                && (info.hwndMoveSize == h || GetAncestor(info.hwndMoveSize, GA_ROOT) == h)
        }
    }

    pub fn set_fullscreen(_hwnd: isize, _on: bool) {}

    pub fn close(hwnd: isize) {
        unsafe {
            let _ = PostMessageW(Some(HWND(hwnd as *mut _)), WM_CLOSE, Default::default(), Default::default());
        }
    }

    pub fn secure_prompt() -> Option<isize> {
        lunaris_media::capture::windows_wgc::secure_desktop_prompt()
    }

    pub fn restore_if_minimized(hwnd: isize) -> bool {
        let h = HWND(hwnd as *mut _);
        unsafe {
            if !IsIconic(h).as_bool() {
                return false;
            }
            let _ = ShowWindow(h, SW_RESTORE);
        }
        true
    }

    pub fn bring_to_front(hwnd: isize) {
        let h = HWND(hwnd as *mut _);
        unsafe {
            if IsIconic(h).as_bool() {
                let _ = ShowWindow(h, SW_RESTORE);
            }
            if SetForegroundWindow(h).as_bool() {
                return;
            }
            // Windows lets the process that sent the last input set the
            // foreground: a released Alt makes this one that process.
            use windows::Win32::UI::Input::KeyboardAndMouse::{
                SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_MENU,
            };
            let key = |flags| INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_MENU, dwFlags: flags, ..Default::default() } },
            };
            let inputs = [key(Default::default()), key(KEYEVENTF_KEYUP)];
            SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
            let _ = SetForegroundWindow(h);
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn quote(arg: &str) -> String {
        if arg.is_empty() || arg.contains([' ', '\t', '"']) {
            format!("\"{}\"", arg.replace('"', "\\\""))
        } else {
            arg.to_string()
        }
    }

    pub fn launch(app: &AppEntry) -> Result<(), String> {
        let mut cmd = quote(&app.path);
        for a in &app.args {
            cmd.push(' ');
            cmd.push_str(&quote(a));
        }
        let dir = app
            .working_dir
            .clone()
            .or_else(|| std::path::Path::new(&app.path).parent().map(|p| p.to_string_lossy().into_owned()));
        if !crate::win_service::running_as_local_system() {
            let mut command = std::process::Command::new(&app.path);
            command.args(&app.args);
            if let Some(d) = &dir {
                command.current_dir(d);
            }
            return command.spawn().map(|_| ()).map_err(|e| format!("cannot start {}: {e}", app.path));
        }
        // The service's agent (SYSTEM): as the user at the console, outside
        // the agent's job (which ends with the agent). A program that asks
        // for an administrator (its manifest) is refused that way: it is
        // started again with the user's full token, as when they accept
        // the UAC prompt themselves (an administrator's account only).
        match start_as_console_user(&cmd, dir.as_deref(), false) {
            Err(e) if e.code() == ERROR_ELEVATION_REQUIRED.to_hresult() => {
                log::info!("\"{}\" asks for an administrator: started with the console user's full token", app.name);
                start_as_console_user(&cmd, dir.as_deref(), true).map_err(|e| {
                    if e.code() == ERROR_ELEVATION_REQUIRED.to_hresult() {
                        format!("{} needs an administrator, and the person at that computer is not one", app.path)
                    } else {
                        format!("cannot start {}: {e}", app.path)
                    }
                })
            }
            other => other.map_err(|e| format!("cannot start {}: {e}", app.path)),
        }
    }

    /// The console user's token; `elevated`: its full (administrator) one,
    /// None when they have none (not an administrator, or UAC is off).
    unsafe fn console_token(elevated: bool) -> windows::core::Result<HANDLE> {
        use windows::Win32::Security::*;
        use windows::Win32::System::RemoteDesktop::{WTSGetActiveConsoleSessionId, WTSQueryUserToken};
        unsafe {
            let mut token = HANDLE::default();
            WTSQueryUserToken(WTSGetActiveConsoleSessionId(), &mut token)?;
            if !elevated {
                return Ok(token);
            }
            let mut linked = TOKEN_LINKED_TOKEN::default();
            let mut len = 0u32;
            let got = GetTokenInformation(
                token,
                TokenLinkedToken,
                Some(&mut linked as *mut _ as *mut _),
                std::mem::size_of::<TOKEN_LINKED_TOKEN>() as u32,
                &mut len,
            );
            let _ = CloseHandle(token);
            got?;
            let mut primary = HANDLE::default();
            let dup = DuplicateTokenEx(linked.LinkedToken, TOKEN_ALL_ACCESS, None, SecurityImpersonation, TokenPrimary, &mut primary);
            let _ = CloseHandle(linked.LinkedToken);
            dup?;
            Ok(primary)
        }
    }

    fn start_as_console_user(cmd: &str, dir: Option<&str>, elevated: bool) -> windows::core::Result<()> {
        use windows::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
        use windows::Win32::System::Threading::*;
        unsafe {
            let token = console_token(elevated)?;
            let mut env = std::ptr::null_mut();
            let have_env = CreateEnvironmentBlock(&mut env, Some(token), false).is_ok();
            let mut cmd_w = wide(cmd);
            let dir_w = dir.map(wide);
            let mut desktop = wide("winsta0\\default");
            let si = STARTUPINFOW {
                cb: std::mem::size_of::<STARTUPINFOW>() as u32,
                lpDesktop: PWSTR(desktop.as_mut_ptr()),
                ..Default::default()
            };
            let mut pi = PROCESS_INFORMATION::default();
            let result = CreateProcessAsUserW(
                Some(token),
                windows::core::PCWSTR::null(),
                Some(PWSTR(cmd_w.as_mut_ptr())),
                None,
                None,
                false,
                CREATE_UNICODE_ENVIRONMENT | CREATE_BREAKAWAY_FROM_JOB | CREATE_NEW_PROCESS_GROUP,
                have_env.then_some(env as *const _),
                dir_w.as_ref().map_or(windows::core::PCWSTR::null(), |d| windows::core::PCWSTR(d.as_ptr())),
                &si,
                &mut pi,
            );
            if have_env {
                let _ = DestroyEnvironmentBlock(env);
            }
            let _ = CloseHandle(token);
            result?;
            let _ = CloseHandle(pi.hThread);
            let _ = CloseHandle(pi.hProcess);
            Ok(())
        }
    }
}

/// Linux: the desktop's windows (lunaris_media::capture::linux_windows: KWin
/// on KDE Plasma Wayland, the agent's Shell extension and Mutter on GNOME
/// Wayland, EWMH on an X11 desktop), applications from their
/// `.desktop` files (desktop_entries.rs). A window's
/// "program" is `<its app id>.desktop`, the file an application of apps.json
/// names; the program it runs is where it was started from.
#[cfg(any(target_os = "linux", target_os = "macos"))]
/// The primary screen (its display id and size), looked at most every
/// 30 s.
fn primary_screen() -> Option<(String, u32, u32)> {
    type Seen = Option<(std::time::Instant, Option<(String, u32, u32)>)>;
    static LAST: std::sync::Mutex<Seen> = std::sync::Mutex::new(None);
    if let Some((at, m)) = LAST.lock().unwrap().clone() {
        if at.elapsed() < std::time::Duration::from_secs(30) {
            return m;
        }
    }
    // Called on a blocking task of the runtime.
    let list = tokio::runtime::Handle::try_current()
        .ok()?
        .block_on(lunaris_media::capture::list_displays_for_capabilities())
        .unwrap_or_default();
    let m = list
        .iter()
        .find(|d| d.is_primary)
        .or_else(|| list.first())
        .map(|d| (d.id.clone(), d.width, d.height));
    *LAST.lock().unwrap() = Some((std::time::Instant::now(), m.clone()));
    m
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
/// The part of a window's frame at `p`: `frame` and `client` are its
/// outer and inner geometry (x, y, width, height).
fn frame_hit(frame: (i32, i32, u32, u32), client: (i32, i32, u32, u32), maximized: bool, p: (i32, i32)) -> i64 {
    const CLIENT: i64 = 1;
    let (fx, fy, fw, fh) = (frame.0, frame.1, frame.2 as i32, frame.3 as i32);
    let (x, y) = (p.0 - fx, p.1 - fy);
    let (left, top) = (client.0 - fx, client.1 - fy);
    let right = fw - (client.0 - fx) - client.2 as i32;
    let bottom = fh - (client.1 - fy) - client.3 as i32;
    if client.2 == 0 || top <= 0 {
        // No frame (a window drawing its own title bar): its own.
        return CLIENT;
    }
    if !maximized {
        // Edges: the frame's borders, at least a few pixels wide.
        let edge = |b: i32| b.max(5);
        let (l, r) = (x < edge(left), x >= fw - edge(right));
        let (t, b) = (y < 4, y >= fh - edge(bottom));
        match (t, b, l, r) {
            (true, _, true, _) => return 13,
            (true, _, _, true) => return 14,
            (_, true, true, _) => return 16,
            (_, true, _, true) => return 17,
            (true, ..) => return 12,
            (_, true, ..) => return 15,
            (_, _, true, _) => return 10,
            (_, _, _, true) => return 11,
            _ => {}
        }
    }
    if y < top {
        // The title bar: its buttons (about as wide as it is high,
        // at both ends) are the host's.
        let buttons = top + 4;
        if x < left + 2 * buttons || x >= fw - right - 4 * buttons {
            return CLIENT;
        }
        return 2;
    }
    CLIENT
}

#[cfg(target_os = "linux")]
mod platform {
    use super::AppEntry;
    // KDE Plasma on Wayland (KWin), GNOME on Wayland (the extension) or an
    // X11 desktop (EWMH), whichever this session is.
    use lunaris_media::capture::linux_windows::{self as kwin, state, DesktopWindow as KwinWindow};

    pub struct WindowEntry {
        pub hwnd: isize,
        pub title: String,
        pub program: String,
        pub started_by: Vec<String>,
        pub width: u32,
        pub height: u32,
        pub fullscreen: bool,
        pub focused: bool,
    }

    pub fn supported() -> bool {
        if kwin::available() {
            return true;
        }
        enable_gnome_extension();
        false
    }

    const GNOME_EXTENSION: &str = "lunaris-windows@lunaris";

    /// In a GNOME session, the agent's Shell extension (installed with it)
    /// is enabled for this user, once: at once when the Shell knows it,
    /// from the next login when it was installed during this one (GNOME
    /// on Wayland reads its extensions when the session starts).
    fn enable_gnome_extension() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        let gnome = std::env::var("XDG_CURRENT_DESKTOP")
            .unwrap_or_default()
            .split(':')
            .any(|d| d.eq_ignore_ascii_case("GNOME"));
        if !gnome {
            return;
        }
        ONCE.call_once(|| {
            let run = |cmd: &str, args: &[&str]| {
                std::process::Command::new(cmd).args(args).output().ok().filter(|o| o.status.success())
            };
            if run("gnome-extensions", &["enable", GNOME_EXTENSION]).is_some() {
                log::info!("GNOME: Shell extension {GNOME_EXTENSION} enabled (application windows)");
                return;
            }
            let Some(listed) = run("gsettings", &["get", "org.gnome.shell", "enabled-extensions"]) else {
                log::warn!("GNOME: Shell extension {GNOME_EXTENSION} not enabled (no gnome-extensions, no gsettings)");
                return;
            };
            let listed = String::from_utf8_lossy(&listed.stdout).trim().to_string();
            match with_extension(&listed, GNOME_EXTENSION) {
                Some(value) if run("gsettings", &["set", "org.gnome.shell", "enabled-extensions", &value]).is_some() => log::info!(
                    "GNOME: Shell extension {GNOME_EXTENSION} enabled from the next login: application windows need the user to log out and back in once"
                ),
                Some(_) => log::warn!("GNOME: could not enable Shell extension {GNOME_EXTENSION}"),
                None => log::info!(
                    "GNOME: Shell extension {GNOME_EXTENSION} is enabled but does not answer: installed during this session (log out and back in), or extensions are turned off"
                ),
            }
        });
    }

    /// GSettings' `enabled-extensions` value (`['a@b', 'c@d']`, `@as []`)
    /// with `uuid` added; None when it is there already or unreadable.
    fn with_extension(listed: &str, uuid: &str) -> Option<String> {
        let inner = listed.strip_prefix("@as").unwrap_or(listed).trim().strip_prefix('[')?.strip_suffix(']')?;
        let mut items: Vec<String> = inner
            .split(',')
            .map(|i| i.trim().trim_matches(|c| c == '\'' || c == '"').to_string())
            .filter(|i| !i.is_empty())
            .collect();
        if items.iter().any(|i| i == uuid) {
            return None;
        }
        items.push(uuid.to_string());
        Some(format!("[{}]", items.iter().map(|i| format!("'{i}'")).collect::<Vec<_>>().join(", ")))
    }

    #[cfg(test)]
    #[test]
    fn the_extension_is_added_to_the_enabled_ones() {
        let uuid = GNOME_EXTENSION;
        assert_eq!(with_extension("@as []", uuid).as_deref(), Some("['lunaris-windows@lunaris']"));
        assert_eq!(
            with_extension("['ding@rastersoft.com', 'ubuntu-dock@ubuntu.com']", uuid).as_deref(),
            Some("['ding@rastersoft.com', 'ubuntu-dock@ubuntu.com', 'lunaris-windows@lunaris']")
        );
        assert_eq!(with_extension("['lunaris-windows@lunaris']", uuid), None, "there already");
        assert_eq!(with_extension("nonsense", uuid), None);
    }

    /// The program process `pid` runs (`/usr/bin/dolphin`).
    fn exe_of(pid: u32) -> Option<String> {
        (pid != 0).then(|| std::fs::read_link(format!("/proc/{pid}/exe")).ok()).flatten().map(|p| p.to_string_lossy().into_owned())
    }

    /// The script an interpreter runs (`/usr/bin/blueman-manager` for
    /// `python3 /usr/bin/blueman-manager`): the program its `.desktop`
    /// file names.
    fn script_of(pid: u32) -> Option<String> {
        let exe = exe_of(pid)?;
        let cmdline = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
        let args: Vec<String> = cmdline.split(|&b| b == 0).filter(|a| !a.is_empty()).map(|a| String::from_utf8_lossy(a).into_owned()).collect();
        script_in(&exe, &args)
    }

    /// The script `exe` (an interpreter) runs, from its arguments (`args[0]`
    /// is the interpreter itself; options are passed over).
    fn script_in(exe: &str, args: &[String]) -> Option<String> {
        let name = exe.rsplit('/').next()?;
        let interpreter = ["python", "perl", "ruby", "node", "bash", "sh", "dash", "java", "gjs"]
            .iter()
            .any(|i| name == *i || name.strip_prefix(i).is_some_and(|v| v.chars().all(|c| c.is_ascii_digit() || c == '.')));
        if !interpreter {
            return None;
        }
        args.iter().skip(1).find(|a| !a.starts_with('-')).cloned()
    }

    #[cfg(test)]
    #[test]
    fn scripts_of_interpreters() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(script_in("/usr/bin/python3.12", &args(&["/usr/bin/python3", "/usr/bin/blueman-manager"])).as_deref(), Some("/usr/bin/blueman-manager"));
        assert_eq!(script_in("/usr/bin/python3", &args(&["python3", "-s", "/usr/bin/hp-toolbox"])).as_deref(), Some("/usr/bin/hp-toolbox"));
        assert_eq!(script_in("/usr/bin/bash", &args(&["bash", "/opt/app/run.sh"])).as_deref(), Some("/opt/app/run.sh"));
        assert_eq!(script_in("/usr/lib/firefox/firefox", &args(&["firefox", "--new-window"])), None, "not an interpreter");
        assert_eq!(script_in("/usr/bin/shotwell", &args(&["shotwell", "x"])), None, "a name starting like one");
        assert_eq!(script_in("/usr/bin/python3", &args(&["python3"])), None, "no script");
    }

    fn entry_of(w: &KwinWindow) -> WindowEntry {
        WindowEntry {
            hwnd: w.handle,
            title: w.title.clone(),
            program: format!("{}.desktop", w.app_id),
            started_by: exe_of(w.pid).into_iter().chain(script_of(w.pid)).collect(),
            width: w.geometry.2,
            height: w.geometry.3,
            fullscreen: w.state & state::FULLSCREEN != 0,
            focused: w.state & state::ACTIVE != 0,
        }
    }

    /// An application's own window: not a dialog, not the desktop's
    /// (Plasma's panels and the like are left out of the task bar).
    fn is_app_window(w: &KwinWindow) -> bool {
        w.parent.is_none() && w.state & state::SKIP_TASKBAR == 0 && !w.app_id.is_empty() && !is_portal(w)
    }

    /// A dialog of the desktop portal (a file chooser an application asked
    /// for): a window of the portal's own process, often with no parent (an
    /// XWayland application, Electron's, cannot name its window to it).
    fn is_portal(w: &KwinWindow) -> bool {
        w.app_id.starts_with("org.freedesktop.impl.portal") || w.app_id.starts_with("xdg-desktop-portal")
    }

    /// The application window active last (looked at by `window_state`), and
    /// for each portal dialog with no parent the window active before it
    /// showed: taken as its parent.
    static LAST_ACTIVE: std::sync::Mutex<Option<isize>> = std::sync::Mutex::new(None);
    static PORTAL_OWNERS: std::sync::Mutex<Vec<(isize, isize)>> = std::sync::Mutex::new(Vec::new());

    fn portal_owners(all: &[KwinWindow]) -> Vec<(isize, isize)> {
        let mut last = LAST_ACTIVE.lock().unwrap();
        if let Some(w) = all.iter().find(|w| w.state & state::ACTIVE != 0 && is_app_window(w)) {
            *last = Some(w.handle);
        }
        let mut owners = PORTAL_OWNERS.lock().unwrap();
        owners.retain(|(dialog, _)| all.iter().any(|w| w.handle == *dialog));
        for w in all.iter().filter(|w| is_portal(w) && w.parent.is_none()) {
            if !owners.iter().any(|(d, _)| *d == w.handle) {
                if let Some(owner) = *last {
                    log::info!("Window {}: a portal dialog (\"{}\"), taken as window {}'s", w.handle, w.title, owner);
                    owners.push((w.handle, owner));
                }
            }
        }
        owners.clone()
    }

    pub fn top_level_windows() -> Vec<WindowEntry> {
        kwin::windows().iter().filter(|w| is_app_window(w)).map(entry_of).collect()
    }

    pub fn bring_to_front(hwnd: isize) {
        let Some(w) = kwin::window(hwnd) else { return };
        if w.state & state::MINIMIZED != 0 {
            kwin::set_state(hwnd, state::MINIMIZED, false);
        }
        if w.state & state::ACTIVE == 0 {
            kwin::set_state(hwnd, state::ACTIVE, true);
        }
    }

    /// A minimised window is shown again so that what the viewer does
    /// reaches it (and, on X11, so that it has a picture at all: it is
    /// unmapped).
    pub fn restore_if_minimized(hwnd: isize) -> bool {
        let minimized = kwin::window(hwnd).is_some_and(|w| w.state & state::MINIMIZED != 0);
        if minimized {
            kwin::set_state(hwnd, state::MINIMIZED, false);
        }
        minimized
    }

    pub fn secure_prompt() -> Option<isize> {
        None
    }

    /// The programs running now (their files), and the `.desktop` files of
    /// the windows open.
    pub fn running_programs() -> Vec<String> {
        let mut list: Vec<String> = std::fs::read_dir("/proc")
            .map(|d| {
                d.flatten()
                    .filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
                    .filter_map(exe_of)
                    .collect()
            })
            .unwrap_or_default();
        list.extend(kwin::windows().into_iter().filter(|w| !w.app_id.is_empty()).map(|w| format!("{}.desktop", w.app_id)));
        list.sort();
        list.dedup();
        list
    }

    fn info_of(w: &KwinWindow) -> common::AppWindowInfo {
        common::AppWindowInfo {
            id: format!("window:{}", w.handle),
            title: w.title.clone(),
            width: w.geometry.2,
            height: w.geometry.3,
            // A window stream follows its window when it covers the screen:
            // no switch to the whole monitor (the Windows host's) here.
            fullscreen: false,
            focused: w.state & state::ACTIVE != 0,
        }
    }

    /// The window's title; the application's other windows (same process
    /// or same app id), and the dialogs of all of them.
    pub fn window_state(hwnd: isize) -> Option<super::WindowState> {
        let all = kwin::windows();
        let main = all.iter().find(|w| w.handle == hwnd)?;
        let windows: Vec<&KwinWindow> = all
            .iter()
            .filter(|w| w.handle != hwnd && is_app_window(w))
            .filter(|w| (main.pid != 0 && w.pid == main.pid) || w.app_id == main.app_id)
            .collect();
        let shown = |h: isize| h == hwnd || windows.iter().any(|w| w.handle == h);
        let owners = portal_owners(&all);
        let parent_of = |w: &KwinWindow| w.parent.or_else(|| owners.iter().find(|(d, _)| *d == w.handle).map(|(_, o)| *o));
        let dialogs = all.iter().filter(|w| parent_of(w).is_some_and(shown));
        let others = windows
            .iter()
            .map(|w| super::OtherWindow { info: info_of(w), owner: None })
            .chain(dialogs.map(|w| super::OtherWindow { info: info_of(w), owner: parent_of(w).map(|p| format!("window:{p}")) }))
            .filter(|o| o.info.width >= 32 && o.info.height >= 32)
            .collect();
        // The screen is locked: the window is not shown (lunaris-media
        // linux_kwin), its viewer opens the whole screen to unlock it.
        let (fullscreen, monitor) = match kwin::screen_locked().then(super::primary_screen).flatten() {
            Some(m) => (true, Some(m)),
            None => (false, None),
        };
        let maximized = main.state & state::MAXIMIZED == state::MAXIMIZED;
        let minimized = main.state & state::MINIMIZED != 0;
        Some(super::WindowState { title: main.title.clone(), fullscreen, maximized, minimized, monitor, others })
    }

    /// The viewer's window was resized: the window takes its size (the
    /// stream is the window with its frame), or is maximised with it.
    pub fn resize(hwnd: isize, width: u32, height: u32, maximized: bool) {
        let Some(w) = kwin::window(hwnd) else { return };
        let is_max = w.state & state::MAXIMIZED != 0;
        if maximized {
            if !is_max {
                kwin::set_state(hwnd, state::MAXIMIZED, true);
            }
            return;
        }
        // Restored, the window would go back to its size from before it was
        // maximised (the window manager keeps it), not the viewer's, even
        // when the viewer's is the maximised size: always given (as on
        // Windows).
        if is_max {
            kwin::set_state(hwnd, state::MAXIMIZED, false);
        }
        if is_max || (w.geometry.2, w.geometry.3) != (width, height) {
            kwin::resize(hwnd, width, height);
        }
    }

    pub fn set_fullscreen(_hwnd: isize, _on: bool) {}

    pub fn close(hwnd: isize) {
        kwin::close(hwnd);
    }

    /// The window under the host's pointer (the active one first, where
    /// windows overlap) and the part of its frame there, as WM_NCHITTEST
    /// codes (`hit_name`). The stream shows KWin's frame: the middle of the
    /// title bar moves the viewer's window, its edges resize it; its
    /// buttons are pressed on the host (KWin minimises, maximises, closes).
    pub fn hit_under_pointer() -> Option<(isize, i64)> {
        let (px, py) = lunaris_media::input::desktop_pointer()?;
        let inside = |w: &&KwinWindow| {
            let (x, y, wd, ht) = w.geometry;
            px >= x && py >= y && px < x + wd as i32 && py < y + ht as i32
        };
        let all = kwin::windows();
        let w = all
            .iter()
            .filter(|w| w.state & state::MINIMIZED == 0)
            .filter(inside)
            .max_by_key(|w| w.state & state::ACTIVE != 0)?;
        Some((w.handle, super::frame_hit(w.geometry, w.client_geometry, w.state & state::MAXIMIZED != 0, (px, py))))
    }

    pub fn in_move_size(hwnd: isize) -> bool {
        // GNOME's moves are told by the extension; KWin's show as the
        // window moving while the button is held (`moving_window`).
        kwin::window(hwnd).is_some_and(|w| w.state & state::MOVING != 0)
    }

    /// Maximised now.
    pub fn maximized(hwnd: isize) -> bool {
        kwin::window(hwnd).is_some_and(|w| w.state & state::MAXIMIZED != 0)
    }

    pub fn left_button_down() -> bool {
        lunaris_media::input::left_button_held()
    }

    #[cfg(test)]
    #[test]
    fn frame_parts() {
        // A 400x300 window at (100, 50), a 30 px title bar, 2 px borders.
        let frame = (100, 50, 400, 300);
        let client = (102, 80, 396, 268);
        let hit = |x, y| super::frame_hit(frame, client, false, (100 + x, 50 + y));
        assert_eq!(hit(200, 15), 2, "title bar");
        assert_eq!(hit(390, 15), 1, "close button");
        assert_eq!(hit(10, 15), 1, "menu button");
        assert_eq!(hit(200, 150), 1, "inside");
        assert_eq!(hit(1, 150), 10);
        assert_eq!(hit(398, 150), 11);
        assert_eq!(hit(200, 1), 12);
        assert_eq!(hit(200, 298), 15);
        assert_eq!(hit(399, 299), 17);
        assert_eq!(super::frame_hit(frame, client, true, (300, 51)), 2, "maximised: no edges");
        assert_eq!(super::frame_hit(frame, frame, false, (300, 60)), 1, "no frame");
    }

    pub fn origin(hwnd: isize) -> Option<(i32, i32, i32, i32)> {
        let (x, y, w, h) = kwin::window(hwnd)?.geometry;
        Some((x, y, w as i32, h as i32))
    }

    pub fn keep_on_screen(_hwnd: isize) {}

    pub fn launch(app: &AppEntry) -> Result<(), String> {
        if !kwin::available() {
            return Err("application windows need KDE Plasma (Wayland), GNOME (with the Lunaris Shell extension: log out and back in once after installing) or an X11 desktop on a Linux host".into());
        }
        crate::desktop_entries::launch(app)
    }
}

/// macOS: the applications' windows through the Accessibility API, each
/// streamed by ScreenCaptureKit (lunaris-media capture/macos_windows.rs).
#[cfg(target_os = "macos")]
mod platform {
    use super::AppEntry;
    use lunaris_media::capture::macos_windows::{self as mac, state, DesktopWindow};

    pub struct WindowEntry {
        pub hwnd: isize,
        pub title: String,
        pub program: String,
        pub started_by: Vec<String>,
        pub width: u32,
        pub height: u32,
        pub fullscreen: bool,
        pub focused: bool,
    }

    /// Needs the Accessibility permission (already asked for the input).
    pub fn supported() -> bool {
        let ok = mac::available();
        if !ok {
            static ONCE: std::sync::Once = std::sync::Once::new();
            ONCE.call_once(|| log::warn!("Application windows need the Accessibility permission (System Settings > Privacy & Security > Accessibility > Lunaris)"));
        }
        ok
    }

    /// An application's own window, not a dialog of one, not Lunaris's.
    fn is_app_window(w: &DesktopWindow) -> bool {
        w.parent.is_none() && !w.app_id.to_lowercase().contains("lunaris")
    }

    fn entry_of(w: &DesktopWindow) -> WindowEntry {
        WindowEntry {
            hwnd: w.handle,
            title: w.title.clone(),
            program: w.app_id.clone(),
            started_by: crate::mac_apps::program_of(w.pid).into_iter().collect(),
            width: w.geometry.2,
            height: w.geometry.3,
            fullscreen: w.state & state::FULLSCREEN != 0,
            focused: w.state & state::ACTIVE != 0,
        }
    }

    pub fn top_level_windows() -> Vec<WindowEntry> {
        mac::windows().iter().filter(|w| is_app_window(w)).map(entry_of).collect()
    }

    pub fn bring_to_front(hwnd: isize) {
        let Some(w) = mac::window(hwnd) else { return };
        if w.state & state::MINIMIZED != 0 {
            mac::set_state(hwnd, state::MINIMIZED, false);
        }
        if w.state & state::ACTIVE == 0 {
            mac::set_state(hwnd, state::ACTIVE, true);
        }
    }

    /// A minimised window has no picture: shown again.
    pub fn restore_if_minimized(hwnd: isize) -> bool {
        let minimized = mac::window(hwnd).is_some_and(|w| w.state & state::MINIMIZED != 0);
        if minimized {
            mac::set_state(hwnd, state::MINIMIZED, false);
        }
        minimized
    }

    pub fn secure_prompt() -> Option<isize> {
        None
    }

    pub fn running_programs() -> Vec<String> {
        crate::mac_apps::running_programs()
    }

    fn info_of(w: &DesktopWindow) -> common::AppWindowInfo {
        common::AppWindowInfo {
            id: format!("window:{}", w.handle),
            title: w.title.clone(),
            width: w.geometry.2,
            height: w.geometry.3,
            fullscreen: false,
            focused: w.state & state::ACTIVE != 0,
        }
    }

    /// The window's title; its application's other windows, and their
    /// dialogs (sheets are drawn into their window's picture).
    pub fn window_state(hwnd: isize) -> Option<super::WindowState> {
        let all = mac::windows();
        let main = all.iter().find(|w| w.handle == hwnd)?;
        let windows: Vec<&DesktopWindow> = all
            .iter()
            .filter(|w| w.handle != hwnd && is_app_window(w))
            .filter(|w| w.pid == main.pid || w.app_id == main.app_id)
            .collect();
        let shown = |h: isize| h == hwnd || windows.iter().any(|w| w.handle == h);
        let dialogs = all.iter().filter(|w| w.parent.is_some_and(shown));
        let others = windows
            .iter()
            .map(|w| super::OtherWindow { info: info_of(w), owner: None })
            .chain(dialogs.map(|w| super::OtherWindow { info: info_of(w), owner: w.parent.map(|p| format!("window:{p}")) }))
            .filter(|o| o.info.width >= 32 && o.info.height >= 32)
            .collect();
        // Locked: the lock screen, shown in a session of the whole screen.
        // In its own full screen (green button, the viewer's F11): this
        // window, full screen in the viewer too.
        let (fullscreen, monitor) = match mac::screen_locked().then(super::primary_screen).flatten() {
            Some(m) => (true, Some(m)),
            None => (main.state & state::FULLSCREEN != 0, None),
        };
        let maximized = main.state & state::MAXIMIZED != 0;
        let minimized = main.state & state::MINIMIZED != 0;
        Some(super::WindowState { title: main.title.clone(), fullscreen, maximized, minimized, monitor, others })
    }

    /// The viewer's window was resized: the window takes its size;
    /// maximised, the size of the viewer's maximised window (over the Dock
    /// if it is taller than the usable area: no bars in the viewer).
    pub fn resize(hwnd: isize, width: u32, height: u32, maximized: bool) {
        let Some(w) = mac::window(hwnd) else { return };
        let is_max = w.state & state::MAXIMIZED != 0;
        if maximized {
            mac::zoom_to(hwnd, width, height);
            return;
        }
        if is_max {
            mac::set_state(hwnd, state::MAXIMIZED, false);
        }
        if is_max || (w.geometry.2, w.geometry.3) != (width, height) {
            mac::resize(hwnd, width, height);
        }
    }

    pub fn set_fullscreen(hwnd: isize, on: bool) {
        mac::set_state(hwnd, state::FULLSCREEN, on);
    }

    pub fn close(hwnd: isize) {
        mac::close(hwnd);
    }

    /// The window under the host's pointer (the focused one first) and the
    /// part of it there: the title bar moves the viewer's window; its
    /// buttons (on the left) are the host's.
    pub fn hit_under_pointer() -> Option<(isize, i64)> {
        let (px, py) = lunaris_media::input::desktop_pointer()?;
        let inside = |w: &&DesktopWindow| {
            let (x, y, wd, ht) = w.geometry;
            px >= x && py >= y && px < x + wd as i32 && py < y + ht as i32
        };
        let all = mac::windows();
        let w = all
            .iter()
            .filter(|w| w.state & state::MINIMIZED == 0)
            .filter(inside)
            .max_by_key(|w| w.state & state::ACTIVE != 0)?;
        let hit = super::title_button_hit(w.geometry, w.client_geometry, (px, py))
            .unwrap_or_else(|| super::frame_hit(w.geometry, w.client_geometry, w.state & state::MAXIMIZED != 0, (px, py)));
        Some((w.handle, hit))
    }

    pub fn in_move_size(_hwnd: isize) -> bool {
        // macOS tells no one: a move shows as the window moving while the
        // button is held (`moving_window`).
        false
    }

    pub fn maximized(hwnd: isize) -> bool {
        mac::window(hwnd).is_some_and(|w| w.state & state::MAXIMIZED != 0)
    }

    pub fn left_button_down() -> bool {
        lunaris_media::input::left_button_held()
    }

    pub fn origin(hwnd: isize) -> Option<(i32, i32, i32, i32)> {
        let (x, y, w, h) = mac::window(hwnd)?.geometry;
        Some((x, y, w as i32, h as i32))
    }

    pub fn keep_on_screen(_hwnd: isize) {}

    pub fn launch(app: &AppEntry) -> Result<(), String> {
        if !mac::available() {
            return Err("application windows need the Accessibility permission for Lunaris (System Settings > Privacy & Security > Accessibility)".into());
        }
        crate::mac_apps::launch(app)
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
mod platform {
    use super::AppEntry;

    pub fn supported() -> bool {
        false
    }

    pub struct WindowEntry {
        pub hwnd: isize,
        pub title: String,
        pub program: String,
        pub started_by: Vec<String>,
        pub width: u32,
        pub height: u32,
        pub fullscreen: bool,
        pub focused: bool,
    }

    pub fn top_level_windows() -> Vec<WindowEntry> {
        Vec::new()
    }

    pub fn bring_to_front(_hwnd: isize) {}

    pub fn restore_if_minimized(_hwnd: isize) -> bool {
        false
    }

    pub fn secure_prompt() -> Option<isize> {
        None
    }

    pub fn running_programs() -> Vec<String> {
        Vec::new()
    }

    pub fn window_state(_hwnd: isize) -> Option<super::WindowState> {
        None
    }

    pub fn resize(_hwnd: isize, _width: u32, _height: u32, _maximized: bool) {}

    pub fn set_fullscreen(_hwnd: isize, _on: bool) {}

    pub fn close(_hwnd: isize) {}

    pub fn hit_under_pointer() -> Option<(isize, i64)> {
        None
    }

    pub fn in_move_size(_hwnd: isize) -> bool {
        false
    }

    pub fn left_button_down() -> bool {
        false
    }

    pub fn origin(_hwnd: isize) -> Option<(i32, i32, i32, i32)> {
        None
    }

    pub fn keep_on_screen(_hwnd: isize) {}

    pub fn launch(_app: &AppEntry) -> Result<(), String> {
        Err("application windows are only offered by Windows hosts".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A macOS window at (100, 50), 600x400, with a 28 pt title bar.
    const MAC_FRAME: (i32, i32, u32, u32) = (100, 50, 600, 400);
    const MAC_CLIENT: (i32, i32, u32, u32) = (100, 78, 600, 372);

    #[test]
    fn the_mac_title_bar_buttons_are_close_minimise_zoom() {
        let at = |x, y| title_button_hit(MAC_FRAME, MAC_CLIENT, (100 + x, 50 + y));
        // Each light's centre (14, 34, 54; y 14).
        assert_eq!(at(14, 14), Some(20), "red closes");
        assert_eq!(at(34, 14), Some(8), "yellow minimises");
        assert_eq!(at(54, 14), Some(9), "green zooms");
        assert_eq!(hit_name(20), "close");
        assert_eq!(hit_name(8), "min");
        assert_eq!(hit_name(9), "max");
    }

    #[test]
    fn the_mac_buttons_take_their_whole_box_and_no_more() {
        let at = |x, y| title_button_hit(MAC_FRAME, MAC_CLIENT, (100 + x, 50 + y));
        // The gaps between the lights: the nearer third.
        assert_eq!(at(24, 14), Some(20));
        assert_eq!(at(25, 14), Some(8));
        assert_eq!(at(42, 14), Some(8));
        assert_eq!(at(43, 14), Some(9));
        // The box's edges: in at 6/3, out at 62/26 and before.
        assert_eq!(at(6, 3), Some(20));
        assert_eq!(at(61, 25), Some(9));
        assert_eq!(at(5, 14), None);
        assert_eq!(at(62, 14), None);
        assert_eq!(at(30, 2), None);
        assert_eq!(at(30, 26), None);
        // The rest of the title bar and the window's content: not buttons.
        assert_eq!(at(300, 14), None);
        assert_eq!(at(14, 200), None);
        // Left of or above the window (negative offsets).
        assert_eq!(title_button_hit(MAC_FRAME, MAC_CLIENT, (90, 60)), None);
        assert_eq!(title_button_hit(MAC_FRAME, MAC_CLIENT, (110, 40)), None);
    }

    #[test]
    fn a_mac_window_without_title_bar_has_no_buttons() {
        // A borderless window (a game, a panel): its own top left corner.
        assert_eq!(title_button_hit(MAC_FRAME, MAC_FRAME, (114, 64)), None);
    }

    fn app() -> AppEntry {
        AppEntry {
            id: 1,
            name: "Game".into(),
            path: "D:\\Games\\Launcher.exe".into(),
            args: vec![],
            working_dir: None,
            process_names: vec!["Game-Win64.exe".into()],
        }
    }

    #[test]
    fn programs_match_by_path_or_file_name() {
        let a = app();
        assert!(a.owns_program("d:\\games\\launcher.exe"));
        assert!(a.owns_program("C:\\Elsewhere\\LAUNCHER.EXE"));
        assert!(a.owns_program("D:\\Games\\Bin\\game-win64.exe"));
        assert!(!a.owns_program("C:\\Windows\\notepad.exe"));
    }

    #[test]
    fn windows_of_programs_it_started_are_its_own() {
        let riot = AppEntry { id: 3, name: "LoL".into(), path: "E:\\Riot Client\\RiotClientServices.exe".into(), ..Default::default() };
        let window = |program: &str, started_by: &[&str]| platform::WindowEntry {
            hwnd: 1,
            title: "x".into(),
            program: program.into(),
            started_by: started_by.iter().map(|s| s.to_string()).collect(),
            width: 100,
            height: 100,
            fullscreen: false,
            focused: false,
        };
        assert!(riot.owns_window(&window("E:\\Riot Client\\Riot Client.exe", &["E:\\Riot Client\\RiotClientServices.exe"])));
        assert!(!riot.owns_window(&window("C:\\Windows\\notepad.exe", &[])));
        assert!(starts_everything("C:\\Windows\\explorer.exe"));
        assert!(!starts_everything("E:\\Riot Client\\RiotClientServices.exe"));
    }

    #[test]
    fn hit_test_answers_by_name() {
        assert_eq!(hit_name(2), "caption");
        assert_eq!(hit_name(20), "close");
        assert_eq!(hit_name(17), "bottomright");
        assert_eq!(hit_name(1), "client");
        assert_eq!(hit_name(-1), "client");
    }

    #[test]
    fn apps_file_parses_with_defaults() {
        let f: AppsFile = serde_json::from_str(r#"{"apps":[{"id":3,"name":"N","path":"C:\\n.exe"}]}"#).unwrap();
        assert_eq!(f.apps[0].args, Vec::<String>::new());
        assert_eq!(f.apps[0].process_names, Vec::<String>::new());
        assert_eq!(f.apps[0].working_dir, None);
    }
}
