//! Whose a virtual display adapter is (Windows). Cloud computers often have
//! the same Virtual Display Driver as their only screen (`Root\MttVDD`, the
//! same hardware id as the one Lunaris makes): one that Lunaris did not
//! make is never updated, turned off or removed, and where there is one
//! Lunaris installs none: a driver's install and its settings' place are
//! shared by all its devices. Other programs' drivers (Parsec's) are not
//! touched and Lunaris's works beside them.

/// The driver's hardware id (its INF's).
pub const HARDWARE_ID: &str = "Root\\MttVDD";

/// How long before its settings' folder Lunaris's device may have been made
/// (it is made after it; clocks are set back at times).
const SLACK_SECS: i64 = 600;

#[derive(Clone, Debug, Default)]
pub struct Adapter {
    pub instance_id: String,
    pub hardware_ids: Vec<String>,
    /// When it was first installed here (Unix seconds).
    pub first_installed: Option<i64>,
}

impl Adapter {
    fn is_vdd(&self) -> bool {
        self.hardware_ids.iter().any(|id| id.eq_ignore_ascii_case(HARDWARE_ID))
    }
}

/// What Lunaris knows of its own device.
#[derive(Clone, Debug, Default)]
pub struct Known {
    /// The instance id written down when it was made (since 0.12.3).
    pub recorded: Option<String>,
    /// The driver reads Lunaris's settings (what older versions leave).
    pub path_is_ours: bool,
    /// When the folder of those settings was made (Unix seconds).
    pub folder_made: Option<i64>,
}

/// The device Lunaris made. Older versions wrote nothing down, and took
/// over another program's device: that one was there before the settings'
/// folder, their own came right after it.
pub fn own<'a>(adapters: &'a [Adapter], known: &Known) -> Option<&'a Adapter> {
    let mut vdd = adapters.iter().filter(|a| a.is_vdd());
    if let Some(id) = &known.recorded {
        return vdd.find(|a| a.instance_id.eq_ignore_ascii_case(id));
    }
    let folder = known.folder_made.filter(|_| known.path_is_ours)?;
    vdd.find(|a| a.first_installed.is_some_and(|at| at >= folder - SLACK_SECS))
}

/// Another program's Virtual Display Driver devices.
pub fn foreign_vdd<'a>(adapters: &'a [Adapter], known: &Known) -> Vec<&'a Adapter> {
    let own = own(adapters, known).map(|a| a.instance_id.as_str());
    adapters.iter().filter(|a| a.is_vdd() && Some(a.instance_id.as_str()) != own).collect()
}

/// The version of an INF (`DriverVer = 12/03/2026,26.12.3.103`); UTF-16
/// with its mark, as the driver's are, or plain text.
pub fn inf_version(inf: &[u8]) -> Option<String> {
    let inf = match inf.strip_prefix(&[0xff, 0xfe]) {
        Some(rest) => String::from_utf16_lossy(&rest.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        None => String::from_utf8_lossy(inf).into_owned(),
    };
    inf.lines().find_map(|l| {
        let (key, value) = l.split_once('=')?;
        if !key.trim().eq_ignore_ascii_case("DriverVer") {
            return None;
        }
        let version = value.split(';').next()?.split(',').nth(1)?.trim();
        (!version.is_empty()).then(|| version.to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adapter(instance: &str, hardware: &str, at: i64) -> Adapter {
        Adapter { instance_id: instance.into(), hardware_ids: vec![hardware.into()], first_installed: Some(at) }
    }

    const CARD: &str = "PCI\\VEN_1002&DEV_73FF\\6&39";

    #[test]
    fn a_cloud_computers_own_screen_is_left_alone() {
        let there = [adapter(CARD, "PCI\\VEN_1002", 1), adapter("ROOT\\DISPLAY\\0000", "Root\\MttVDD", 1_000)];
        let fresh = Known::default();
        assert!(own(&there, &fresh).is_none());
        assert_eq!(foreign_vdd(&there, &fresh)[0].instance_id, "ROOT\\DISPLAY\\0000");
        // Taken over by an older Lunaris, months later.
        let taken = Known { recorded: None, path_is_ours: true, folder_made: Some(9_000_000) };
        assert!(own(&there, &taken).is_none());
        assert_eq!(foreign_vdd(&there, &taken).len(), 1);
    }

    #[test]
    fn the_one_an_older_lunaris_made_is_its_own() {
        let there = [
            adapter("ROOT\\DISPLAY\\0000", "Root\\Parsec\\VDA", 1_000),
            adapter("ROOT\\DISPLAY\\0001", "root\\mttvdd", 9_000_004),
        ];
        let known = Known { recorded: None, path_is_ours: true, folder_made: Some(9_000_000) };
        assert_eq!(own(&there, &known).unwrap().instance_id, "ROOT\\DISPLAY\\0001");
        assert!(foreign_vdd(&there, &known).is_empty(), "Parsec's is another driver");
        let elsewhere = Known { path_is_ours: false, ..known };
        assert!(own(&there, &elsewhere).is_none(), "the driver reads another program's settings");
    }

    #[test]
    fn what_was_written_down_counts_first() {
        let there = [
            adapter("ROOT\\DISPLAY\\0000", "Root\\MttVDD", 9_000_000),
            adapter("ROOT\\DISPLAY\\0001", "Root\\MttVDD", 9_000_000),
        ];
        let known = Known { recorded: Some("root\\display\\0001".into()), path_is_ours: true, folder_made: Some(9_000_000) };
        assert_eq!(own(&there, &known).unwrap().instance_id, "ROOT\\DISPLAY\\0001");
        assert_eq!(foreign_vdd(&there, &known)[0].instance_id, "ROOT\\DISPLAY\\0000");
    }

    #[test]
    fn the_version_in_an_inf() {
        let text = "[Version]\r\nDriverVer = 12/03/2026,26.12.3.103 ; x\r\n";
        assert_eq!(inf_version(text.as_bytes()).as_deref(), Some("26.12.3.103"));
        let utf16: Vec<u8> = "\u{feff}".encode_utf16().chain(text.encode_utf16()).flat_map(u16::to_le_bytes).collect();
        assert_eq!(inf_version(&utf16).as_deref(), Some("26.12.3.103"));
        assert_eq!(inf_version(b"DriverVer=\n"), None);
    }
}
