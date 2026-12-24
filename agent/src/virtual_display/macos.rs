//! The virtual screen on macOS: CoreGraphics' CGVirtualDisplay (macOS 11+),
//! the private classes DeskPad and BetterDisplay use. Nothing is installed:
//! the display exists while the agent holds it.
//!
//! The classes are not in Apple's headers, so they are looked up by name
//! and messaged by selector; a macOS without them has no virtual screen
//! (`available` is false and viewers do not list it).

/// The screen's name (what a cover keeps uncovered: Qt names a Mac screen
/// by it).
pub const NAME: &str = "Lunaris virtual screen";
use std::ffi::c_void;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use objc2::encode::{Encode, Encoding};
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Sel};
use objc2::{msg_send, sel};
use objc2_foundation::{NSArray, NSString};

use super::Mode;

#[repr(C)]
#[derive(Clone, Copy)]
struct CGSize {
    width: f64,
    height: f64,
}

unsafe impl Encode for CGSize {
    const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
}

unsafe extern "C" {
    fn dispatch_get_global_queue(identifier: isize, flags: usize) -> *mut AnyObject;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGGetActiveDisplayList(max: u32, displays: *mut u32, count: *mut u32) -> i32;
    fn CGGetOnlineDisplayList(max: u32, displays: *mut u32, count: *mut u32) -> i32;
    fn CGDisplayCopyDisplayMode(display: u32) -> *mut c_void;
    fn CGDisplayCopyAllDisplayModes(display: u32, options: *const c_void) -> *const c_void;
    fn CGDisplayModeGetRefreshRate(mode: *const c_void) -> f64;
    fn CGDisplayModeGetPixelWidth(mode: *const c_void) -> usize;
    fn CGDisplayModeGetPixelHeight(mode: *const c_void) -> usize;
    fn CGDisplayModeGetIODisplayModeID(mode: *const c_void) -> i32;
    fn CGDisplayModeRelease(mode: *mut c_void);
    fn CGBeginDisplayConfiguration(config: *mut *mut c_void) -> i32;
    fn CGConfigureDisplayWithDisplayMode(config: *mut c_void, display: u32, mode: *const c_void, options: *const c_void) -> i32;
    fn CGCompleteDisplayConfiguration(config: *mut c_void, option: u32) -> i32;
    fn CGCancelDisplayConfiguration(config: *mut c_void) -> i32;
    fn CGConfigureDisplayMirrorOfDisplay(config: *mut c_void, display: u32, master: u32) -> i32;
    fn CGDisplayMirrorsDisplay(display: u32) -> u32;
    static kCGDisplayShowDuplicateLowResolutionModes: *const c_void;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFArrayGetCount(array: *const c_void) -> isize;
    fn CFArrayGetValueAtIndex(array: *const c_void, index: isize) -> *const c_void;
    fn CFDictionaryCreate(allocator: *const c_void, keys: *const *const c_void, values: *const *const c_void, count: isize, key_callbacks: *const c_void, value_callbacks: *const c_void) -> *const c_void;
    fn CFRelease(object: *const c_void);
    static kCFBooleanTrue: *const c_void;
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;
}

/// kCGConfigureForSession: until logout, nothing saved to the settings.
const FOR_SESSION: u32 = 1;

/// A mode: its pixels and refresh rate.
type ModeIs = (usize, usize, f64);

fn same_mode(a: ModeIs, b: ModeIs) -> bool {
    (a.0, a.1) == (b.0, b.1) && (a.2 - b.2).abs() < 0.5
}

fn mode_of(display: u32) -> Option<ModeIs> {
    unsafe {
        let mode = CGDisplayCopyDisplayMode(display);
        if mode.is_null() {
            return None;
        }
        let is = (CGDisplayModeGetPixelWidth(mode), CGDisplayModeGetPixelHeight(mode), CGDisplayModeGetRefreshRate(mode));
        CGDisplayModeRelease(mode);
        Some(is)
    }
}

/// This Mac's displays and their modes, before the virtual screen joins.
fn modes_now() -> Vec<(u32, ModeIs)> {
    let displays = active_displays();
    // Which of a mode's twins each runs at: that one is tried first when
    // the mode is put back (`set_mode`).
    let ids: Vec<(u32, i32)> = displays
        .iter()
        .filter_map(|&display| unsafe {
            let mode = CGDisplayCopyDisplayMode(display);
            if mode.is_null() {
                return None;
            }
            let id = CGDisplayModeGetIODisplayModeID(mode);
            CGDisplayModeRelease(mode);
            Some((display, id))
        })
        .collect();
    *MODE_IDS.lock().unwrap_or_else(|e| e.into_inner()) = ids;
    displays.into_iter().filter_map(|display| mode_of(display).map(|mode| (display, mode))).collect()
}

/// Per display: the id of the mode it ran at when `modes_now` last looked.
static MODE_IDS: Mutex<Vec<(u32, i32)>> = Mutex::new(Vec::new());

/// Puts `display` at `had` again: macOS lists a mode several times over
/// (scaled twins), and takes only some of them, so each that matches is
/// tried until the display runs at it; first the one it ran at (each twin
/// that is not taken costs 1.5 s: 13 s before a virtual screen's stream
/// started, 2026-12-24).
fn set_mode(display: u32, had: ModeIs) -> bool {
    unsafe {
        let keys = [kCGDisplayShowDuplicateLowResolutionModes];
        let values = [kCFBooleanTrue];
        let options = CFDictionaryCreate(std::ptr::null(), keys.as_ptr(), values.as_ptr(), 1, &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
        let modes = CGDisplayCopyAllDisplayModes(display, options);
        if !options.is_null() {
            CFRelease(options);
        }
        if modes.is_null() {
            return false;
        }
        let ran_at = MODE_IDS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(d, _)| *d == display).map(|(_, id)| *id);
        let count = CFArrayGetCount(modes);
        let mut done = false;
        // Two rounds: the mode it ran at, then its twins.
        for i in (0..count).chain(0..count).enumerate().map(|(n, i)| (n < count as usize, i)) {
            let (first_round, i) = i;
            let mode = CFArrayGetValueAtIndex(modes, i);
            let is = (CGDisplayModeGetPixelWidth(mode), CGDisplayModeGetPixelHeight(mode), CGDisplayModeGetRefreshRate(mode));
            if !same_mode(is, had) || (Some(CGDisplayModeGetIODisplayModeID(mode)) == ran_at) != first_round {
                continue;
            }
            let mut config: *mut c_void = std::ptr::null_mut();
            if CGBeginDisplayConfiguration(&mut config) != 0 {
                break;
            }
            if CGConfigureDisplayWithDisplayMode(config, display, mode, std::ptr::null()) != 0 {
                CGCancelDisplayConfiguration(config);
                continue;
            }
            if CGCompleteDisplayConfiguration(config, FOR_SESSION) != 0 {
                continue;
            }
            // The new mode shows a moment after the configuration ended.
            let deadline = Instant::now() + Duration::from_millis(1500);
            while Instant::now() < deadline && !mode_of(display).is_some_and(|now| same_mode(now, had)) {
                std::thread::sleep(Duration::from_millis(100));
            }
            if mode_of(display).is_some_and(|now| same_mode(now, had)) {
                done = true;
                break;
            }
        }
        CFRelease(modes);
        done
    }
}

/// macOS lays the displays out anew when one joins, and a monitor comes
/// out of that at 60 Hz whatever it ran at (a 240 Hz one did): each of
/// this Mac's own displays gets the mode it had back, for this login
/// session only (nothing is saved to its settings).
fn restore_modes(before: &[(u32, ModeIs)]) {
    for &(display, had) in before {
        let Some(has) = mode_of(display) else { continue };
        if same_mode(had, has) {
            continue;
        }
        if set_mode(display, had) {
            log::info!("[virtual display] display {display} back to {}x{}@{:.0} (macOS had put it at {}x{}@{:.0})", had.0, had.1, had.2, has.0, has.1, has.2);
        } else {
            log::warn!("[virtual display] display {display} stays at {}x{}@{:.0}: macOS did not take its mode of before ({}x{}@{:.0})", has.0, has.1, has.2, had.0, had.1, had.2);
        }
    }
}

/// The display while it is on. CGVirtualDisplay is used from any thread
/// (its callbacks go to the queue given), so holding it here is safe.
struct Held(Retained<AnyObject>);
unsafe impl Send for Held {}

static HELD: Mutex<Option<Held>> = Mutex::new(None);

fn class(name: &std::ffi::CStr) -> Option<&'static AnyClass> {
    AnyClass::get(name)
}

pub fn available() -> bool {
    ["CGVirtualDisplay", "CGVirtualDisplayDescriptor", "CGVirtualDisplaySettings", "CGVirtualDisplayMode"]
        .iter()
        .all(|n| class(&std::ffi::CString::new(*n).unwrap()).is_some())
}

fn responds(obj: &AnyObject, sel: Sel) -> bool {
    unsafe { msg_send![obj, respondsToSelector: sel] }
}

fn active_displays() -> Vec<u32> {
    let mut ids = [0u32; 32];
    let mut count = 0u32;
    if unsafe { CGGetActiveDisplayList(32, ids.as_mut_ptr(), &mut count) } != 0 {
        return Vec::new();
    }
    ids[..count as usize].to_vec()
}

/// Makes the display at `mode`; its CGDirectDisplayID (lunaris-media's id).
pub fn turn_on(mode: Mode) -> Result<String, String> {
    if !available() {
        return Err("This Mac has no virtual screen (CGVirtualDisplay, macOS 11 or later).".into());
    }
    turn_off();
    let before = modes_now();
    let descriptor_class = class(c"CGVirtualDisplayDescriptor").ok_or("CGVirtualDisplayDescriptor")?;
    let display_class = class(c"CGVirtualDisplay").ok_or("CGVirtualDisplay")?;
    let settings_class = class(c"CGVirtualDisplaySettings").ok_or("CGVirtualDisplaySettings")?;
    let mode_class = class(c"CGVirtualDisplayMode").ok_or("CGVirtualDisplayMode")?;
    unsafe {
        let descriptor: Retained<AnyObject> = msg_send![descriptor_class, new];
        let queue = dispatch_get_global_queue(0, 0);
        if responds(&descriptor, sel!(setDispatchQueue:)) {
            let _: () = msg_send![&*descriptor, setDispatchQueue: queue];
        } else if responds(&descriptor, sel!(setQueue:)) {
            let _: () = msg_send![&*descriptor, setQueue: queue];
        }
        let name = NSString::from_str(NAME);
        let _: () = msg_send![&*descriptor, setName: &*name];
        let _: () = msg_send![&*descriptor, setMaxPixelsWide: mode.width.max(3840)];
        let _: () = msg_send![&*descriptor, setMaxPixelsHigh: mode.height.max(2160)];
        // About 110 dpi: macOS shows it at 1:1 ("looks like" its pixels).
        let mm = |px: u32| px as f64 * 25.4 / 110.0;
        let _: () = msg_send![&*descriptor, setSizeInMillimeters: CGSize { width: mm(mode.width), height: mm(mode.height) }];
        let _: () = msg_send![&*descriptor, setVendorID: 0x4c55u32];
        let _: () = msg_send![&*descriptor, setProductID: 0x0001u32];
        let _: () = msg_send![&*descriptor, setSerialNum: 0x0001u32];

        let display: Allocated<AnyObject> = msg_send![display_class, alloc];
        let display: Option<Retained<AnyObject>> = msg_send![display, initWithDescriptor: &*descriptor];
        let display = display.ok_or("macOS did not make the virtual screen.")?;

        let settings: Retained<AnyObject> = msg_send![settings_class, new];
        let _: () = msg_send![&*settings, setHiDPI: 0u32];
        let mut modes: Vec<Retained<AnyObject>> = Vec::new();
        let mut sizes = vec![(mode.width, mode.height)];
        if (mode.width, mode.height) != (1920, 1080) {
            sizes.push((1920, 1080));
        }
        for (w, h) in sizes {
            let m: Allocated<AnyObject> = msg_send![mode_class, alloc];
            let m: Option<Retained<AnyObject>> = msg_send![m, initWithWidth: w, height: h, refreshRate: mode.fps as f64];
            modes.extend(m);
        }
        let modes = NSArray::from_retained_slice(&modes);
        let _: () = msg_send![&*settings, setModes: &*modes];
        let applied: bool = msg_send![&*display, applySettings: &*settings];
        if !applied {
            return Err(format!("macOS refused the virtual screen's mode {}x{}@{}.", mode.width, mode.height, mode.fps));
        }
        let id: u32 = msg_send![&*display, displayID];
        if id == 0 {
            return Err("macOS made the virtual screen without a display id.".into());
        }
        *HELD.lock().unwrap_or_else(|e| e.into_inner()) = Some(Held(display));
        *BEFORE.lock().unwrap_or_else(|e| e.into_inner()) = before.clone();
        // It joins the active displays a moment later.
        let deadline = Instant::now() + Duration::from_secs(5);
        while !active_displays().contains(&id) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(100));
        }
        // macOS changes the monitors' modes a second or so after the display
        // joined: put back here, before the stream of it starts.
        settle(&before);
        Ok(id.to_string())
    }
}

pub fn turn_off() {
    mirrors_end();
    // The monitors first, while the virtual screen is still there: macOS
    // takes a turned-off display back only beside another one.
    monitors_on();
    // Releasing the object takes the display away.
    let held = HELD.lock().unwrap_or_else(|e| e.into_inner()).take();
    let was_on = held.is_some();
    drop(held);
    // macOS lays the displays out once more without it and leaves a 240 Hz
    // monitor at 60: their modes of before. What could not be put back now
    // (a stream runs) is, once no stream runs.
    let before = std::mem::take(&mut *BEFORE.lock().unwrap_or_else(|e| e.into_inner()));
    if was_on && !before.is_empty() {
        settle(&before);
        std::thread::spawn(move || {
            let until = Instant::now() + Duration::from_secs(12 * 3600);
            let mut idle_checks = 0;
            while Instant::now() < until && idle_checks < 8 {
                std::thread::sleep(Duration::from_secs(1));
                // A virtual screen made meanwhile looks after them itself.
                if HELD.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
                    return;
                }
                if streams_idle() {
                    idle_checks += 1;
                    restore_modes(&before);
                }
            }
        });
    }
}

/// No screen of this Mac is streamed now. A display's mode is changed only
/// then: on 2026-12-24 the monitor's mode was put back 3 s into a stream
/// of that monitor (the virtual screen had just gone), the hardware encoder
/// (AMD VCN) then hung, the graphics driver restarted every 10 s and macOS
/// rebooted (WindowServer watchdog).
fn streams_idle() -> bool {
    crate::media_hub::watched_screens().is_empty()
}

/// Waits for macOS's own change of the monitors' modes after the virtual
/// screen joined or left (seen 1.3 s after) and puts back those of
/// `before`; at once where no monitor runs above 60 Hz (macOS leaves those
/// alone). Nothing while a stream runs.
fn settle(before: &[(u32, ModeIs)]) {
    if !before.iter().any(|(_, mode)| mode.2 > 61.0) {
        return;
    }
    let changed = || before.iter().any(|&(display, had)| mode_of(display).is_some_and(|has| !same_mode(had, has)));
    wait_for(changed, 2500);
    if !streams_idle() {
        log::info!("[virtual display] the monitors' modes stay as macOS put them while a stream runs");
        return;
    }
    // Not the displays turned off meanwhile.
    if OFF.lock().unwrap_or_else(|e| e.into_inner()).is_empty() {
        restore_modes(before);
    }
}

/// The modes of this Mac's displays before the virtual screen joined.
static BEFORE: Mutex<Vec<(u32, ModeIs)>> = Mutex::new(Vec::new());

// ---- The Mac's own displays off while the virtual screen is shown ----
//
// CGSConfigureDisplayEnabled (the window server's, not in Apple's headers;
// what display managers use to "disconnect" a display): the display stays
// connected and listed (online) but leaves the desktop, so every window
// moves to the virtual screen, which becomes the main one. Until logout at
// most (a session configuration). A display turned off comes back only
// while another display exists: with the virtual screen gone first (an
// agent that was killed) macOS shows a placeholder display and no longer
// lists the monitor, until a virtual screen is made again. So the displays
// turned off are written down, and an agent that starts turns them on
// again (`restore_at_start`).

// ---- The Mac's own displays showing the virtual screen (mirroring) ----
//
// Apple's own display mirroring, the virtual screen as the one mirrored:
// it becomes the main display and holds every window, the monitors show
// its picture. Each keeps its own mode (measured 2026-12-24: the virtual
// screen at 75 Hz beside the monitor at 60 and at 240). macOS ends it by
// itself when the virtual screen goes, so nothing is left to restore after
// an agent that was killed.

/// The displays this agent made mirrors of the virtual screen.
static MIRRORS: Mutex<Vec<u32>> = Mutex::new(Vec::new());

fn set_mirror(display: u32, of: u32) -> Result<(), String> {
    unsafe {
        let mut config: *mut c_void = std::ptr::null_mut();
        if CGBeginDisplayConfiguration(&mut config) != 0 {
            return Err("macOS did not start a display configuration".into());
        }
        let r = CGConfigureDisplayMirrorOfDisplay(config, display, of);
        if r != 0 {
            CGCancelDisplayConfiguration(config);
            return Err(format!("macOS refused to mirror on display {display} ({r})"));
        }
        let r = CGCompleteDisplayConfiguration(config, FOR_SESSION);
        if r != 0 {
            return Err(format!("macOS did not apply the mirroring of display {display} ({r})"));
        }
    }
    Ok(())
}

/// Makes this Mac's displays show the virtual screen `keep` (its id as
/// `turn_on` gave it).
pub fn mirror_onto_monitors(keep: &str) -> Result<(), String> {
    let keep: u32 = keep.parse().map_err(|_| "the virtual screen has no display id")?;
    if !active_displays().contains(&keep) {
        return Err("the virtual screen is not on the desktop".into());
    }
    let mut mirrors = MIRRORS.lock().unwrap_or_else(|e| e.into_inner());
    for display in active_displays().into_iter().filter(|d| *d != keep) {
        match set_mirror(display, keep) {
            Ok(()) if wait_for(|| unsafe { CGDisplayMirrorsDisplay(display) } == keep, 3000) => mirrors.push(display),
            Ok(()) => log::warn!("[virtual display] display {display} does not show the virtual screen"),
            Err(e) => log::warn!("[virtual display] {e}"),
        }
    }
    if mirrors.is_empty() {
        return Err("no display took the virtual screen's picture".into());
    }
    Ok(())
}

/// Ends the mirroring (before the virtual screen goes, so the monitors are
/// laid out again once, not twice).
fn mirrors_end() {
    let mirrors: Vec<u32> = std::mem::take(&mut *MIRRORS.lock().unwrap_or_else(|e| e.into_inner()));
    for display in mirrors {
        // 0: of no display.
        if let Err(e) = set_mirror(display, 0) {
            log::warn!("[virtual display] {e}");
        }
    }
}

/// The displays this agent turned off.
static OFF: Mutex<Vec<u32>> = Mutex::new(Vec::new());

fn off_marker() -> Option<std::path::PathBuf> {
    Some(dirs::data_local_dir()?.join("lunaris-agent").join("virtual-display-monitors-off"))
}

type ConfigureEnabled = unsafe extern "C" fn(*mut c_void, u32, bool) -> i32;

fn configure_enabled() -> Option<ConfigureEnabled> {
    // RTLD_DEFAULT.
    let symbol = unsafe { libc::dlsym(-2isize as *mut c_void, c"CGSConfigureDisplayEnabled".as_ptr()) };
    (!symbol.is_null()).then(|| unsafe { std::mem::transmute::<*mut c_void, ConfigureEnabled>(symbol) })
}

fn online_displays() -> Vec<u32> {
    let mut ids = [0u32; 32];
    let mut count = 0u32;
    if unsafe { CGGetOnlineDisplayList(32, ids.as_mut_ptr(), &mut count) } != 0 {
        return Vec::new();
    }
    ids[..count as usize].to_vec()
}

fn set_enabled(display: u32, on: bool) -> Result<(), String> {
    let configure = configure_enabled().ok_or("this macOS cannot turn a display off")?;
    unsafe {
        let mut config: *mut c_void = std::ptr::null_mut();
        if CGBeginDisplayConfiguration(&mut config) != 0 {
            return Err("macOS did not start a display configuration".into());
        }
        let r = configure(config, display, on);
        if r != 0 {
            CGCancelDisplayConfiguration(config);
            return Err(format!("macOS refused display {display} ({r})"));
        }
        let r = CGCompleteDisplayConfiguration(config, FOR_SESSION);
        if r != 0 {
            return Err(format!("macOS did not apply the configuration of display {display} ({r})"));
        }
    }
    Ok(())
}

fn wait_for(what: impl Fn() -> bool, for_ms: u64) -> bool {
    let deadline = Instant::now() + Duration::from_millis(for_ms);
    while !what() {
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    true
}

/// Turns this Mac's displays off, all but the virtual screen `keep` (its
/// id as `turn_on` gave it), which must be on the desktop.
pub fn monitors_off(keep: &str) -> Result<(), String> {
    let keep: u32 = keep.parse().map_err(|_| "the virtual screen has no display id")?;
    if !active_displays().contains(&keep) {
        return Err("the virtual screen is not on the desktop".into());
    }
    configure_enabled().ok_or("this macOS cannot turn a display off")?;
    let others: Vec<u32> = active_displays().into_iter().filter(|d| *d != keep).collect();
    // Written down first: an agent that dies from here on leaves them off.
    if let Some(marker) = off_marker() {
        if let Some(dir) = marker.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&marker, others.iter().map(|d| d.to_string()).collect::<Vec<_>>().join("\n"));
    }
    let mut off = OFF.lock().unwrap_or_else(|e| e.into_inner());
    for display in others {
        match set_enabled(display, false) {
            Ok(()) => {
                wait_for(|| !active_displays().contains(&display), 2000);
                off.push(display);
            }
            Err(e) => log::warn!("[virtual display] display {display} stays on: {e}"),
        }
    }
    if off.is_empty() {
        if let Some(marker) = off_marker() {
            let _ = std::fs::remove_file(marker);
        }
        return Err("no display could be turned off".into());
    }
    Ok(())
}

/// Turns the displays `monitors_off` turned off on again (the virtual
/// screen must still be there).
fn monitors_on() {
    let off: Vec<u32> = std::mem::take(&mut *OFF.lock().unwrap_or_else(|e| e.into_inner()));
    if off.is_empty() {
        return;
    }
    let mut all = true;
    for display in off {
        all &= enable(display);
    }
    if all {
        if let Some(marker) = off_marker() {
            let _ = std::fs::remove_file(marker);
        }
    }
}

fn enable(display: u32) -> bool {
    match set_enabled(display, true) {
        Ok(()) if wait_for(|| active_displays().contains(&display), 5000) => {
            log::info!("[virtual display] display {display} is on again");
            true
        }
        Ok(()) => {
            log::warn!("[virtual display] display {display} was turned on, but macOS does not show it yet");
            false
        }
        Err(e) => {
            log::warn!("[virtual display] display {display} stays off: {e}");
            false
        }
    }
}

/// The agent starts: displays an agent before it turned off and did not
/// turn on again (it was killed) come back. macOS lists them only beside
/// another display, so a virtual screen is made for the moment.
pub fn restore_at_start() {
    let Some(marker) = off_marker() else { return };
    let Ok(text) = std::fs::read_to_string(&marker) else { return };
    let displays: Vec<u32> = text.lines().filter_map(|l| l.trim().parse().ok()).collect();
    let dark: Vec<u32> = displays.into_iter().filter(|d| !active_displays().contains(d)).collect();
    if dark.is_empty() {
        let _ = std::fs::remove_file(&marker);
        return;
    }
    log::info!("[virtual display] displays left off by the agent before: turning them on");
    match turn_on(Mode { width: 1920, height: 1080, fps: 60 }) {
        Ok(_) => {
            let mut all = true;
            for display in dark {
                if !wait_for(|| online_displays().contains(&display), 5000) {
                    // Not connected any more (unplugged meanwhile): nothing to turn on.
                    log::info!("[virtual display] display {display} is not connected any more");
                    continue;
                }
                all &= enable(display);
            }
            if all {
                let _ = std::fs::remove_file(&marker);
            }
            turn_off();
        }
        Err(e) => log::warn!("[virtual display] they stay off: {e}"),
    }
}
