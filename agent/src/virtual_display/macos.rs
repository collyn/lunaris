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
        // It joins the active displays a moment later.
        let deadline = Instant::now() + Duration::from_secs(5);
        while !active_displays().contains(&id) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(100));
        }
        Ok(id.to_string())
    }
}

pub fn turn_off() {
    // Releasing the object takes the display away.
    let held = HELD.lock().unwrap_or_else(|e| e.into_inner()).take();
    drop(held);
}
