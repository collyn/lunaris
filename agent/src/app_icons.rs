//! Icons of applications, and the programs installed on this computer (the
//! Start Menu's shortcuts), for the web page's list of applications: choose
//! one instead of typing its path.
//!
//! Icons are PNG data URLs (`data:image/png;base64,...`) of `ICON_SIZE`
//! pixels, kept once made (a program's icon does not change while the agent
//! runs, and making one reads the program's file).

// Used by the Windows part only (and the tests).
#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

/// Pixels on a side.
pub const ICON_SIZE: u32 = 48;

/// At most this many installed programs are offered.
const MAX_PROGRAMS: usize = 400;

/// Icons of several programs at once (one COM set-up): by path.
pub fn icons_of(paths: &[String]) -> Vec<Option<String>> {
    if paths.is_empty() {
        return Vec::new();
    }
    let paths = paths.to_vec();
    platform::with_com(move || paths.iter().map(|p| platform::icon_of(p, None)).collect())
}

/// Programs the Start Menu has a shortcut to (for everyone and for the
/// person at the console), by name; with their icons.
pub fn installed_programs() -> Vec<common::AppSuggestion> {
    let mut list = platform::with_com(platform::installed_programs);
    list.sort_by_key(|s| s.name.to_lowercase());
    list.truncate(MAX_PROGRAMS);
    list
}

/// A shortcut's name tells whether it is a program to offer: not its
/// uninstaller, help or a web page.
fn is_program_shortcut(name: &str, target: &str) -> bool {
    let name = name.to_lowercase();
    let target_lower = target.to_lowercase();
    if !target_lower.ends_with(".exe") {
        return false;
    }
    let file = target_lower.rsplit(['\\', '/']).next().unwrap_or(&target_lower);
    if file.starts_with("lunaris") || file.starts_with("unins") || file == "uninstall.exe" || file == "msiexec.exe" {
        return false;
    }
    !["uninstall", "remove ", "readme", "help", "documentation", "release notes", "website"]
        .iter()
        .any(|word| name.contains(word))
}

/// A shortcut's arguments as a list ("a \"b c\"": a, b c), the way Windows
/// splits a command line for most programs.
fn split_args(text: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut any = false;
    for c in text.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any {
                    args.push(std::mem::take(&mut current));
                    any = false;
                }
            }
            c => {
                current.push(c);
                any = true;
            }
        }
    }
    if any {
        args.push(current);
    }
    args
}

/// Squirrel's launcher (Discord, Teams classic...): `Update.exe
/// --processStart Discord.exe`; its windows are those of the program named.
fn started_program(args: &[String]) -> Option<String> {
    let at = args.iter().position(|a| a.eq_ignore_ascii_case("--processStart"))?;
    args.get(at + 1).filter(|p| p.to_lowercase().ends_with(".exe")).cloned()
}

/// PNG data URL of a `size` x `size` BGRA picture (rows top to bottom).
#[cfg(target_os = "windows")]
fn png_data_url(bgra: &[u8], size: u32) -> Option<String> {
    use base64::Engine;
    let mut rgba = bgra.to_vec();
    for px in rgba.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, size, size);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::High);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&rgba).ok()?;
    }
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(out)))
}

#[cfg(target_os = "windows")]
mod platform {
    use std::collections::HashMap;
    use std::sync::Mutex;
    use windows::core::{Interface, PCWSTR};
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::{IShellLinkW, SHDefExtractIconW, ShellLink};
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

    /// Icons made, by "path,index" (lower case).
    static ICONS: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);

    /// Runs `f` on a thread of its own with COM set up (shortcuts are read
    /// through it), the agent's threads left as they are.
    pub fn with_com<T: Send>(f: impl FnOnce() -> T + Send) -> T {
        std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    let init = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                    let value = f();
                    if init.is_ok() {
                        unsafe { CoUninitialize() };
                    }
                    value
                })
                .join()
                .expect("the icon thread")
        })
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn text(buf: &[u16]) -> String {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len])
    }

    /// "%SystemRoot%\x": the variables as the agent has them.
    fn expand(path: &str) -> String {
        if !path.contains('%') {
            return path.to_string();
        }
        let src = wide(path);
        let mut buf = vec![0u16; 1024];
        let n = unsafe {
            windows::Win32::System::Environment::ExpandEnvironmentStringsW(PCWSTR(src.as_ptr()), Some(&mut buf))
        };
        if n == 0 || n as usize > buf.len() {
            return path.to_string();
        }
        text(&buf)
    }

    /// `path`'s icon (`index` in it: a shortcut's icon location), made once.
    pub fn icon_of(path: &str, index: Option<i32>) -> Option<String> {
        let path = expand(path.trim());
        if path.is_empty() {
            return None;
        }
        let key = format!("{},{}", path.to_lowercase(), index.unwrap_or(0));
        if let Some(found) = ICONS.lock().unwrap().get_or_insert_with(HashMap::new).get(&key) {
            return found.clone();
        }
        let made = make_icon(&path, index.unwrap_or(0));
        ICONS.lock().unwrap().get_or_insert_with(HashMap::new).insert(key, made.clone());
        made
    }

    fn make_icon(path: &str, index: i32) -> Option<String> {
        if !std::path::Path::new(path).exists() {
            return None;
        }
        let file = wide(path);
        let mut icon = HICON::default();
        let size = super::ICON_SIZE;
        unsafe {
            SHDefExtractIconW(PCWSTR(file.as_ptr()), index, 0, Some(&mut icon), None, size).ok().ok()?;
            if icon.is_invalid() {
                return None;
            }
            let picture = icon_pixels(icon, size);
            let _ = DestroyIcon(icon);
            super::png_data_url(&picture?, size)
        }
    }

    /// The icon drawn at `size`: BGRA, rows top to bottom, with its
    /// transparency (from its mask when the picture has no alpha).
    unsafe fn icon_pixels(icon: HICON, size: u32) -> Option<Vec<u8>> {
        unsafe {
            let mut info = ICONINFO::default();
            GetIconInfo(icon, &mut info).ok()?;
            let dc = CreateCompatibleDC(None);
            let read = |bitmap: HBITMAP| -> Option<Vec<u8>> {
                if bitmap.is_invalid() {
                    return None;
                }
                let mut bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: size as i32,
                        biHeight: -(size as i32),
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mut pixels = vec![0u8; (size * size * 4) as usize];
                let rows = GetDIBits(dc, bitmap, 0, size, Some(pixels.as_mut_ptr() as *mut _), &mut bmi, DIB_RGB_COLORS);
                (rows == size as i32).then_some(pixels)
            };
            let mut color = read(info.hbmColor);
            let mask = read(info.hbmMask);
            if !info.hbmColor.is_invalid() {
                let _ = DeleteObject(info.hbmColor.into());
            }
            if !info.hbmMask.is_invalid() {
                let _ = DeleteObject(info.hbmMask.into());
            }
            let _ = DeleteDC(dc);
            let pixels = color.as_mut()?;
            if pixels.chunks_exact(4).all(|p| p[3] == 0) {
                // No alpha: the mask's white is see-through.
                let mask = mask?;
                for (px, m) in pixels.chunks_exact_mut(4).zip(mask.chunks_exact(4)) {
                    px[3] = if m[0] == 0 { 255 } else { 0 };
                }
            }
            color
        }
    }

    /// A shortcut's program, arguments, folder and icon location.
    struct Shortcut {
        target: String,
        args: String,
        working_dir: String,
        icon: String,
        icon_index: i32,
    }

    fn read_shortcut(path: &std::path::Path) -> Option<Shortcut> {
        unsafe {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
            let file: IPersistFile = link.cast().ok()?;
            let name = wide(&path.to_string_lossy());
            file.Load(PCWSTR(name.as_ptr()), STGM_READ).ok()?;
            let mut target = vec![0u16; 1024];
            link.GetPath(&mut target, std::ptr::null_mut(), 0).ok()?;
            let mut args = vec![0u16; 2048];
            let _ = link.GetArguments(&mut args);
            let mut dir = vec![0u16; 1024];
            let _ = link.GetWorkingDirectory(&mut dir);
            let mut icon = vec![0u16; 1024];
            let mut icon_index = 0i32;
            let _ = link.GetIconLocation(&mut icon, &mut icon_index);
            Some(Shortcut {
                target: text(&target),
                args: text(&args),
                working_dir: text(&dir),
                icon: text(&icon),
                icon_index,
            })
        }
    }

    /// The Start Menu's program folders: everyone's, and the console user's.
    fn start_menu_folders() -> Vec<std::path::PathBuf> {
        let mut folders = Vec::new();
        let program_data = std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into());
        folders.push(std::path::Path::new(&program_data).join("Microsoft\\Windows\\Start Menu\\Programs"));
        let home = if crate::win_service::running_as_local_system() {
            crate::win_service::console_user_profile_dir()
        } else {
            std::env::var_os("USERPROFILE").map(std::path::PathBuf::from)
        };
        if let Some(home) = home {
            folders.push(home.join("AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs"));
        }
        folders
    }

    fn shortcuts_in(folder: &std::path::Path, depth: u32, found: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(folder) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                // "Startup" starts programs at log-on; it is not a list of them.
                if depth < 4 && !path.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Startup")) {
                    shortcuts_in(&path, depth + 1, found);
                }
            } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
                found.push(path);
            }
        }
    }

    pub fn installed_programs() -> Vec<common::AppSuggestion> {
        let mut shortcuts = Vec::new();
        for folder in start_menu_folders() {
            shortcuts_in(&folder, 0, &mut shortcuts);
        }
        let mut seen = std::collections::HashSet::new();
        let mut list = Vec::new();
        for path in shortcuts {
            let Some(name) = path.file_stem().map(|n| n.to_string_lossy().trim().to_string()) else { continue };
            let Some(link) = read_shortcut(&path) else { continue };
            let target = expand(&link.target);
            if !super::is_program_shortcut(&name, &target) || !std::path::Path::new(&target).exists() {
                continue;
            }
            let args = super::split_args(&link.args);
            if !seen.insert(format!("{}|{}", target.to_lowercase(), args.join(" ").to_lowercase())) {
                continue;
            }
            let icon = if link.icon.trim().is_empty() {
                icon_of(&target, None)
            } else {
                icon_of(&link.icon, Some(link.icon_index)).or_else(|| icon_of(&target, None))
            };
            let working_dir = Some(expand(&link.working_dir)).filter(|d| !d.trim().is_empty());
            list.push(common::AppSuggestion {
                name,
                process_names: super::started_program(&args).into_iter().collect(),
                path: target,
                args,
                working_dir,
                icon,
                running: false,
            });
        }
        list
    }
}

/// Linux: the applications' `.desktop` files (desktop_entries.rs).
#[cfg(target_os = "linux")]
mod platform {
    pub fn with_com<T: Send>(f: impl FnOnce() -> T + Send) -> T {
        f()
    }

    pub fn icon_of(path: &str, _index: Option<i32>) -> Option<String> {
        crate::desktop_entries::icon_of(path)
    }

    pub fn installed_programs() -> Vec<common::AppSuggestion> {
        crate::desktop_entries::installed()
    }
}

/// macOS: the applications' bundles (mac_apps.rs).
#[cfg(target_os = "macos")]
mod platform {
    pub fn with_com<T: Send>(f: impl FnOnce() -> T + Send) -> T {
        f()
    }

    pub fn icon_of(path: &str, _index: Option<i32>) -> Option<String> {
        crate::mac_apps::icon_of(path)
    }

    pub fn installed_programs() -> Vec<common::AppSuggestion> {
        crate::mac_apps::installed()
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
mod platform {
    pub fn with_com<T: Send>(f: impl FnOnce() -> T + Send) -> T {
        f()
    }

    pub fn icon_of(_path: &str, _index: Option<i32>) -> Option<String> {
        None
    }

    pub fn installed_programs() -> Vec<common::AppSuggestion> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_split_like_windows() {
        assert_eq!(split_args(r#"--a "b c"  d"#), vec!["--a", "b c", "d"]);
        assert_eq!(split_args(r#""""#), vec![""]);
        assert!(split_args("   ").is_empty());
    }

    #[test]
    fn launchers_name_the_program_they_start() {
        let args = split_args("--processStart Discord.exe");
        assert_eq!(started_program(&args).as_deref(), Some("Discord.exe"));
        assert_eq!(started_program(&split_args("--x")), None);
    }

    #[test]
    fn uninstallers_and_pages_are_not_offered() {
        assert!(is_program_shortcut("Notepad++", "C:\\Program Files\\Notepad++\\notepad++.exe"));
        assert!(!is_program_shortcut("Uninstall Foo", "C:\\Foo\\foo.exe"));
        assert!(!is_program_shortcut("Foo", "C:\\Foo\\unins000.exe"));
        assert!(!is_program_shortcut("Foo Website", "C:\\Foo\\foo.exe"));
        assert!(!is_program_shortcut("Foo manual", "C:\\Foo\\manual.pdf"));
        assert!(!is_program_shortcut("Lunaris", "C:\\Program Files\\Lunaris\\lunaris-agent.exe"));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn pictures_become_png_data_urls() {
        let url = png_data_url(&[0, 0, 255, 255].repeat(4), 2).unwrap();
        assert!(url.starts_with("data:image/png;base64,"));
    }
}
