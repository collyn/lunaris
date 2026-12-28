//! The last picture seen of each computer, for its card in the home window.
//!
//! It is taken from the session's own stream: the remote computer is asked
//! for nothing and does nothing for it. One decoded frame every half a
//! minute is brought to the CPU, made small and written on a thread of its
//! own; between them a frame costs one comparison.
//!
//! They stay on this computer (`pictures/` beside `client_config.json`, for
//! this person only), go with a sign-out or with the computer taken off the
//! list, and are not taken when Settings says so (`app_settings.json`
//! `pictures`: false) or from a session that was not trusted.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

use ffmpeg_next::sys as ffi;

use crate::bridge::AppArgs;
use crate::per_session::PerSession;

/// The first one comes once the picture has settled, then one in a while.
const FIRST_MS: u64 = 2_000;
const EVERY_MS: u64 = 30_000;
const LARGEST: (i32, i32) = (480, 300);
/// The most pictures kept; the oldest go first.
const MOST: usize = 100;

static STARTED: LazyLock<Instant> = LazyLock::new(Instant::now);
/// When this session's next picture is due (ms since `STARTED`), 0: never.
static DUE: PerSession<AtomicU64> = PerSession::new(|| AtomicU64::new(0));
static OF: PerSession<Mutex<String>> = PerSession::new(|| Mutex::new(String::new()));

fn now_ms() -> u64 {
    STARTED.elapsed().as_millis() as u64 + 1
}

fn wanted() -> bool {
    std::fs::read(crate::bridge::app_config_file("app_settings.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .is_none_or(|s| s["pictures"] != false)
}

/// The computer of the home's lists a session shows the screen of.
fn computer_of(args: &AppArgs) -> Option<String> {
    if args.untrusted || args.host_id.is_empty() || args.host_id == "direct" || crate::bridge::app_window_args(args) {
        return None;
    }
    Some(match args.source_id.as_deref() {
        Some(source) if !source.is_empty() => crate::hosts::source_key(&args.host_id, source),
        _ => args.host_id.clone(),
    })
}

/// A session of `args` begins (again).
pub fn begin(args: &AppArgs) {
    let of = computer_of(args).filter(|_| wanted());
    DUE.store(of.as_ref().map_or(0, |_| now_ms() + FIRST_MS), Ordering::Relaxed);
    *OF.lock().unwrap_or_else(|e| e.into_inner()) = of.unwrap_or_default();
}

/// Whether the frame at hand is to be offered.
pub fn due() -> bool {
    let at = DUE.load(Ordering::Relaxed);
    if at == 0 || now_ms() < at {
        return false;
    }
    DUE.store(now_ms() + EVERY_MS, Ordering::Relaxed);
    true
}

struct Frame(*mut ffi::AVFrame);
// A reference of its own to FFmpeg's reference-counted buffers.
unsafe impl Send for Frame {}
impl Drop for Frame {
    fn drop(&mut self) {
        unsafe { ffi::av_frame_free(&mut self.0) };
    }
}

/// `frame` in the computer's memory, None when it cannot be brought there.
unsafe fn brought(frame: *mut ffi::AVFrame) -> Option<Frame> {
    let cpu = Frame(ffi::av_frame_alloc());
    if cpu.0.is_null() || ffi::av_hwframe_transfer_data(cpu.0, frame, 0) < 0 {
        return None;
    }
    // (The size shown: without the encoder's padding.)
    (*cpu.0).width = (*frame).width;
    (*cpu.0).height = (*frame).height;
    Some(cpu)
}

/// Keeps `frame` as the last picture of this session's computer.
///
/// # Safety
/// `frame` must be a valid decoded `AVFrame`; it is only read.
pub unsafe fn offer(frame: *mut ffi::AVFrame, bt709: bool, full_range: bool) {
    let of = OF.lock().unwrap_or_else(|e| e.into_inner()).clone();
    // As in luma_tap.rs: a software or VAAPI frame has buffers to spare and
    // is read on the other thread; the others' pools have none, so those
    // are copied here (about 1 ms).
    let elsewhere = (*frame).hw_frames_ctx.is_null() || (*frame).format == ffi::AVPixelFormat::AV_PIX_FMT_VAAPI as i32;
    let kept = if elsewhere {
        let kept = Frame(ffi::av_frame_clone(frame));
        (!kept.0.is_null()).then_some(kept)
    } else {
        brought(frame)
    };
    let Some(kept) = kept.filter(|_| !of.is_empty()) else { return };
    std::thread::spawn(move || {
        let kept = kept;
        let kept = if unsafe { (*kept.0).hw_frames_ctx.is_null() } { Some(kept) } else { unsafe { brought(kept.0) } };
        let Some((width, height, rgb)) = kept.and_then(|f| unsafe { small(f.0, bt709, full_range) }) else { return };
        if dark(&rgb) {
            // A screen that is off or being changed says nothing.
            return;
        }
        if !wanted() {
            // Turned off since the session began.
            return;
        }
        if let Err(e) = keep(&folder(), &of, width, height, &rgb) {
            tracing::warn!("The computer's picture could not be kept: {e}");
        }
    });
}

fn fitted(width: i32, height: i32) -> (i32, i32) {
    let share = (LARGEST.0 as f64 / width as f64).min(LARGEST.1 as f64 / height as f64).min(1.0);
    (((width as f64 * share).round() as i32).max(1), ((height as f64 * share).round() as i32).max(1))
}

/// A software frame as a small RGB picture.
unsafe fn small(frame: *const ffi::AVFrame, bt709: bool, full_range: bool) -> Option<(u32, u32, Vec<u8>)> {
    let (width, height) = ((*frame).width, (*frame).height);
    if width <= 0 || height <= 0 {
        return None;
    }
    let (w, h) = fitted(width, height);
    let context = ffi::sws_getContext(
        width,
        height,
        std::mem::transmute((*frame).format),
        w,
        h,
        ffi::AVPixelFormat::AV_PIX_FMT_RGB24,
        ffi::SwsFlags::SWS_AREA as i32,
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        std::ptr::null(),
    );
    if context.is_null() {
        return None;
    }
    let matrix = ffi::sws_getCoefficients(if bt709 { ffi::SWS_CS_ITU709 } else { ffi::SWS_CS_ITU601 } as i32);
    ffi::sws_setColorspaceDetails(context, matrix, full_range as i32, matrix, 1, 0, 1 << 16, 1 << 16);
    let mut rgb = vec![0u8; (w * h * 3) as usize];
    let planes = [rgb.as_mut_ptr(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()];
    let strides = [w * 3, 0, 0, 0];
    let rows = ffi::sws_scale(context, (*frame).data.as_ptr() as *const *const u8, (*frame).linesize.as_ptr(), 0, height, planes.as_ptr(), strides.as_ptr());
    ffi::sws_freeContext(context);
    (rows == h).then_some((w as u32, h as u32, rgb))
}

fn dark(rgb: &[u8]) -> bool {
    rgb.iter().map(|v| *v as u64).sum::<u64>() < rgb.len() as u64 * 4
}

fn folder() -> PathBuf {
    crate::bridge::app_config_file("pictures")
}

/// The id of a computer as a file's name, and back.
fn file_name(id: &str) -> String {
    let mut name = String::new();
    for b in id.bytes() {
        if b.is_ascii_alphanumeric() || b == b'-' { name.push(b as char) } else { name.push_str(&format!("_{b:02x}")) }
    }
    name + ".png"
}

fn id_of(name: &str) -> Option<String> {
    let (mut out, mut rest) = (Vec::new(), name.strip_suffix(".png")?.as_bytes());
    while let Some((&b, after)) = rest.split_first() {
        if b == b'_' {
            out.push(u8::from_str_radix(std::str::from_utf8(after.get(..2)?).ok()?, 16).ok()?);
            rest = &after[2..];
        } else {
            out.push(b);
            rest = after;
        }
    }
    String::from_utf8(out).ok()
}

/// (the computer, its file, when it was written)
fn all(folder: &Path) -> Vec<(String, PathBuf, std::time::SystemTime)> {
    let Ok(files) = std::fs::read_dir(folder) else { return Vec::new() };
    files
        .flatten()
        .filter_map(|f| Some((id_of(f.file_name().to_str()?)?, f.path(), f.metadata().ok()?.modified().ok()?)))
        .collect()
}

fn keep(folder: &Path, id: &str, width: u32, height: u32, rgb: &[u8]) -> anyhow::Result<()> {
    let name = file_name(id);
    anyhow::ensure!(name.len() <= 200, "its id is too long");
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(rgb)?;
    crate::secure_fs::write_private(&folder.join(name), &png)?;
    let mut kept = all(folder);
    kept.sort_by_key(|(_, _, at)| *at);
    for (_, old, _) in kept.iter().take(kept.len().saturating_sub(MOST)) {
        let _ = std::fs::remove_file(old);
    }
    Ok(())
}

fn forget_in(folder: &Path, which: impl Fn(&str) -> bool) {
    for (id, file, _) in all(folder) {
        if which(&id) {
            let _ = std::fs::remove_file(file);
        }
    }
}

/// The computer `id` was taken off the list.
pub fn forget(id: &str) {
    forget_in(&folder(), |of| of == id);
}

/// The person signed out of the server: its computers' pictures go.
pub fn forget_the_servers() {
    forget_in(&folder(), |of| !(of.len() == 12 && of.bytes().all(|b| b.is_ascii_digit())));
}

/// `{ id: address of its picture }`; turned off in Settings, they are gone.
pub fn addresses() -> serde_json::Map<String, serde_json::Value> {
    if !wanted() {
        forget_in(&folder(), |_| true);
        return Default::default();
    }
    all(&folder())
        .into_iter()
        .filter_map(|(id, file, at)| {
            let mut url = url::Url::from_file_path(file).ok()?;
            // Another one is another address: the window reads it again.
            url.set_query(Some(&at.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis().to_string()));
            Some((id, url.to_string().into()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_kept_found_and_forgotten() {
        let folder = std::env::temp_dir().join(format!("lunaris-pictures-{}", std::process::id()));
        for id in ["6FD2F4B0-A94C", "6FD2F4B0-A94C/máy 1", "482913067251"] {
            assert_eq!(id_of(&file_name(id)).as_deref(), Some(id));
            keep(&folder, id, 2, 1, &[200; 6]).unwrap();
        }
        assert_eq!(all(&folder).len(), 3);
        assert!(!file_name("../x").contains(['/', '.', '\\']) || file_name("../x") == "_2e_2e_2fx.png");
        forget_in(&folder, |id| id.contains('/'));
        assert_eq!(all(&folder).len(), 2);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn sizes_and_dark_screens() {
        assert_eq!((fitted(1920, 1080), fitted(1920, 1200), fitted(320, 200)), ((480, 270), (480, 300), (320, 200)));
        assert!(dark(&[0; 30]) && !dark(&[30; 30]));
    }

    #[test]
    fn a_frame_becomes_a_small_picture() {
        unsafe {
            let frame = Frame(ffi::av_frame_alloc());
            (*frame.0).format = ffi::AVPixelFormat::AV_PIX_FMT_NV12 as i32;
            ((*frame.0).width, (*frame.0).height) = (1920, 1080);
            assert!(ffi::av_frame_get_buffer(frame.0, 0) >= 0);
            std::ptr::write_bytes((*frame.0).data[0], 235, ((*frame.0).linesize[0] * 1080) as usize);
            std::ptr::write_bytes((*frame.0).data[1], 128, ((*frame.0).linesize[1] * 540) as usize);
            let begun = Instant::now();
            let (w, h, rgb) = small(frame.0, true, false).unwrap();
            println!("made small in {:?}", begun.elapsed());
            assert_eq!((w, h), (480, 270));
            assert!(rgb.iter().all(|v| *v >= 253), "white stays white");
        }
    }

    #[test]
    fn only_a_computers_own_screen() {
        let mut args = crate::hosts::session_args("http://127.0.0.1:1", "t", "h1", "pc").unwrap();
        assert_eq!(computer_of(&args).as_deref(), Some("h1"));
        args.source_id = Some("s1".into());
        assert_eq!(computer_of(&args).as_deref(), Some("h1/s1"));
        args.display_id = Some("window:12".into());
        assert_eq!(computer_of(&args), None);
        args.display_id = None;
        args.untrusted = true;
        assert_eq!(computer_of(&args), None);
    }
}
