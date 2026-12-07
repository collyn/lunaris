//! Windows' pointer acceleration ("Enhance pointer precision"), off while
//! the game mouse is plugged in.
//!
//! The viewer's moves are already the moves of a pointer: the viewer's own
//! computer has put its acceleration into them. Windows then put its own on
//! top, as on any mouse: the same way of the hand (320 pixels of the
//! picture) moved the pointer 242 pixels when slow and 844 when fast, and it
//! "drifted" (2026-12-07). Without it one pixel of the viewer is one pixel
//! here, at the default pointer speed. Games that read the mouse raw never
//! saw the acceleration.
//!
//! It is the session's setting that changes, not the saved one (no
//! SPIF_UPDATEINIFILE): signing out brings the user's own back whatever
//! happens. It is put back when the mouse is unplugged; what it was is also
//! kept in a file, for an agent that ended in between.

use std::sync::Mutex;

/// What the setting was before the game mouse: SPI_GETMOUSE's two
/// thresholds and the acceleration.
static BEFORE: Mutex<Option<[i32; 3]>> = Mutex::new(None);

fn parse(text: &str) -> Option<[i32; 3]> {
    let mut numbers = text.split_whitespace().map(|n| n.parse::<i32>());
    let values = [numbers.next()?.ok()?, numbers.next()?.ok()?, numbers.next()?.ok()?];
    // Only what Windows itself gives: thresholds 0..=20, acceleration 0..=2.
    (numbers.next().is_none() && values[..2].iter().all(|v| (0..=20).contains(v)) && (0..=2).contains(&values[2]))
        .then_some(values)
}

fn format(values: [i32; 3]) -> String {
    format!("{} {} {}", values[0], values[1], values[2])
}

#[cfg(target_os = "windows")]
mod system {
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETMOUSE, SPI_SETMOUSE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };

    pub fn get() -> Option<[i32; 3]> {
        let mut values = [0i32; 3];
        // SAFETY: SPI_GETMOUSE writes three integers to the buffer given.
        unsafe {
            SystemParametersInfoW(
                SPI_GETMOUSE,
                0,
                Some(values.as_mut_ptr().cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .ok()
        .map(|_| values)
    }

    pub fn set(mut values: [i32; 3]) -> bool {
        // SAFETY: SPI_SETMOUSE reads three integers from the buffer given.
        unsafe {
            SystemParametersInfoW(
                SPI_SETMOUSE,
                0,
                Some(values.as_mut_ptr().cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .is_ok()
    }

    pub fn file() -> std::path::PathBuf {
        std::env::temp_dir().join("lunaris-pointer-acceleration.txt")
    }
}

/// The game mouse is plugged in: no acceleration (nothing to do when the
/// user has none, or it is off already).
#[cfg(target_os = "windows")]
pub fn make_plain() {
    let mut before = BEFORE.lock().unwrap();
    if before.is_some() {
        return;
    }
    let Some(now) = system::get() else {
        log::warn!("Game mouse: the pointer acceleration of Windows could not be read");
        return;
    };
    if now[2] == 0 {
        return;
    }
    // Kept first: an agent that ends after the change can still undo it.
    if let Err(e) = std::fs::write(system::file(), format(now)) {
        log::warn!("Game mouse: the pointer acceleration is left on (its setting could not be kept: {e})");
        return;
    }
    if system::set([0, 0, 0]) {
        log::info!("Game mouse: pointer acceleration of Windows off while it is plugged in (was {})", format(now));
        *before = Some(now);
    } else {
        let _ = std::fs::remove_file(system::file());
        log::warn!("Game mouse: the pointer acceleration of Windows could not be turned off");
    }
}

/// The game mouse is unplugged, or the agent starts: the setting as it was
/// (also the one an agent that ended left in its file).
#[cfg(target_os = "windows")]
pub fn restore() {
    let mut before = BEFORE.lock().unwrap();
    let values = match before.take() {
        Some(values) => Some(values),
        None => std::fs::read_to_string(system::file()).ok().and_then(|text| parse(&text)),
    };
    let Some(values) = values else {
        return;
    };
    if system::set(values) {
        log::info!("Game mouse: pointer acceleration of Windows back ({})", format(values));
        let _ = std::fs::remove_file(system::file());
    } else {
        // Tried again at the next change.
        *before = Some(values);
        log::warn!("Game mouse: the pointer acceleration of Windows could not be put back");
    }
}

#[cfg(test)]
mod tests {
    use super::{format, parse};

    #[test]
    fn the_kept_setting_reads_back() {
        assert_eq!(parse(&format([6, 10, 1])), Some([6, 10, 1]));
        assert_eq!(parse("0 0 0\n"), Some([0, 0, 0]));
        // Not a setting of Windows: nothing is set from it.
        for bad in ["", "6 10", "6 10 1 4", "6 10 x", "6 10 9", "-1 10 1", "600 10 1"] {
            assert_eq!(parse(bad), None, "{bad:?}");
        }
    }
}
