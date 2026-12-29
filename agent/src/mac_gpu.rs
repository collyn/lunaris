//! A Mac with an AMD graphics card: the macOS driver's video encoder (VCN)
//! can hang. On a Hackintosh with an RX 6600 XT (2026-12-25) every stream in
//! H.265 ended in a frozen picture, GPU resets every 10 s ("Restart Channel:
//! VCN0EncLLQ", VTEncoderXPCServ) and, when a new capture started on the hung
//! GPU, a WindowServer watchdog panic. Others report the same hang with other
//! screen-sharing apps (NootedRed issue #27). Not every AMD Mac does, so it
//! is the Mac's own reports that tell: H.265 is offered until the video engine
//! was reset once, and never again on that Mac (kept in a file, macOS removes
//! old reports). Once it was reset since the Mac started, no new stream until
//! it is restarted (a new stream is what brings the panic).

use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tracing::info;

const REPORTS: &str = "/Library/Logs/DiagnosticReports";

/// Whether this Mac offers H.265: not once its video engine hung, unless
/// `LUNARIS_MAC_HEVC=1` asks for it.
pub fn hevc_allowed() -> bool {
    static ALLOWED: OnceLock<bool> = OnceLock::new();
    *ALLOWED.get_or_init(|| {
        if std::env::var("LUNARIS_MAC_HEVC").as_deref() == Ok("1") {
            return true;
        }
        let marker = dirs::data_local_dir().map(|d| d.join("lunaris-agent").join("mac-video-encoder-hung"));
        let hung = hung_once(marker.as_deref(), Path::new(REPORTS));
        if hung {
            info!("This Mac's video encoder has hung before: H.265 is not offered; LUNARIS_MAC_HEVC=1 offers it");
        }
        !hung
    })
}

/// Whether the video engine was ever reset: `marker` says so, or one of the
/// `reports` does, which is then written to `marker`.
fn hung_once(marker: Option<&Path>, reports: &Path) -> bool {
    if marker.is_some_and(Path::exists) {
        return true;
    }
    let Some(report) = video_reset_since(reports, UNIX_EPOCH) else { return false };
    if let Some(marker) = marker {
        if let Some(dir) = marker.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(e) = std::fs::write(marker, format!("{report}\n")) {
            tracing::warn!("{}: {}", marker.display(), e);
        }
    }
    true
}

/// A report in `dir`, written since `since`, of the video engine's reset.
fn video_reset_since(dir: &Path, since: SystemTime) -> Option<String> {
    std::fs::read_dir(dir).ok()?.flatten().find_map(|entry| {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".gpuRestart") || entry.metadata().and_then(|m| m.modified()).ok()? < since {
            return None;
        }
        // A report that cannot be read counts: the GPU was reset all the same.
        std::fs::read(entry.path()).map(|r| video_engine_reset(&String::from_utf8_lossy(&r))).unwrap_or(true).then_some(name)
    })
}

/// The sentence for the viewer when the video engine was reset since the
/// Mac started (its report in /Library/Logs/DiagnosticReports).
pub fn video_engine_hung() -> Option<String> {
    let report = video_reset_since(Path::new(REPORTS), boot_time()?)?;
    tracing::warn!("The Mac's video engine was reset since it started ({}): no new stream until it restarts", report);
    Some("This Mac's video encoder stopped working (its graphics card was reset). Restart the Mac, then connect again.".into())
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
    fn a_mac_whose_encoder_hung_once_is_remembered() {
        let dir = std::env::temp_dir().join(format!("lunaris-mac-gpu-{}", std::process::id()));
        let (reports, marker) = (dir.join("reports"), dir.join("data").join("hung"));
        std::fs::create_dir_all(&reports).unwrap();
        // No report, one of the drawing part, another kind of report: H.265 stays.
        assert!(!hung_once(Some(&marker), &reports));
        std::fs::write(reports.join("a.gpuRestart"), "Application: WindowServer\nRestart Channel: 0 GFX\n").unwrap();
        std::fs::write(reports.join("b.panic"), "Restart Channel: 17 VCN0EncLLQ\n").unwrap();
        assert!(!hung_once(Some(&marker), &reports) && !marker.exists());
        std::fs::write(reports.join("c.gpuRestart"), "Restart Channel: 17 VCN0EncLLQ\n").unwrap();
        assert_eq!(video_reset_since(&reports, SystemTime::now() + Duration::from_secs(60)), None);
        assert!(hung_once(Some(&marker), &reports));
        // Its report is gone later: still known.
        std::fs::remove_dir_all(&reports).unwrap();
        assert!(hung_once(Some(&marker), &reports));
        std::fs::remove_dir_all(&dir).unwrap();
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
