//! A Mac with an AMD graphics card: the macOS driver's video encoder (VCN)
//! can hang. On a Hackintosh with an RX 6600 XT (2026-12-25) every stream in
//! H.265 ended in a frozen picture, GPU resets every 10 s ("Restart Channel:
//! VCN0EncLLQ", VTEncoderXPCServ) and, when a new capture started on the hung
//! GPU, a WindowServer watchdog panic. Others report the same hang with other
//! screen-sharing apps (NootedRed issue #27). So: no H.265 on such a Mac, and
//! once the video engine has been reset since the Mac started, no new stream
//! until it is restarted (a new stream is what brings the panic).

use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tracing::info;

/// Whether this Mac offers H.265: not with an AMD graphics card, unless
/// `LUNARIS_MAC_HEVC=1` asks for it.
pub fn hevc_allowed() -> bool {
    static ALLOWED: OnceLock<bool> = OnceLock::new();
    *ALLOWED.get_or_init(|| {
        if std::env::var("LUNARIS_MAC_HEVC").as_deref() == Ok("1") {
            return true;
        }
        let amd = amd_graphics();
        if amd {
            info!("AMD graphics card: H.265 is not offered (its macOS video encoder hangs); LUNARIS_MAC_HEVC=1 offers it");
        }
        !amd
    })
}

fn amd_graphics() -> bool {
    std::process::Command::new("/usr/sbin/ioreg")
        .args(["-r", "-c", "IOAccelerator", "-d", "1"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("AMDRadeon"))
        .unwrap_or(false)
}

/// The sentence for the viewer when the video engine was reset since the
/// Mac started (its report in /Library/Logs/DiagnosticReports).
pub fn video_engine_hung() -> Option<String> {
    let started = boot_time()?;
    let reports = std::fs::read_dir("/Library/Logs/DiagnosticReports").ok()?;
    for entry in reports.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".gpuRestart") {
            continue;
        }
        let Ok(modified) = entry.metadata().and_then(|m| m.modified()) else { continue };
        if modified < started {
            continue;
        }
        // A report that cannot be read counts: the GPU was reset all the same.
        let video = std::fs::read_to_string(entry.path()).map(|r| video_engine_reset(&r)).unwrap_or(true);
        if video {
            tracing::warn!("The Mac's video engine was reset since it started ({}): no new stream until it restarts", name);
            return Some(
                "This Mac's video encoder stopped working (its graphics card was reset). Restart the Mac, then connect again."
                    .into(),
            );
        }
    }
    None
}

/// A GPU restart report whose hung channel is the video engine (every report
/// lists all channels, the VCN ones too: only the restart line tells).
fn video_engine_reset(report: &str) -> bool {
    report
        .lines()
        .filter(|l| l.starts_with("Restart Channel:") || l.starts_with("Application:"))
        .any(|l| l.contains("VCN") || l.contains("VTEncoderXPC") || l.contains("VTDecoderXPC"))
}

fn boot_time() -> Option<SystemTime> {
    let out = std::process::Command::new("/usr/sbin/sysctl").args(["-n", "kern.boottime"]).output().ok()?;
    boot_seconds(&String::from_utf8_lossy(&out.stdout)).map(|s| UNIX_EPOCH + Duration::from_secs(s))
}

/// `{ sec = 1798195946, usec = 703981 } Fri Dec 25 17:52:26 2026` -> seconds.
fn boot_seconds(text: &str) -> Option<u64> {
    let rest = text.split("sec = ").nth(1)?;
    rest.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_boot_time_is_read() {
        assert_eq!(boot_seconds("{ sec = 1798195946, usec = 703981 } Fri Dec 25 17:52:26 2026\n"), Some(1798195946));
        assert_eq!(boot_seconds("nonsense"), None);
    }

    #[test]
    fn only_a_reset_of_the_video_engine_counts() {
        let encoder = "Application:         \nRestart Channel: 17 VCN0EncLLQ\n[15] Channel: VCN0Dec (HW [15]);\n";
        let named = "Application:         VTEncoderXPCServ\nSignature: 2\n";
        let graphics = "Application:         WindowServer\nRestart Channel: 0 GFX\n[15] Channel: VCN0Dec (HW [15]);\n";
        assert!(video_engine_reset(encoder));
        assert!(video_engine_reset(named));
        assert!(!video_engine_reset(graphics));
    }
}
