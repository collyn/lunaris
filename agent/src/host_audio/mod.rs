//! "Mute this computer while I control it": the viewer asks, the sound
//! stops coming out of this computer's speakers and still goes to the
//! viewer (the capture records what is played, not what is heard).
//!
//! Windows, as Sunshine does: when a virtual speaker is installed (Steam
//! Streaming Speakers; installed from Steam's folder when Steam has it) it
//! becomes the output device for the session, and the capture follows it;
//! without one the output device is muted (Windows' loopback capture is
//! taken before its volume and mute). A device that becomes the default
//! meanwhile (headphones plugged in) is turned away again.
//! Either is undone when the last session that asked ends, and at the next
//! start of an agent that stopped before it could.

use std::sync::Mutex;

#[cfg(windows)]
mod windows;

/// How many sessions want this computer quiet.
static USERS: Mutex<usize> = Mutex::new(0);

/// A session's wish: set by its viewer (`{"type":"host_mute","value":1}`),
/// let go when it ends.
#[derive(Default)]
pub struct SessionMute(Mutex<bool>);

impl SessionMute {
    pub fn set(&self, on: bool) {
        let mut wanted = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if *wanted != on {
            *wanted = on;
            change(on);
        }
    }
}

impl Drop for SessionMute {
    fn drop(&mut self) {
        if *self.0.get_mut().unwrap_or_else(|e| e.into_inner()) {
            change(false);
        }
    }
}

/// One session more (`on`) or less wants the sound off: the first mutes,
/// the last brings it back.
fn change(on: bool) {
    let mut users = USERS.lock().unwrap_or_else(|e| e.into_inner());
    let before = *users;
    *users = if on { before + 1 } else { before.saturating_sub(1) };
    // Under the lock: a mute and an unmute never overlap.
    if before == 0 && *users == 1 {
        quiet();
    } else if before == 1 && *users == 0 {
        restore();
    }
}

fn quiet() {
    #[cfg(windows)]
    match windows::quiet() {
        Ok(how) => {
            log::info!("[host sound] off here: {how}");
            std::thread::spawn(keep_quiet);
        }
        Err(e) => log::warn!("[host sound] could not be turned off: {e}"),
    }
    #[cfg(not(windows))]
    log::info!("[host sound] this computer cannot mute itself for the viewer yet");
}

/// While a session wants the sound off, it stays off (checked every 2 s).
#[cfg(windows)]
fn keep_quiet() {
    loop {
        std::thread::sleep(std::time::Duration::from_secs(2));
        // Under the lock: never after (or during) the restore.
        let users = USERS.lock().unwrap_or_else(|e| e.into_inner());
        if *users == 0 {
            return;
        }
        match windows::keep_quiet() {
            Ok(Some(what)) => log::info!("[host sound] {what}"),
            Ok(None) => {}
            Err(e) => log::debug!("[host sound] check: {e}"),
        }
    }
}

fn restore() {
    #[cfg(windows)]
    match windows::restore() {
        Ok(()) => log::info!("[host sound] back on here"),
        Err(e) => log::warn!("[host sound] could not be brought back: {e}"),
    }
}

/// The agent starts: the sound an agent that stopped left off comes back.
pub fn restore_at_start() {
    #[cfg(windows)]
    if let Err(e) = windows::restore() {
        log::warn!("[host sound] could not be brought back: {e}");
    }
}

/// `lunaris-agent host-sound off|on|status|keep` (for testing).
pub fn run_cli(action: &str) -> Result<(), String> {
    #[cfg(windows)]
    return match action {
        "off" => windows::quiet().map(|how| println!("off: {how}")),
        "on" => windows::restore().map(|()| println!("on")),
        "status" => windows::status().map(|s| println!("{s}")),
        // One check of the watcher a session's mute runs.
        "keep" => windows::keep_quiet().map(|what| println!("{}", what.as_deref().unwrap_or("nothing to do"))),
        _ => Err("host-sound off|on|status|keep".into()),
    };
    #[cfg(not(windows))]
    {
        let _ = action;
        Err("Not on this system yet.".into())
    }
}
