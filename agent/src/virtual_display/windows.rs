//! The virtual screen on Windows: the Virtual Display Driver (VirtualDrivers,
//! MIT; an IddCx user-mode driver, its catalog signed by SignPath
//! Foundation), from `drivers\vdd` beside the agent; on Windows 10 from
//! `drivers\vdd-win10` (an older release of it: 26.12.x makes no monitor
//! there and crashes in WUDFHost, 24.12.24 works).
//!
//! - Only the device Lunaris made is touched (`whose.rs`): cloud computers
//!   have the same driver as their own screen. Where another program uses
//!   it, nothing is installed.
//! - `install` (the installer runs `lunaris-agent virtual-display install`
//!   elevated): makes its root device `Root\MttVDD`, disabled, and installs
//!   the driver on it. The catalog's signer is trusted only while the
//!   driver is installed (Windows would ask "install this device
//!   software?" otherwise, and a silent install cannot answer): it is
//!   removed from Trusted Publishers again unless it was there before.
//! - `turn_on`: writes the driver's settings with the stream's mode, enables
//!   the device, waits for its display and sets the mode on it.
//! - `turn_off`: disables the device and lets Windows lay the monitors out as
//!   it last saw them (the layout without the virtual screen is never
//!   saved over).

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use windows::core::PCWSTR;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Security::Cryptography::*;
use windows::Win32::System::Registry::*;

use super::whose::{self, Adapter, Known, HARDWARE_ID};
use super::Mode;

/// Its device's description (the INF's DeviceName), which is also the
/// adapter's name in EnumDisplayDevices.
const DEVICE_STRING: &str = "Virtual Display Driver";
/// Where the driver reads the folder of its settings.
const DRIVER_KEY: &str = "SOFTWARE\\MikeTheTech\\VirtualDisplayDriver";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// Windows builds before this one are Windows 10.
const FIRST_WINDOWS_11_BUILD: u32 = 22000;

/// The folders of the driver's files beside the agent, in the order this
/// Windows takes them: `drivers\vdd-win10` first on Windows 10.
fn driver_folders(build: u32) -> [&'static str; 2] {
    if build < FIRST_WINDOWS_11_BUILD {
        ["vdd-win10", "vdd"]
    } else {
        ["vdd", "vdd-win10"]
    }
}

/// This Windows's build number (0 when it cannot be read).
fn windows_build() -> u32 {
    let key = wide("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
    let name = wide("CurrentBuildNumber");
    let mut buf = [0u16; 32];
    let mut size = (buf.len() * 2) as u32;
    let r = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr()), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size))
    };
    if r != ERROR_SUCCESS {
        return 0;
    }
    from_wide(&buf).trim().parse().unwrap_or(0)
}

/// The installer's driver folders that are there, the one for this
/// Windows first.
fn driver_dirs() -> Vec<PathBuf> {
    let Some(base) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|dir| dir.join("drivers"))) else {
        return Vec::new();
    };
    driver_folders(windows_build()).iter().map(|name| base.join(name)).filter(|dir| dir.join("MttVDD.inf").is_file()).collect()
}

/// The driver's files for this Windows.
fn driver_dir() -> Option<PathBuf> {
    driver_dirs().into_iter().next()
}

/// The folder of the driver's settings: %ProgramData%\Lunaris\vdd.
fn config_dir() -> PathBuf {
    let program_data = std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into());
    PathBuf::from(program_data).join("Lunaris").join("vdd")
}

/// Written while the agent has the screen on: an agent that stops without
/// turning it off finds it at its next start.
fn on_marker() -> PathBuf {
    config_dir().join("on")
}

/// The driver's device: its device info set (owned) and instance id.
struct Device {
    set: HDEVINFO,
    data: SP_DEVINFO_DATA,
    instance_id: String,
}

impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            let _ = SetupDiDestroyDeviceInfoList(self.set);
        }
    }
}

fn hardware_ids(set: HDEVINFO, data: &SP_DEVINFO_DATA) -> Vec<String> {
    let mut buf = vec![0u8; 2048];
    let mut kind = 0u32;
    let ok = unsafe { SetupDiGetDeviceRegistryPropertyW(set, data, SPDRP_HARDWAREID, Some(&mut kind), Some(&mut buf), None) };
    if ok.is_err() {
        return Vec::new();
    }
    let words: Vec<u16> = buf.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    words.split(|&c| c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
}

/// When a device was first installed here (Unix seconds).
fn first_installed(set: HDEVINFO, data: &SP_DEVINFO_DATA) -> Option<i64> {
    // DEVPKEY_Device_FirstInstallDate
    let key = DEVPROPKEY { fmtid: windows::core::GUID::from_u128(0x83da6326_97a6_4088_9453_a1923f573b29), pid: 101 };
    let mut kind = Default::default();
    let mut buf = [0u8; 8];
    unsafe { SetupDiGetDevicePropertyW(set, data, &key, &mut kind, Some(&mut buf), None, 0) }.ok()?;
    // FILETIME: 100 ns since 1601.
    Some((u64::from_le_bytes(buf) / 10_000_000) as i64 - 11_644_473_600)
}

/// Runs `f` on this computer's display adapters until it gives something.
/// The set goes to `f`'s device only when it takes it.
fn on_adapters<T>(mut f: impl FnMut(HDEVINFO, &SP_DEVINFO_DATA, String) -> Option<T>) -> Option<T> {
    unsafe {
        let set = SetupDiGetClassDevsW(Some(&GUID_DEVCLASS_DISPLAY), PCWSTR::null(), None, DIGCF_PRESENT).ok()?;
        let mut index = 0;
        loop {
            let mut data = SP_DEVINFO_DATA { cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInfo(set, index, &mut data).is_err() {
                let _ = SetupDiDestroyDeviceInfoList(set);
                return None;
            }
            index += 1;
            let mut id = vec![0u16; 512];
            if SetupDiGetDeviceInstanceIdW(set, &data, Some(&mut id), None).is_err() {
                continue;
            }
            if let Some(found) = f(set, &data, from_wide(&id)) {
                return Some(found);
            }
        }
    }
}

fn adapters() -> Vec<Adapter> {
    let mut all = Vec::new();
    on_adapters::<()>(|set, data, instance_id| {
        all.push(Adapter { instance_id, hardware_ids: hardware_ids(set, data), first_installed: first_installed(set, data) });
        None
    });
    all
}

fn device(instance_id: &str) -> Option<Device> {
    on_adapters(|set, data, id| id.eq_ignore_ascii_case(instance_id).then(|| Device { set, data: *data, instance_id: id }))
}

/// Where the instance id of the device Lunaris made is written down.
fn device_note() -> PathBuf {
    config_dir().join("device")
}

/// The settings' folder the driver is pointed at.
fn driver_path() -> Option<String> {
    let key = wide(DRIVER_KEY);
    let name = wide("VDDPATH");
    let mut buf = [0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    let r = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr()), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size))
    };
    (r == ERROR_SUCCESS).then(|| from_wide(&buf))
}

fn known() -> Known {
    let unix = |t: std::time::SystemTime| t.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs() as i64);
    Known {
        recorded: std::fs::read_to_string(device_note()).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
        path_is_ours: driver_path().is_some_and(|p| p.trim_end_matches('\\').eq_ignore_ascii_case(&config_dir().to_string_lossy())),
        folder_made: std::fs::metadata(config_dir()).ok().and_then(|m| m.created().ok()).and_then(unix),
    }
}

/// The device Lunaris made (present, disabled or not).
fn find_device() -> Option<Device> {
    let adapters = adapters();
    let id = whose::own(&adapters, &known())?.instance_id.clone();
    device(&id)
}

/// The driver no longer reads Lunaris's settings (its own place again).
fn forget_driver_path() {
    let key = wide(DRIVER_KEY);
    let name = wide("VDDPATH");
    unsafe {
        let _ = RegDeleteKeyValueW(HKEY_LOCAL_MACHINE, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr()));
    }
}

/// Versions before 0.12.3 took another program's Virtual Display Driver for
/// their own: pointed it at their settings and turned it off. It gets its
/// own settings and runs again.
fn give_back(adapters: &[Adapter], known: &Known) {
    if !known.path_is_ours || whose::own(adapters, known).is_some() {
        return;
    }
    let taken = whose::foreign_vdd(adapters, known);
    if taken.is_empty() {
        return;
    }
    forget_driver_path();
    for a in taken {
        let Some(node) = device(&a.instance_id).and_then(|d| devnode(&d).ok()) else { continue };
        if !running(node) {
            match enable(node, true) {
                Ok(()) => eprintln!("Turned {} on again: another program's screen, turned off by an earlier Lunaris.", a.instance_id),
                Err(e) => eprintln!("{}: {e}", a.instance_id),
            }
        }
    }
}

/// The version of the driver a device runs with.
fn driver_version(device: &Device) -> Option<String> {
    let mut buf = vec![0u8; 512];
    unsafe { SetupDiGetDeviceRegistryPropertyW(device.set, &device.data, SPDRP_DRIVER, None, Some(&mut buf), None) }.ok()?;
    let words: Vec<u16> = buf.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let key = wide(&format!("SYSTEM\\CurrentControlSet\\Control\\Class\\{}", from_wide(&words)));
    let name = wide("DriverVersion");
    let mut value = [0u16; 128];
    let mut size = (value.len() * 2) as u32;
    let r = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr()), RRF_RT_REG_SZ, None, Some(value.as_mut_ptr() as *mut _), Some(&mut size))
    };
    (r == ERROR_SUCCESS).then(|| from_wide(&value))
}

/// Another program has this driver too: its settings' place is shared, so
/// Lunaris's screen stays off.
fn shared_driver() -> bool {
    !whose::foreign_vdd(&adapters(), &known()).is_empty()
}

/// Whether the virtual screen can be shown: Lunaris's device was made (the
/// installer did it) and no other program uses the driver.
pub fn installed() -> bool {
    find_device().is_some() && !shared_driver()
}

fn devnode(device: &Device) -> Result<u32, String> {
    let id = wide(&device.instance_id);
    let mut node = 0u32;
    let r = unsafe { CM_Locate_DevNodeW(&mut node, PCWSTR(id.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) };
    if r != CR_SUCCESS {
        return Err(format!("the virtual screen's device was not found (CONFIGRET {})", r.0));
    }
    Ok(node)
}

/// Whether the device runs (enabled and started).
fn running(node: u32) -> bool {
    let mut status = CM_DEVNODE_STATUS_FLAGS(0);
    let mut problem = CM_PROB(0);
    let r = unsafe { CM_Get_DevNode_Status(&mut status, &mut problem, node, 0) };
    r == CR_SUCCESS && status.0 & DN_STARTED.0 != 0 && problem != CM_PROB_DISABLED
}

fn enable(node: u32, on: bool) -> Result<(), String> {
    let r = unsafe { if on { CM_Enable_DevNode(node, 0) } else { CM_Disable_DevNode(node, CM_DISABLE_PERSIST) } };
    if r != CR_SUCCESS {
        return Err(format!("the virtual screen's device could not be {} (CONFIGRET {})", if on { "enabled" } else { "disabled" }, r.0));
    }
    Ok(())
}

/// Points the driver at its settings' folder.
fn set_driver_path() -> Result<(), String> {
    let dir = config_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    // The driver runs as LOCAL SERVICE (S-1-5-19), which may not read
    // %ProgramData%\Lunaris (SYSTEM and administrators only): without this
    // it starts without its settings and Windows never gets a monitor.
    // By its full path, as the other system tools the agent runs.
    let system = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| "C:\\Windows".into());
    let granted = std::process::Command::new(system.join("System32").join("icacls.exe"))
        .arg(&dir)
        .args(["/grant", "*S-1-5-19:(OI)(CI)RX", "/Q"])
        .stdout(std::process::Stdio::null())
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .status();
    if !granted.is_ok_and(|s| s.success()) {
        return Err(format!("the driver could not be let read {}", dir.display()));
    }
    let key_name = wide(DRIVER_KEY);
    let mut key = HKEY::default();
    unsafe {
        let r = RegCreateKeyExW(HKEY_LOCAL_MACHINE, PCWSTR(key_name.as_ptr()), None, PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut key, None);
        if r != ERROR_SUCCESS {
            return Err(format!("the driver's registry key could not be written ({})", r.0));
        }
        let value: Vec<u8> = wide(&dir.to_string_lossy()).iter().flat_map(|c| c.to_le_bytes()).collect();
        let name = wide("VDDPATH");
        let r = RegSetValueExW(key, PCWSTR(name.as_ptr()), None, REG_SZ, Some(&value));
        let _ = RegCloseKey(key);
        if r != ERROR_SUCCESS {
            return Err(format!("the driver's folder could not be set ({})", r.0));
        }
    }
    Ok(())
}

fn write_settings(mode: Mode) -> Result<(), String> {
    set_driver_path()?;
    let path = config_dir().join("vdd_settings.xml");
    std::fs::write(&path, super::settings_xml::render(mode, main_adapter().as_deref())).map_err(|e| format!("{}: {e}", path.display()))
}

/// The adapter of the main monitor (its name as DXGI gives it).
fn main_adapter() -> Option<String> {
    let mut i = 0;
    loop {
        let mut dd = DISPLAY_DEVICEW { cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        if !unsafe { EnumDisplayDevicesW(PCWSTR::null(), i, &mut dd, 0) }.as_bool() {
            return None;
        }
        i += 1;
        let name = from_wide(&dd.DeviceString);
        if (dd.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE).0 != 0 && name != DEVICE_STRING && !name.is_empty() {
            return Some(name);
        }
    }
}

/// The catalog's signer, trusted while the driver is installed. Returns the
/// certificate added (to remove again), None when it was trusted already.
struct TrustedSigner {
    store: HCERTSTORE,
    added: *const CERT_CONTEXT,
}

impl Drop for TrustedSigner {
    fn drop(&mut self) {
        unsafe {
            if !self.added.is_null() {
                // Deleting frees the context.
                let _ = CertDeleteCertificateFromStore(self.added);
            }
            let _ = CertCloseStore(Some(self.store), 0);
        }
    }
}

fn trust_signer(catalog: &std::path::Path) -> Result<TrustedSigner, String> {
    let path = wide(&catalog.to_string_lossy());
    let encoding = CERT_QUERY_ENCODING_TYPE(X509_ASN_ENCODING.0 | PKCS_7_ASN_ENCODING.0);
    unsafe {
        let mut cat_store = HCERTSTORE::default();
        let mut msg: *mut core::ffi::c_void = std::ptr::null_mut();
        CryptQueryObject(
            CERT_QUERY_OBJECT_FILE,
            path.as_ptr() as *const _,
            // A catalog is a signed PKCS #7 (asked as "any content", it is
            // taken for a CTL, which comes without the message).
            CERT_QUERY_CONTENT_FLAG_PKCS7_SIGNED,
            CERT_QUERY_FORMAT_FLAG_BINARY,
            0,
            None,
            None,
            None,
            Some(&mut cat_store),
            Some(&mut msg),
            None,
        )
        .map_err(|e| format!("the driver's catalog could not be read: {e}"))?;
        if msg.is_null() || cat_store.is_invalid() {
            return Err("the driver's catalog is not a signed message".into());
        }
        // The signer: its issuer and serial number.
        let mut size = 0u32;
        CryptMsgGetParam(msg, CMSG_SIGNER_CERT_INFO_PARAM, 0, None, &mut size).map_err(|e| format!("the catalog has no signer: {e}"))?;
        let mut info = vec![0u8; size as usize];
        CryptMsgGetParam(msg, CMSG_SIGNER_CERT_INFO_PARAM, 0, Some(info.as_mut_ptr() as *mut _), &mut size).map_err(|e| format!("the catalog has no signer: {e}"))?;
        let signer = CertGetSubjectCertificateFromStore(cat_store, encoding, info.as_ptr() as *const CERT_INFO);
        let _ = CryptMsgClose(Some(msg));
        if signer.is_null() {
            let _ = CertCloseStore(Some(cat_store), 0);
            return Err("the catalog's signer certificate is not in it".into());
        }
        let store_name = wide("TrustedPublisher");
        let store = CertOpenStore(
            CERT_STORE_PROV_SYSTEM_W,
            CERT_QUERY_ENCODING_TYPE(0),
            None,
            CERT_OPEN_STORE_FLAGS(CERT_SYSTEM_STORE_LOCAL_MACHINE_ID << CERT_SYSTEM_STORE_LOCATION_SHIFT),
            Some(store_name.as_ptr() as *const _),
        )
        .map_err(|e| format!("Trusted Publishers could not be opened: {e}"))?;
        let present = CertFindCertificateInStore(store, encoding, 0, CERT_FIND_EXISTING, Some(signer as *const _), None);
        let mut added: *mut CERT_CONTEXT = std::ptr::null_mut();
        let result = if !present.is_null() {
            let _ = CertFreeCertificateContext(Some(present));
            Ok(())
        } else {
            CertAddCertificateContextToStore(Some(store), signer, CERT_STORE_ADD_NEW, Some(&mut added))
                .map_err(|e| format!("the driver's signer could not be trusted: {e}"))
        };
        let _ = CertFreeCertificateContext(Some(signer));
        let _ = CertCloseStore(Some(cat_store), 0);
        result.map(|()| TrustedSigner { store, added })
    }
}

/// `lunaris-agent virtual-display install`: the device, its driver, off.
pub fn install() -> Result<(), String> {
    let dir = driver_dir().ok_or("the driver's files are not beside the agent (drivers\\vdd)")?;
    let inf = dir.join("MttVDD.inf");
    // %ProgramData%\Lunaris for SYSTEM and administrators only before the
    // driver's settings go into it: the installer runs this before the
    // service is installed, and a folder made here plainly would take
    // ProgramData's permissions (every user may create files in it), or be
    // one somebody made before (a link is refused).
    crate::win_service::secure_data_dir()?;
    let (there, known) = (adapters(), known());
    give_back(&there, &known);
    if let Some(other) = whose::foreign_vdd(&there, &known).first() {
        println!(
            "The virtual screen is not installed: another program uses the same driver ({}, {}), and its screen is left as it is.",
            other.instance_id,
            other.hardware_ids.first().map(String::as_str).unwrap_or("?")
        );
        return Ok(());
    }
    // Here already with this driver: an update leaves it alone (installing
    // it again starts the screen for a moment).
    if let Some(device) = find_device() {
        let ours = std::fs::read(&inf).ok().and_then(|b| whose::inf_version(&b));
        if ours.is_some() && ours == driver_version(&device) {
            if let Err(e) = std::fs::write(device_note(), &device.instance_id) {
                eprintln!("{}: {e}", device_note().display());
            }
            println!("The virtual screen is installed already.");
            return Ok(());
        }
    }
    write_settings(Mode { width: 1920, height: 1080, fps: 60 })?;
    eprintln!("Trusting the driver's signer for the install...");
    let _trust = trust_signer(&dir.join("MttVDD.cat"))?;
    if find_device().is_none() {
        eprintln!("Making the virtual screen's device...");
        unsafe {
            let set = SetupDiCreateDeviceInfoList(Some(&GUID_DEVCLASS_DISPLAY), None).map_err(|e| format!("SetupDiCreateDeviceInfoList: {e}"))?;
            let mut data = SP_DEVINFO_DATA { cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            let class_name = wide("Display");
            let made = SetupDiCreateDeviceInfoW(set, PCWSTR(class_name.as_ptr()), &GUID_DEVCLASS_DISPLAY, PCWSTR::null(), None, DICD_GENERATE_ID, Some(&mut data))
                .and_then(|()| {
                    // REG_MULTI_SZ: the id, then an empty string.
                    let mut ids = wide(HARDWARE_ID);
                    ids.push(0);
                    let bytes: Vec<u8> = ids.iter().flat_map(|c| c.to_le_bytes()).collect();
                    SetupDiSetDeviceRegistryPropertyW(set, &mut data, SPDRP_HARDWAREID, Some(&bytes))
                })
                .and_then(|()| SetupDiCallClassInstaller(DIF_REGISTERDEVICE, set, Some(&data)));
            let id = made.as_ref().ok().and_then(|()| {
                // Off before it has a driver: Windows never sees its screen.
                let off = CONFIGFLAG_DISABLED.0.to_le_bytes();
                if let Err(e) = SetupDiSetDeviceRegistryPropertyW(set, &mut data, SPDRP_CONFIGFLAGS, Some(&off)) {
                    eprintln!("The device could not be made turned off: {e}");
                }
                let mut id = vec![0u16; 512];
                SetupDiGetDeviceInstanceIdW(set, &data, Some(&mut id), None).ok().map(|()| from_wide(&id))
            });
            let _ = SetupDiDestroyDeviceInfoList(set);
            made.map_err(|e| format!("the virtual screen's device could not be made: {e}"))?;
            let id = id.ok_or("the virtual screen's device has no name")?;
            std::fs::write(device_note(), id).map_err(|e| format!("{}: {e}", device_note().display()))?;
        }
    }
    let inf_w = wide(&inf.to_string_lossy());
    let hwid = wide(HARDWARE_ID);
    let mut reboot = windows::core::BOOL(0);
    eprintln!("Installing the driver...");
    unsafe {
        UpdateDriverForPlugAndPlayDevicesW(None, PCWSTR(hwid.as_ptr()), PCWSTR(inf_w.as_ptr()), INSTALLFLAG_FORCE | INSTALLFLAG_NONINTERACTIVE, Some(&mut reboot))
            .map_err(|e| format!("the driver could not be installed: {e}"))?;
    }
    // Off until a stream shows it.
    let device = find_device().ok_or("the virtual screen's device is gone")?;
    std::fs::write(device_note(), &device.instance_id).map_err(|e| format!("{}: {e}", device_note().display()))?;
    let node = devnode(&device)?;
    if running(node) {
        enable(node, false)?;
    }
    // The other release leaves the driver store: Windows would take the
    // newer one again the next time it sets the device up.
    for other in driver_dirs().iter().filter(|other| **other != dir) {
        let inf = wide(&other.join("MttVDD.inf").to_string_lossy());
        if unsafe { DiUninstallDriverW(None, PCWSTR(inf.as_ptr()), DIUNINSTALLDRIVER_FLAGS(0), None) }.is_ok() {
            eprintln!("Took the driver of {} out of the driver store.", other.display());
        }
    }
    let _ = std::fs::remove_file(on_marker());
    println!("The virtual screen is installed (off until a stream shows it).");
    Ok(())
}

/// `lunaris-agent virtual-display uninstall`: the device and its driver go.
/// Another program's stay, and so does the driver while one uses it.
pub fn uninstall() -> Result<(), String> {
    let (there, known) = (adapters(), known());
    give_back(&there, &known);
    let others = !whose::foreign_vdd(&there, &known).is_empty();
    if let Some(device) = find_device() {
        unsafe {
            DiUninstallDevice(HWND::default(), device.set, &device.data, 0, None).map_err(|e| format!("the virtual screen's device could not be removed: {e}"))?;
        }
    }
    for dir in driver_dirs().into_iter().filter(|_| !others) {
        let inf = wide(&dir.join("MttVDD.inf").to_string_lossy());
        unsafe {
            if let Err(e) = DiUninstallDriverW(None, PCWSTR(inf.as_ptr()), DIUNINSTALLDRIVER_FLAGS(0), None) {
                log::warn!("[virtual display] the driver package stays: {e}");
            }
        }
    }
    if known.path_is_ours {
        forget_driver_path();
    }
    let _ = std::fs::remove_dir_all(config_dir());
    Ok(())
}

/// The driver's display: its GDI name (`\\.\DISPLAYn`) and whether it is
/// on the desktop.
fn virtual_display() -> Option<(String, bool)> {
    let mut i = 0;
    loop {
        let mut dd = DISPLAY_DEVICEW { cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        if !unsafe { EnumDisplayDevicesW(PCWSTR::null(), i, &mut dd, 0) }.as_bool() {
            return None;
        }
        i += 1;
        if from_wide(&dd.DeviceString) == DEVICE_STRING {
            // A monitor on it: an adapter without one is not there yet.
            let mut monitor = DISPLAY_DEVICEW { cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
            if !unsafe { EnumDisplayDevicesW(PCWSTR(dd.DeviceName.as_ptr()), 0, &mut monitor, 0) }.as_bool() {
                continue;
            }
            return Some((from_wide(&dd.DeviceName), (dd.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP).0 != 0));
        }
    }
}

/// The GDI name of the driver's display on the desktop.
fn virtual_display_name() -> Option<String> {
    virtual_display().filter(|(_, on_desktop)| *on_desktop).map(|(name, _)| name)
}

/// Puts the driver's display on the desktop, right of the others, at `mode`
/// (Windows does not always extend the desktop to a new monitor itself).
fn attach(name: &str, mode: Mode) -> Result<(), String> {
    // The right edge of the desktop.
    let mut right = 0i32;
    let mut i = 0;
    loop {
        let mut dd = DISPLAY_DEVICEW { cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        if !unsafe { EnumDisplayDevicesW(PCWSTR::null(), i, &mut dd, 0) }.as_bool() {
            break;
        }
        i += 1;
        if (dd.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP).0 == 0 {
            continue;
        }
        let mut dm = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
        if unsafe { EnumDisplaySettingsW(PCWSTR(dd.DeviceName.as_ptr()), ENUM_CURRENT_SETTINGS, &mut dm) }.as_bool() {
            let x = unsafe { dm.Anonymous1.Anonymous2.dmPosition.x };
            right = right.max(x + dm.dmPelsWidth as i32);
        }
    }
    let name_w = wide(name);
    let mut dm = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
    dm.dmPelsWidth = mode.width;
    dm.dmPelsHeight = mode.height;
    dm.Anonymous1.Anonymous2.dmPosition = POINTL { x: right, y: 0 };
    dm.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_POSITION;
    let r = unsafe { ChangeDisplaySettingsExW(PCWSTR(name_w.as_ptr()), Some(&dm), None, CDS_UPDATEREGISTRY | CDS_NORESET, None) };
    if r != DISP_CHANGE_SUCCESSFUL {
        return Err(format!("the virtual screen could not join the desktop ({})", r.0));
    }
    let r = unsafe { ChangeDisplaySettingsExW(PCWSTR::null(), None, None, CDS_TYPE(0), None) };
    if r != DISP_CHANGE_SUCCESSFUL {
        return Err(format!("the desktop could not be extended to the virtual screen ({})", r.0));
    }
    Ok(())
}

fn set_mode(name: &str, mode: Mode) -> Result<(), String> {
    let name_w = wide(name);
    let mut dm = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
    dm.dmPelsWidth = mode.width;
    dm.dmPelsHeight = mode.height;
    dm.dmDisplayFrequency = mode.fps;
    dm.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY;
    let r = unsafe { ChangeDisplaySettingsExW(PCWSTR(name_w.as_ptr()), Some(&dm), None, CDS_TYPE(0), None) };
    if r != DISP_CHANGE_SUCCESSFUL {
        // Without the rate (a rate the driver rounded).
        dm.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT;
        let r = unsafe { ChangeDisplaySettingsExW(PCWSTR(name_w.as_ptr()), Some(&dm), None, CDS_TYPE(0), None) };
        if r != DISP_CHANGE_SUCCESSFUL {
            return Err(format!("the virtual screen could not be set to {}x{} ({})", mode.width, mode.height, r.0));
        }
    }
    Ok(())
}

/// Turns the screen on at `mode`; its GDI name.
pub fn turn_on(mode: Mode) -> Result<String, String> {
    let device = find_device().ok_or("The virtual screen is not installed on this computer.")?;
    if shared_driver() {
        return Err("Another program on this computer uses the same virtual display driver; Lunaris leaves it alone.".into());
    }
    let node = devnode(&device)?;
    write_settings(mode)?;
    if running(node) {
        // On already (left on, or by hand): again, so it reads the mode.
        enable(node, false)?;
    }
    let _ = std::fs::write(on_marker(), b"on");
    enable(node, true)?;
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut attached_once = false;
    let name = loop {
        match virtual_display() {
            Some((name, true)) => break name,
            Some((name, false)) if !attached_once => {
                attached_once = true;
                if let Err(e) = attach(&name, mode) {
                    log::warn!("[virtual display] {e}");
                }
            }
            _ => {}
        }
        if Instant::now() > deadline {
            let _ = enable(node, false);
            let _ = std::fs::remove_file(on_marker());
            return Err(match virtual_display() {
                Some((name, false)) => format!("The virtual screen ({name}) is there, but Windows did not put it on the desktop."),
                _ => "The virtual screen's driver started, but Windows shows no display for it.".into(),
            });
        }
        std::thread::sleep(Duration::from_millis(250));
    };
    if let Err(e) = set_mode(&name, mode) {
        // Shown at the mode it came with; the stream scales it.
        log::warn!("[virtual display] {e}");
    }
    Ok(name)
}

/// Turns it off; Windows lays the monitors out as it last saved them.
pub fn turn_off() {
    if let Some(device) = find_device() {
        if let Ok(node) = devnode(&device) {
            if running(node) {
                if let Err(e) = enable(node, false) {
                    log::warn!("[virtual display] {e}");
                }
            }
        }
    }
    let _ = std::fs::remove_file(on_marker());
    // The monitors as saved (the layout with them off never is).
    let r = unsafe { SetDisplayConfig(None, None, SDC_APPLY | SDC_USE_DATABASE_CURRENT) };
    if r != 0 {
        log::debug!("[virtual display] SetDisplayConfig(database) = {r}");
    }
}

pub fn restore_at_start() {
    if on_marker().exists() {
        log::info!("[virtual display] left on by the agent before; turning it off");
        turn_off();
    }
}

/// The GDI name of a path's source.
fn source_name(path: &DISPLAYCONFIG_PATH_INFO) -> Option<String> {
    let mut name = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
    name.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
    name.header.size = std::mem::size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
    name.header.adapterId = path.sourceInfo.adapterId;
    name.header.id = path.sourceInfo.id;
    let r = unsafe { DisplayConfigGetDeviceInfo(&mut name.header) };
    (r == 0).then(|| from_wide(&name.viewGdiDeviceName))
}

/// `off`: only the virtual screen stays on the desktop (at 0,0: the main
/// one), not saved, so turning the virtual screen off brings the monitors
/// back as they were. `!off`: the saved layout again.
pub fn monitors_off(off: bool) -> Result<(), String> {
    if !off {
        let r = unsafe { SetDisplayConfig(None, None, SDC_APPLY | SDC_USE_DATABASE_CURRENT) };
        return if r == 0 { Ok(()) } else { Err(format!("SetDisplayConfig = {r}")) };
    }
    let name = virtual_display_name().ok_or("the virtual screen is not on")?;
    let mut paths_n = 0u32;
    let mut modes_n = 0u32;
    unsafe {
        let r = GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths_n, &mut modes_n);
        if r != ERROR_SUCCESS {
            return Err(format!("GetDisplayConfigBufferSizes = {}", r.0));
        }
    }
    let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); paths_n as usize];
    let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); modes_n as usize];
    unsafe {
        let r = QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut paths_n, paths.as_mut_ptr(), &mut modes_n, modes.as_mut_ptr(), None);
        if r != ERROR_SUCCESS {
            return Err(format!("QueryDisplayConfig = {}", r.0));
        }
    }
    paths.truncate(paths_n as usize);
    modes.truncate(modes_n as usize);
    let mut path = paths
        .iter()
        .find(|p| source_name(p).is_some_and(|n| n.eq_ignore_ascii_case(&name)))
        .copied()
        .ok_or("the virtual screen has no display path")?;
    if paths.len() == 1 {
        return Ok(());
    }
    // Its own modes only, renumbered.
    const INVALID: u32 = 0xffff_ffff;
    let mut kept = Vec::new();
    unsafe {
        let source_idx = path.sourceInfo.Anonymous.modeInfoIdx;
        if source_idx != INVALID {
            let mut m = modes[source_idx as usize];
            m.Anonymous.sourceMode.position = POINTL { x: 0, y: 0 };
            kept.push(m);
            path.sourceInfo.Anonymous.modeInfoIdx = 0;
        }
        let target_idx = path.targetInfo.Anonymous.modeInfoIdx;
        if target_idx != INVALID {
            kept.push(modes[target_idx as usize]);
            path.targetInfo.Anonymous.modeInfoIdx = kept.len() as u32 - 1;
        }
    }
    let r = unsafe { SetDisplayConfig(Some(&[path]), Some(&kept), SDC_APPLY | SDC_USE_SUPPLIED_DISPLAY_CONFIG | SDC_ALLOW_CHANGES) };
    if r != 0 {
        return Err(format!("SetDisplayConfig = {r}"));
    }
    Ok(())
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_10_takes_its_own_driver_first() {
        assert_eq!(driver_folders(19045), ["vdd-win10", "vdd"]);
        assert_eq!(driver_folders(20348), ["vdd-win10", "vdd"]);
        assert_eq!(driver_folders(22000), ["vdd", "vdd-win10"]);
        assert_eq!(driver_folders(26100), ["vdd", "vdd-win10"]);
        // A build that could not be read: the older driver, which runs on both.
        assert_eq!(driver_folders(0), ["vdd-win10", "vdd"]);
    }
}
