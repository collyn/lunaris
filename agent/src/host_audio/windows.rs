//! Windows: the output device becomes a virtual speaker, or is muted.

use std::ffi::c_void;
use std::path::PathBuf;

use windows::core::{Interface, GUID, HRESULT, PCWSTR, PWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eCommunications, eConsole, eMultimedia, eRender, ERole, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
    DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
};

/// The virtual speakers taken, in this order (part of the endpoint's name).
const VIRTUAL_SPEAKERS: &[&str] = &["(Steam Streaming Speakers)"];

/// Windows' undocumented default-device setter (what the Sound settings
/// use; Sunshine and every audio switcher do the same).
const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
const IID_POLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
/// IPolicyConfig::SetDefaultEndpoint: IUnknown's 3 + 10 before it.
const SET_DEFAULT_ENDPOINT: usize = 13;

/// What was changed, kept until it is undone (also by the next agent).
fn marker() -> PathBuf {
    let program_data = std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into());
    PathBuf::from(program_data).join("Lunaris").join("host-sound.txt")
}

/// Runs `f` on a thread of its own with COM started (multithreaded).
fn with_com<T: Send>(f: impl FnOnce() -> Result<T, String> + Send) -> Result<T, String> {
    std::thread::scope(|s| {
        s.spawn(|| unsafe {
            let started = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            let result = f();
            if started {
                CoUninitialize();
            }
            result
        })
        .join()
        .unwrap_or_else(|_| Err("the sound thread failed".into()))
    })
}

fn enumerator() -> Result<IMMDeviceEnumerator, String> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }.map_err(|e| e.to_string())
}

fn id_of(device: &IMMDevice) -> Result<String, String> {
    unsafe {
        let id: PWSTR = device.GetId().map_err(|e| e.to_string())?;
        let text = id.to_string().map_err(|e| e.to_string());
        CoTaskMemFree(Some(id.0 as *const c_void));
        text
    }
}

fn name_of(device: &IMMDevice) -> String {
    unsafe {
        device
            .OpenPropertyStore(STGM_READ)
            .and_then(|store| store.GetValue(&PKEY_Device_FriendlyName))
            .map(|value| value.to_string())
            .unwrap_or_default()
    }
}

/// The output device for `role` (none: no speakers at all).
fn default_output(en: &IMMDeviceEnumerator, role: ERole) -> Option<IMMDevice> {
    unsafe { en.GetDefaultAudioEndpoint(eRender, role) }.ok()
}

fn virtual_speaker(en: &IMMDeviceEnumerator) -> Option<IMMDevice> {
    let all = unsafe { en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) }.ok()?;
    let count = unsafe { all.GetCount() }.ok()?;
    let devices: Vec<IMMDevice> = (0..count).filter_map(|i| unsafe { all.Item(i) }.ok()).collect();
    VIRTUAL_SPEAKERS
        .iter()
        .find_map(|part| devices.iter().find(|d| name_of(d).contains(part)).cloned())
}

fn set_default(id: &str, roles: &[ERole]) -> Result<(), String> {
    unsafe {
        let unknown: windows::core::IUnknown =
            CoCreateInstance(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let mut policy: *mut c_void = std::ptr::null_mut();
        unknown.query(&IID_POLICY_CONFIG, &mut policy).ok().map_err(|e| e.to_string())?;
        // Released when this goes.
        let policy_owned = windows::core::IUnknown::from_raw(policy);
        let vtable = *(policy as *const *const usize);
        let set: unsafe extern "system" fn(*mut c_void, PCWSTR, ERole) -> HRESULT =
            std::mem::transmute(*vtable.add(SET_DEFAULT_ENDPOINT));
        let wide: Vec<u16> = id.encode_utf16().chain(Some(0)).collect();
        for role in roles {
            set(policy, PCWSTR(wide.as_ptr()), *role).ok().map_err(|e| e.to_string())?;
        }
        drop(policy_owned);
        Ok(())
    }
}

fn device_by_id(en: &IMMDeviceEnumerator, id: &str) -> Option<IMMDevice> {
    let wide: Vec<u16> = id.encode_utf16().chain(Some(0)).collect();
    unsafe { en.GetDevice(PCWSTR(wide.as_ptr())) }.ok()
}

fn volume(device: &IMMDevice) -> Result<IAudioEndpointVolume, String> {
    unsafe { device.Activate(CLSCTX_ALL, None) }.map_err(|e| e.to_string())
}

/// Steam's virtual speaker driver, in Steam's folder when Steam is
/// installed (Sunshine installs it from there the same way).
fn steam_speakers_inf() -> Option<PathBuf> {
    let common = std::env::var("CommonProgramFiles(x86)").ok()?;
    let inf = PathBuf::from(common).join(r"Steam\drivers\Windows10\x64\SteamStreamingSpeakers.inf");
    inf.exists().then_some(inf)
}

/// Installs Steam Streaming Speakers when Steam has them but they are not
/// installed. A new device may become the default: the defaults are put
/// back as they were.
fn install_steam_speakers(en: &IMMDeviceEnumerator, console_id: &str, communications_id: &str) -> Option<IMMDevice> {
    use windows::Win32::Devices::DeviceAndDriverInstallation::{DiInstallDriverW, DIINSTALLDRIVER_FLAGS};
    let inf = steam_speakers_inf()?;
    let wide: Vec<u16> = inf.as_os_str().to_string_lossy().encode_utf16().chain(Some(0)).collect();
    if let Err(e) = unsafe { DiInstallDriverW(None, PCWSTR(wide.as_ptr()), DIINSTALLDRIVER_FLAGS(0), None) } {
        log::warn!("[host sound] Steam Streaming Speakers could not be installed: {e}");
        return None;
    }
    log::info!("[host sound] Steam Streaming Speakers installed from {}", inf.display());
    let mut speaker = None;
    for _ in 0..20 {
        speaker = virtual_speaker(en);
        if speaker.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    let _ = set_default(console_id, &[eConsole, eMultimedia]);
    let _ = set_default(communications_id, &[eCommunications]);
    speaker
}

/// Turns this computer's sound off; says how.
pub fn quiet() -> Result<String, String> {
    with_com(|| {
        let en = enumerator()?;
        let console = default_output(&en, eConsole).ok_or("this computer has no speakers")?;
        let console_id = id_of(&console)?;
        let communications_id = default_output(&en, eCommunications)
            .and_then(|d| id_of(&d).ok())
            .unwrap_or_else(|| console_id.clone());
        let speaker = virtual_speaker(&en).or_else(|| install_steam_speakers(&en, &console_id, &communications_id));
        if let Some(speaker) = speaker {
            let speaker_id = id_of(&speaker)?;
            // Kept as the default to go back to even when it is the
            // speaker already: the watcher still turns other devices away.
            write_marker(&["moved", &console_id, &communications_id])?;
            if speaker_id == console_id {
                return Ok(format!("'{}' plays already", name_of(&speaker)));
            }
            set_default(&speaker_id, &[eConsole, eMultimedia, eCommunications])?;
            return Ok(format!("'{}' plays to '{}'", name_of(&console), name_of(&speaker)));
        }
        let volume = volume(&console)?;
        let was_muted = unsafe { volume.GetMute() }.map_err(|e| e.to_string())?.as_bool();
        write_marker(&["muted", &console_id, if was_muted { "1" } else { "0" }])?;
        unsafe { volume.SetMute(true, std::ptr::null()) }.map_err(|e| e.to_string())?;
        Ok(format!("'{}' muted (no virtual speaker)", name_of(&console)))
    })
}

fn write_marker(lines: &[&str]) -> Result<(), String> {
    let path = marker();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(&path, lines.join("\n")).map_err(|e| format!("{}: {e}", path.display()))
}

/// Undoes what `quiet` did (nothing when it did nothing).
pub fn restore() -> Result<(), String> {
    let Ok(text) = std::fs::read_to_string(marker()) else {
        return Ok(());
    };
    let lines: Vec<&str> = text.lines().collect();
    let result = with_com(|| {
        let en = enumerator()?;
        match lines.as_slice() {
            ["moved", console, communications] => {
                // Only while the virtual speaker still plays: a device picked
                // here meanwhile stays.
                let now = default_output(&en, eConsole).map(|d| name_of(&d)).unwrap_or_default();
                if !VIRTUAL_SPEAKERS.iter().any(|part| now.contains(part)) {
                    return Ok(());
                }
                if device_by_id(&en, console).is_some() {
                    set_default(console, &[eConsole, eMultimedia])?;
                }
                if device_by_id(&en, communications).is_some() {
                    set_default(communications, &[eCommunications])?;
                }
                Ok(())
            }
            ["muted", id, was] => {
                if *was == "0" {
                    if let Some(device) = device_by_id(&en, id) {
                        unsafe { volume(&device)?.SetMute(false, std::ptr::null()) }.map_err(|e| e.to_string())?;
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        }
    });
    if result.is_ok() {
        let _ = std::fs::remove_file(marker());
    }
    result
}

/// While the sound is off: what changed it back meanwhile (speakers or
/// headphones plugged in become the default, someone unmuted) is undone, as
/// Sunshine takes its virtual speaker back. Says what it did.
pub fn keep_quiet() -> Result<Option<String>, String> {
    let Ok(text) = std::fs::read_to_string(marker()) else {
        return Ok(None);
    };
    let how = text.lines().next().unwrap_or_default().to_string();
    with_com(|| {
        let en = enumerator()?;
        let output = default_output(&en, eConsole);
        match how.as_str() {
            "moved" => {
                let name = output.as_ref().map(name_of).unwrap_or_default();
                if VIRTUAL_SPEAKERS.iter().any(|part| name.contains(part)) {
                    return Ok(None);
                }
                let Some(speaker) = virtual_speaker(&en) else { return Ok(None) };
                set_default(&id_of(&speaker)?, &[eConsole, eMultimedia, eCommunications])?;
                Ok(Some(format!("'{name}' had become the output; the virtual speaker is again")))
            }
            "muted" => {
                let Some(output) = output else { return Ok(None) };
                let volume = volume(&output)?;
                if unsafe { volume.GetMute() }.map(|m| m.as_bool()).unwrap_or(true) {
                    return Ok(None);
                }
                unsafe { volume.SetMute(true, std::ptr::null()) }.map_err(|e| e.to_string())?;
                Ok(Some(format!("'{}' muted again", name_of(&output))))
            }
            _ => Ok(None),
        }
    })
}

pub fn status() -> Result<String, String> {
    with_com(|| {
        let en = enumerator()?;
        let output = default_output(&en, eConsole).ok_or("no speakers")?;
        let muted = unsafe { volume(&output)?.GetMute() }.map(|m| m.as_bool()).unwrap_or(false);
        let speaker = virtual_speaker(&en).map(|d| name_of(&d));
        Ok(format!(
            "output: '{}'{}\nvirtual speaker: {}\nchanged by the agent: {}",
            name_of(&output),
            if muted { " (muted)" } else { "" },
            speaker.as_deref().unwrap_or("none"),
            marker().exists()
        ))
    })
}
