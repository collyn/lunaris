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
#[cfg(any(windows, test))]
mod whose;

use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// The screen id a viewer asks for.
pub const VIRTUAL_ID: &str = "virtual";
/// The same, with this computer's own monitors off while it is shown.
pub const VIRTUAL_ALONE_ID: &str = "virtual:alone";
/// Asked by viewers that offered "covered" monitors (since dropped: a
/// monitor can show a picture only while it is part of the desktop): off.
pub const VIRTUAL_COVER_ID: &str = "virtual:cover";

/// What becomes of this computer's own monitors while the screen is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Others {
    /// As they are.
    Keep,
    /// Off (Windows; macOS keeps them).
    Off,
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
        let mut mode = Self::exact(width.unwrap_or(1920), height.unwrap_or(1080), fps.unwrap_or(60));
        mode.fps = screen_rate(mode.fps);
        mode
    }

    /// A mode given by hand (`virtual-display on WxH@Hz`): that rate itself.
    fn exact(width: u32, height: u32, fps: u32) -> Self {
        let even = |v: u32| v & !1;
        Self { width: even(width.clamp(640, 7680)), height: even(height.clamp(360, 4320)), fps: fps.clamp(24, 240) }
    }
}

/// The virtual screen's refresh rate for a stream at `fps`. Windows: twice
/// the stream's, at most 240 Hz. The screen has no real vertical blank:
/// Windows hands it frames on a timer that wanders, and a capture at the
/// same rate keeps meeting an old frame or missing a new one (a 60 Hz
/// screen gave about 50 new frames a second); at twice the rate every tick
/// of the stream finds a new one.
fn screen_rate(fps: u32) -> u32 {
    if cfg!(windows) {
        twice_within_240(fps)
    } else {
        fps
    }
}

fn twice_within_240(fps: u32) -> u32 {
    (fps * 2).clamp(fps, 240)
}

/// What a viewer asked for, from its screen id: None when it is not the
/// virtual screen, else what becomes of the monitors.
pub fn wanted(display_id: Option<&str>) -> Option<Others> {
    match display_id? {
        VIRTUAL_ID => Some(Others::Keep),
        VIRTUAL_ALONE_ID | VIRTUAL_COVER_ID => Some(Others::Off),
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
    /// What became of the monitors, and what the stream asked (Windows
    /// may refuse to turn them off).
    others: Others,
    asked: Others,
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
    /// The screen as it is: its mode, and whether another stream showed it
    /// already (then made as that one asked).
    pub mode: Mode,
    pub shared: bool,
    /// The monitors were asked off but stay on: other viewers watch them,
    /// or the screen was shown already with them on.
    pub monitors_kept_on: bool,
}

impl Lease {
    /// The id to capture (lunaris-media's id of the virtual screen).
    pub fn display_id(&self) -> &str {
        &self.display_id
    }
}

/// Whether the monitors are off for the virtual screen: a stream of this
/// computer's own screen shows the virtual one then (the main screen).
pub fn monitors_off() -> bool {
    state().lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|s| s.others == Others::Off)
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

/// A stream of one of this computer's own screens is about to start: on a
/// Mac a virtual screen no stream shows any more goes now, not after its
/// few seconds. macOS changes the monitors' modes when it goes; that, and
/// putting them back, is over before the stream starts (macos.rs,
/// `streams_idle`).
pub async fn let_go_before_stream() {
    #[cfg(target_os = "macos")]
    {
        let shown = {
            let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
            if guard.as_ref().is_some_and(|s| s.users == 0) { guard.take() } else { None }
        };
        if let Some(shown) = shown {
            log::info!("[virtual display] off ({}x{}@{}) before a stream of this Mac's own screen", shown.mode.width, shown.mode.height, shown.mode.fps);
            let _ = tokio::task::spawn_blocking(turn_off).await;
        }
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
/// `watched`: other streams show this computer's own screens now; the
/// monitors stay on then (off, their streams would lose the picture).
pub async fn acquire(mode: Mode, others: Others, watched: bool) -> Result<Lease, String> {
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
            let shared = shown.users > 0;
            shown.users += 1;
            let kept = (others, shown.others) == (Others::Off, Others::Keep);
            if kept {
                log::info!("[virtual display] shown already with the monitors on; they stay on");
            }
            if shared && shown.mode != mode {
                log::info!(
                    "[virtual display] shared as another stream made it: {}x{}@{} ({}x{}@{} asked)",
                    shown.mode.width, shown.mode.height, shown.mode.fps, mode.width, mode.height, mode.fps
                );
            }
            return Ok(Lease { display_id: shown.display_id.clone(), mode: shown.mode, shared, monitors_kept_on: kept });
        }
    }
    if !available() {
        return Err("The virtual screen is not installed on this computer (reinstall the agent with \"Virtual screen\" ticked).".into());
    }
    let asked = others;
    let kept_for_others = others == Others::Off && watched;
    if kept_for_others {
        log::info!("[virtual display] the monitors stay on: other viewers watch them");
    }
    let (display_id, others) = turn_on(mode, if kept_for_others { Others::Keep } else { others }).await?;
    let said = match others {
        Others::Keep => "",
        Others::Off => ", the monitors off",
    };
    log::info!("[virtual display] on: {}x{}@{} as display {}{}", mode.width, mode.height, mode.fps, display_id, said);
    let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(shown) = guard.as_mut() {
        // Another stream turned it on meanwhile: share that one.
        shown.users += 1;
        let kept = (asked, shown.others) == (Others::Off, Others::Keep);
        return Ok(Lease { display_id: shown.display_id.clone(), mode: shown.mode, shared: true, monitors_kept_on: kept });
    }
    *guard = Some(Shown { display_id: display_id.clone(), mode, others, asked, users: 1, released: 0 });
    Ok(Lease { display_id, mode, shared: false, monitors_kept_on: asked == Others::Off && others == Others::Keep })
}

/// The agent starts: a virtual screen left on by an agent that stopped
/// without turning it off goes off (and the monitors come back).
pub fn restore_at_start() {
    #[cfg(windows)]
    windows::restore_at_start();
    #[cfg(target_os = "macos")]
    macos::restore_at_start();
}

/// Turns the screen on (and the monitors off, as asked): the capture's id
/// of it, and what became of the monitors.
#[cfg(windows)]
async fn turn_on(mode: Mode, others: Others) -> Result<(String, Others), String> {
    let monitors_off = || match windows::monitors_off(true) {
        Ok(()) => true,
        Err(e) => {
            log::warn!("[virtual display] the monitors could not be turned off: {e}");
            false
        }
    };
    let (name, others) = tokio::task::spawn_blocking(move || {
        let name = windows::turn_on(mode)?;
        // Before its id is looked up: with the monitors off DXGI numbers
        // the displays again.
        let others = match others {
            Others::Off if monitors_off() => Others::Off,
            _ => Others::Keep,
        };
        Ok::<_, String>((name, others))
    })
    .await
    .map_err(|e| e.to_string())??;
    // lunaris-media's id of a Windows display is its place in DXGI's list;
    // its name there is the GDI name the driver's display got. DXGI lists
    // it a moment after Windows put it on the desktop.
    for _ in 0..20 {
        if let Ok(displays) = lunaris_media::capture::list_displays_for_capabilities().await {
            if let Some(d) = displays.iter().find(|d| d.name.eq_ignore_ascii_case(&name)) {
                return Ok((d.id.clone(), others));
            }
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    turn_off();
    Err(format!("The virtual screen ({name}) is on, but it cannot be captured."))
}

#[cfg(target_os = "macos")]
async fn turn_on(mode: Mode, others: Others) -> Result<(String, Others), String> {
    tokio::task::spawn_blocking(move || {
        let id = macos::turn_on(mode)?;
        // A Mac's monitors stay as they are. Both ways to change them are
        // kept for tests only, by hand: LUNARIS_MAC_MONITORS=mirror (they
        // show the virtual screen) or =off (they leave the desktop). The
        // test Mac (AMD RX 6600 XT, OpenCore) rebooted twice on 2026-12-24
        // within seconds of a session with one of them; not understood yet.
        let by_hand = std::env::var("LUNARIS_MAC_MONITORS").unwrap_or_default();
        let others = match others {
            Others::Off if by_hand == "mirror" => match macos::mirror_onto_monitors(&id) {
                Ok(()) => {
                    log::info!("[virtual display] this Mac's monitors show the virtual screen");
                    Others::Off
                }
                Err(e) => {
                    log::warn!("[virtual display] the monitors do not show the virtual screen: {e}");
                    Others::Keep
                }
            },
            Others::Off if by_hand == "off" => match macos::monitors_off(&id) {
                Ok(()) => Others::Off,
                Err(e) => {
                    log::warn!("[virtual display] the monitors could not be turned off: {e}");
                    Others::Keep
                }
            },
            Others::Off => {
                log::info!("[virtual display] this Mac's monitors stay as they are");
                Others::Keep
            }
            Others::Keep => Others::Keep,
        };
        Ok::<_, String>((id, others))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(not(any(windows, target_os = "macos")))]
async fn turn_on(_mode: Mode, _others: Others) -> Result<(String, Others), String> {
    Err("This computer has no virtual screen.".into())
}

fn turn_off() {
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
            let (id, _) = turn_on(mode, Others::Keep).await?;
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
    Ok(Mode::exact(num(w)?, num(h)?, num(fps)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stream_asks_for_it_by_its_screen_id() {
        assert_eq!(wanted(Some("virtual")), Some(Others::Keep));
        assert_eq!(wanted(Some("virtual:alone")), Some(Others::Off));
        // "Covered", offered once: off.
        assert_eq!(wanted(Some("virtual:cover")), Some(Others::Off));
        assert_eq!(wanted(Some("0")), None);
        assert_eq!(wanted(None), None);
    }

    #[test]
    fn its_mode_is_the_stream_s_within_bounds() {
        // The rate: the stream's (Windows: twice it, see screen_rate).
        assert_eq!(Mode::for_stream(Some(2560), Some(1440), Some(144)), Mode { width: 2560, height: 1440, fps: screen_rate(144) });
        assert_eq!(Mode::for_stream(None, None, None), Mode { width: 1920, height: 1080, fps: screen_rate(60) });
        assert_eq!(Mode::for_stream(Some(1367), Some(9999), Some(1000)), Mode { width: 1366, height: 4320, fps: 240 });
        assert_eq!(Mode::for_stream(Some(10), Some(10), Some(1)), Mode { width: 640, height: 360, fps: screen_rate(24) });
    }

    #[test]
    fn a_windows_screen_runs_at_twice_the_stream_s_rate_within_240() {
        assert_eq!(twice_within_240(60), 120);
        assert_eq!(twice_within_240(75), 150);
        assert_eq!(twice_within_240(120), 240);
        assert_eq!(twice_within_240(144), 240);
        assert_eq!(twice_within_240(240), 240);
    }

    #[test]
    fn a_size_by_hand() {
        assert_eq!(parse_size("1280x800").unwrap(), Mode { width: 1280, height: 800, fps: 60 });
        assert_eq!(parse_size("3440x1440@100").unwrap(), Mode { width: 3440, height: 1440, fps: 100 });
        assert!(parse_size("big").is_err());
    }
}
