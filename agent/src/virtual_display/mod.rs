//! The virtual screen: a display that exists only for the stream, at the
//! size and rate the viewer asks for, with no monitor needed.
//!
//! A viewer asks for it by the screen id `virtual` (the stream's settings,
//! Screen). `virtual:alone` also turns this computer's own monitors off for
//! as long as it is shown, so windows open where the viewer sees them;
//! `virtual:cover` covers them instead with the administrator's picture
//! and words (cover.rs, through the tray helper), or turns them off where
//! no helper can.
//!
//! - Windows: the Virtual Display Driver (MIT, VirtualDrivers, an IddCx
//!   user-mode driver signed through SignPath), installed with the agent and
//!   turned off: its device is enabled while a stream shows it
//!   (`windows.rs`).
//! - macOS: CoreGraphics' CGVirtualDisplay, made by the agent while a stream
//!   shows it; nothing is installed (`macos.rs`).
//!
//! Every stream that shows it holds a [`Lease`]; the last one to end turns
//! the screen off again (after a few seconds, so that a viewer that
//! reconnects, a setting changed, finds it still there). A screen that
//! cannot be made is the session's error: the real screen is never shown
//! in its place without a word.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;
#[cfg(any(windows, test))]
mod settings_xml;

use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// The screen id a viewer asks for.
pub const VIRTUAL_ID: &str = "virtual";
/// The same, with this computer's own monitors off while it is shown.
pub const VIRTUAL_ALONE_ID: &str = "virtual:alone";
/// The same, with this computer's own monitors covered while it is shown.
pub const VIRTUAL_COVER_ID: &str = "virtual:cover";

/// What becomes of this computer's own monitors while the screen is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Others {
    /// As they are.
    Keep,
    /// Off (Windows; macOS keeps them).
    Off,
    /// Covered by a picture and words (cover.rs).
    Cover,
}

/// How long the screen stays after its last stream ends.
const LINGER: Duration = Duration::from_secs(5);

/// The size and rate of the virtual screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
}

impl Mode {
    /// The mode for a stream's size and rate: even sizes within
    /// 640x360..7680x4320, 24..240 Hz; no size means 1920x1080.
    pub fn for_stream(width: Option<u32>, height: Option<u32>, fps: Option<u32>) -> Self {
        let even = |v: u32| v & !1;
        Self {
            width: even(width.unwrap_or(1920).clamp(640, 7680)),
            height: even(height.unwrap_or(1080).clamp(360, 4320)),
            fps: fps.unwrap_or(60).clamp(24, 240),
        }
    }
}

/// What a viewer asked for, from its screen id: None when it is not the
/// virtual screen, else what becomes of the monitors.
pub fn wanted(display_id: Option<&str>) -> Option<Others> {
    match display_id? {
        VIRTUAL_ID => Some(Others::Keep),
        VIRTUAL_ALONE_ID => Some(Others::Off),
        VIRTUAL_COVER_ID => Some(Others::Cover),
        _ => None,
    }
}

/// Whether this computer can make the virtual screen (its driver is
/// installed, on Windows): the viewer lists it then.
pub fn available() -> bool {
    #[cfg(windows)]
    {
        windows::installed()
    }
    #[cfg(target_os = "macos")]
    {
        macos::available()
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        false
    }
}

/// The screen while streams show it.
struct Shown {
    /// The capture's id of it (lunaris-media's).
    display_id: String,
    mode: Mode,
    /// What became of the monitors, and what the stream asked (a cover
    /// without a helper turns them off).
    others: Others,
    asked: Others,
    /// What a cover keeps uncovered: the screen's name, and on Windows
    /// `@x,y`, its place (approval_channel::Cover::keep).
    keep: Vec<String>,
    users: usize,
    /// Counts the times it went unused, so a late turn-off knows whether it
    /// is still the last one.
    released: u64,
}

fn state() -> &'static Mutex<Option<Shown>> {
    static STATE: OnceLock<Mutex<Option<Shown>>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(None))
}

/// lunaris-media's id of the virtual screen while it is on.
pub fn shown_id() -> Option<String> {
    state().lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|s| s.display_id.clone())
}

/// A stream's hold on the virtual screen; dropping it lets the screen go.
pub struct Lease {
    display_id: String,
}

impl Lease {
    /// The id to capture (lunaris-media's id of the virtual screen).
    pub fn display_id(&self) -> &str {
        &self.display_id
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
        let Some(shown) = guard.as_mut() else { return };
        shown.users = shown.users.saturating_sub(1);
        if shown.users > 0 {
            return;
        }
        shown.released += 1;
        let ticket = shown.released;
        drop(guard);
        std::thread::spawn(move || {
            std::thread::sleep(LINGER);
            let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
            if guard.as_ref().is_some_and(|s| s.users == 0 && s.released == ticket) {
                let shown = guard.take();
                if let Some(shown) = shown {
                    log::info!("[virtual display] off ({}x{}@{})", shown.mode.width, shown.mode.height, shown.mode.fps);
                }
                turn_off();
            }
        });
    }
}

/// The virtual screen for a stream at `mode`; `others`: what becomes of
/// this computer's monitors while it is shown. A screen shown already is
/// shared as it is: its mode, and its monitors on or off, stay as the first
/// stream asked (turning them off then would renumber the displays under
/// the streams that show them); covering them changes nothing of that, so
/// a later stream may still ask for it. A screen no stream shows any more
/// (about to go off) is made again when another mode or other monitors are
/// asked: the viewer that left it reconnects for a new frame rate.
pub async fn acquire(mode: Mode, others: Others) -> Result<Lease, String> {
    // Shown for another mode: the viewer's own stream before (a reconnect
    // for a new frame rate) may still be ending; it has a moment to.
    for _ in 0..10 {
        let busy_other = state()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .is_some_and(|s| s.users > 0 && (s.mode != mode || s.asked != others));
        if !busy_other {
            break;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    {
        let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
        if guard.as_ref().is_some_and(|s| s.users == 0 && (s.mode != mode || s.asked != others)) {
            if let Some(old) = guard.take() {
                log::info!(
                    "[virtual display] made again: {}x{}@{} asked, it was {}x{}@{}",
                    mode.width, mode.height, mode.fps, old.mode.width, old.mode.height, old.mode.fps
                );
            }
            turn_off();
        }
        if let Some(shown) = guard.as_mut() {
            shown.users += 1;
            let display_id = shown.display_id.clone();
            match (others, shown.others) {
                (Others::Cover, Others::Keep) => {
                    if crate::cover::show(shown.keep.clone()) {
                        shown.others = Others::Cover;
                    } else {
                        log::info!("[virtual display] no tray helper to cover the monitors; they stay as they are");
                    }
                }
                (Others::Off, Others::Keep) => log::info!("[virtual display] shown already with the monitors on; they stay on"),
                _ => {}
            }
            return Ok(Lease { display_id });
        }
    }
    if !available() {
        return Err("The virtual screen is not installed on this computer (reinstall the agent with \"Virtual screen\" ticked).".into());
    }
    let asked = others;
    let (display_id, keep, others) = turn_on(mode, others).await?;
    let said = match others {
        Others::Keep => "",
        Others::Off => ", the monitors off",
        Others::Cover => ", the monitors covered",
    };
    log::info!("[virtual display] on: {}x{}@{} as display {}{}", mode.width, mode.height, mode.fps, display_id, said);
    let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(shown) = guard.as_mut() {
        // Another stream turned it on meanwhile: share that one.
        shown.users += 1;
        return Ok(Lease { display_id: shown.display_id.clone() });
    }
    *guard = Some(Shown { display_id: display_id.clone(), mode, others, asked, keep, users: 1, released: 0 });
    Ok(Lease { display_id })
}

/// Covers the monitors but the screen in `keep`; turns them off instead
/// (`off`) where no helper can. What became of them.
#[cfg(any(windows, target_os = "macos"))]
fn cover_or(keep: &[String], off: impl FnOnce() -> bool) -> Others {
    if crate::cover::show(keep.to_vec()) {
        return Others::Cover;
    }
    crate::cover::hide();
    log::info!("[virtual display] no tray helper to cover the monitors");
    if off() {
        Others::Off
    } else {
        Others::Keep
    }
}

/// The agent starts: a virtual screen left on by an agent that stopped
/// without turning it off goes off (and the monitors come back).
pub fn restore_at_start() {
    #[cfg(windows)]
    windows::restore_at_start();
}

/// Turns the screen on (and the monitors off or covered, as asked): the
/// capture's id of it, what a cover keeps uncovered, and what became of the
/// monitors.
#[cfg(windows)]
async fn turn_on(mode: Mode, others: Others) -> Result<(String, Vec<String>, Others), String> {
    let monitors_off = || match windows::monitors_off(true) {
        Ok(()) => true,
        Err(e) => {
            log::warn!("[virtual display] the monitors could not be turned off: {e}");
            false
        }
    };
    let (name, keep, others) = tokio::task::spawn_blocking(move || {
        let name = windows::turn_on(mode)?;
        // Covered monitors: the virtual screen is the main one, so the
        // taskbar and new windows open on it, not under the cover.
        let main = others == Others::Cover
            && windows::make_main(&name)
                .map_err(|e| log::warn!("[virtual display] could not make it the main screen: {e}"))
                .is_ok();
        // By name, and by place (Qt may name it as the monitor is called):
        // the main screen is at 0,0, whenever Windows says so.
        let mut keep = vec![name.clone()];
        if main {
            // The helper places the covers on the screens as it knows
            // them: it hears of the new layout a moment later.
            std::thread::sleep(std::time::Duration::from_millis(1500));
            keep.push("@0,0".to_string());
        } else if let Some((x, y)) = windows::position(&name) {
            keep.push(format!("@{x},{y}"));
        }
        // Before its id is looked up: with the monitors off DXGI numbers
        // the displays again.
        let others = match others {
            Others::Keep => Others::Keep,
            Others::Off => {
                if monitors_off() {
                    Others::Off
                } else {
                    Others::Keep
                }
            }
            // Where no helper covers them, they go off: what the viewer
            // asked for is that nobody here sees.
            Others::Cover => cover_or(&keep, monitors_off),
        };
        Ok::<_, String>((name, keep, others))
    })
    .await
    .map_err(|e| e.to_string())??;
    // lunaris-media's id of a Windows display is its place in DXGI's list;
    // its name there is the GDI name the driver's display got. DXGI lists
    // it a moment after Windows put it on the desktop.
    for _ in 0..20 {
        if let Ok(displays) = lunaris_media::capture::list_displays_for_capabilities().await {
            if let Some(d) = displays.iter().find(|d| d.name.eq_ignore_ascii_case(&name)) {
                return Ok((d.id.clone(), keep, others));
            }
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    turn_off();
    Err(format!("The virtual screen ({name}) is on, but it cannot be captured."))
}

#[cfg(target_os = "macos")]
async fn turn_on(mode: Mode, others: Others) -> Result<(String, Vec<String>, Others), String> {
    let id = tokio::task::spawn_blocking(move || macos::turn_on(mode)).await.map_err(|e| e.to_string())??;
    let keep = vec![macos::NAME.to_string()];
    let others = match others {
        Others::Cover => cover_or(&keep, || false),
        Others::Off => {
            log::info!("[virtual display] macOS keeps its displays on");
            Others::Keep
        }
        Others::Keep => Others::Keep,
    };
    Ok((id, keep, others))
}

#[cfg(not(any(windows, target_os = "macos")))]
async fn turn_on(_mode: Mode, _others: Others) -> Result<(String, Vec<String>, Others), String> {
    Err("This computer has no virtual screen.".into())
}

fn turn_off() {
    crate::cover::hide();
    #[cfg(windows)]
    windows::turn_off();
    #[cfg(target_os = "macos")]
    macos::turn_off();
}

/// `lunaris-agent virtual-display ...`: the Windows installer installs and
/// removes the driver with it; `on`/`off` try it by hand.
pub async fn run_cli(action: &str, size: Option<&str>) -> Result<(), String> {
    match action {
        #[cfg(windows)]
        "install" => windows::install(),
        #[cfg(windows)]
        "uninstall" => windows::uninstall(),
        "status" => {
            println!("{}", if available() { "available" } else { "not available" });
            Ok(())
        }
        "on" => {
            let mode = parse_size(size.unwrap_or("1920x1080@60"))?;
            let (id, _, _) = turn_on(mode, Others::Keep).await?;
            println!("on: display {id}; Enter turns it off");
            let mut line = String::new();
            let _ = std::io::stdin().read_line(&mut line);
            turn_off();
            Ok(())
        }
        "off" => {
            turn_off();
            Ok(())
        }
        other => Err(format!("unknown action {other:?} (install, uninstall, status, on [WxH@Hz], off)")),
    }
}

/// `1920x1080@60` (the rate may be left out: 60).
pub fn parse_size(text: &str) -> Result<Mode, String> {
    let (size, fps) = text.split_once('@').unwrap_or((text, "60"));
    let (w, h) = size.split_once('x').ok_or("a size is WIDTHxHEIGHT[@HZ]")?;
    let num = |v: &str| v.trim().parse::<u32>().map_err(|_| format!("not a number: {v}"));
    Ok(Mode::for_stream(Some(num(w)?), Some(num(h)?), Some(num(fps)?)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stream_asks_for_it_by_its_screen_id() {
        assert_eq!(wanted(Some("virtual")), Some(Others::Keep));
        assert_eq!(wanted(Some("virtual:alone")), Some(Others::Off));
        assert_eq!(wanted(Some("virtual:cover")), Some(Others::Cover));
        assert_eq!(wanted(Some("0")), None);
        assert_eq!(wanted(None), None);
    }

    #[test]
    fn its_mode_is_the_stream_s_within_bounds() {
        assert_eq!(Mode::for_stream(Some(2560), Some(1440), Some(144)), Mode { width: 2560, height: 1440, fps: 144 });
        assert_eq!(Mode::for_stream(None, None, None), Mode { width: 1920, height: 1080, fps: 60 });
        assert_eq!(Mode::for_stream(Some(1367), Some(9999), Some(1000)), Mode { width: 1366, height: 4320, fps: 240 });
        assert_eq!(Mode::for_stream(Some(10), Some(10), Some(1)), Mode { width: 640, height: 360, fps: 24 });
    }

    #[test]
    fn a_size_by_hand() {
        assert_eq!(parse_size("1280x800").unwrap(), Mode { width: 1280, height: 800, fps: 60 });
        assert_eq!(parse_size("3440x1440@100").unwrap(), Mode { width: 3440, height: 1440, fps: 100 });
        assert!(parse_size("big").is_err());
    }
}
