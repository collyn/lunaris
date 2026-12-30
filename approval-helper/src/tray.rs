//! What the tray (qt_app.cpp, a QSystemTrayIcon with a QMenu) asks of the
//! helper: whether an agent is connected, its web page, and its restart.
//! Plain C functions: the tray is C++ that runs on the Qt thread.

use std::sync::atomic::Ordering;

/// Whether an agent lets this helper answer now (the tray shows itself).
#[no_mangle]
pub extern "C" fn lunaris_helper_connected() -> bool {
    crate::helper::CONNECTED.load(Ordering::SeqCst)
}

/// Writes the agent's web page (UTF-8, no terminating zero) into `buf`
/// when it fits in `len` bytes; returns its length (0: none).
///
/// # Safety
/// `buf` must point at `len` writable bytes (or `len` be 0).
#[no_mangle]
pub unsafe extern "C" fn lunaris_helper_web_url(buf: *mut u8, len: usize) -> usize {
    let Some(url) = crate::pending::web_url() else { return 0 };
    let bytes = url.as_bytes();
    if !buf.is_null() && bytes.len() <= len {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buf, bytes.len());
    }
    bytes.len()
}

/// Whether the connected agent has joined a server: 1 yes, 0 no, -1 not
/// known (no agent, or one from before it said so).
#[no_mangle]
pub extern "C" fn lunaris_helper_joined() -> i32 {
    match crate::pending::joined() {
        Some(true) => 1,
        Some(false) => 0,
        None => -1,
    }
}

/// Whether this helper was started to show the "Join a server" window
/// (`--join`: the "Lunaris Agent" entry of the applications menu).
#[no_mangle]
pub extern "C" fn lunaris_helper_join_wanted() -> bool {
    crate::JOIN_WANTED.load(Ordering::SeqCst)
}

/// The tray's "Restart sharing".
#[no_mangle]
pub extern "C" fn lunaris_helper_restart() {
    tracing::info!("Asking the agent to restart");
    crate::pending::restart_agent();
}

/// Whether the Lunaris app (the viewer) is installed with this helper: the
/// tray offers "Open Lunaris" then.
#[no_mangle]
pub extern "C" fn lunaris_helper_app_available() -> bool {
    crate::launch::find().is_some()
}

/// The tray's "Open Lunaris": starts the Lunaris app without a link (its home
/// window; one that runs comes forward). False when it did not start.
#[no_mangle]
pub extern "C" fn lunaris_helper_app_open() -> bool {
    crate::launch::open()
}

/// The tray's "This computer…": the app at the page of this
/// computer. False when there is no app (the helper then shows its own
/// window).
#[no_mangle]
pub extern "C" fn lunaris_helper_app_manage() -> bool {
    crate::launch::open_this_computer()
}

/// Whether the chat can be written in now (the tray offers its window).
#[no_mangle]
pub extern "C" fn lunaris_helper_chat_available() -> bool {
    crate::pending::chat_available()
}

/// The chat lines that came since the last call: a JSON array (UTF-8,
/// zero-terminated) to give back to [`lunaris_helper_string_free`], or
/// null when there are none.
#[no_mangle]
pub extern "C" fn lunaris_helper_chat_take() -> *mut std::os::raw::c_char {
    crate::pending::take_chat_json()
        .and_then(|json| std::ffi::CString::new(json).ok())
        .map_or(std::ptr::null_mut(), std::ffi::CString::into_raw)
}

/// Who is connected to this computer now: their names, one per line (an
/// empty line: a name that is not known), as a string (UTF-8,
/// zero-terminated) to give back to [`lunaris_helper_string_free`]; null
/// while nobody is.
#[no_mangle]
pub extern "C" fn lunaris_helper_viewers() -> *mut std::os::raw::c_char {
    crate::pending::viewers()
        .map(|names| names.iter().map(|n| n.replace(['\n', '\0'], " ")).collect::<Vec<_>>().join("\n"))
        .and_then(|text| std::ffi::CString::new(text).ok())
        .map_or(std::ptr::null_mut(), std::ffi::CString::into_raw)
}

/// Asks the agent for its ID access state, with the password only when
/// `password` (the answer comes a moment later: [`lunaris_helper_id_state`]).
#[no_mangle]
pub extern "C" fn lunaris_helper_id_ask(password: bool) {
    crate::pending::id_ask(password);
}

/// The agent's ID access state as JSON (`approval_channel::IdState`), a
/// string to give back to [`lunaris_helper_string_free`]; null while it is
/// not known. A password in it is given out this once.
#[no_mangle]
pub extern "C" fn lunaris_helper_id_state() -> *mut std::os::raw::c_char {
    crate::pending::id_json()
        .and_then(|json| std::ffi::CString::new(json).ok())
        .map_or(std::ptr::null_mut(), std::ffi::CString::into_raw)
}

/// The ID others reach this computer by (digits), a string to give back to
/// [`lunaris_helper_string_free`]; null while connecting by ID is off.
#[no_mangle]
pub extern "C" fn lunaris_helper_id_here() -> *mut std::os::raw::c_char {
    crate::pending::id_here()
        .and_then(|id| std::ffi::CString::new(id).ok())
        .map_or(std::ptr::null_mut(), std::ffi::CString::into_raw)
}

/// The tray's "Disconnect".
#[no_mangle]
pub extern "C" fn lunaris_helper_disconnect_all() {
    crate::pending::disconnect_all();
}

/// How many times the covers of the screens changed (qt_app.cpp redraws
/// them on a change).
#[no_mangle]
pub extern "C" fn lunaris_helper_cover_version() -> u64 {
    crate::pending::cover_json().0
}

/// The covers of the screens as JSON (`approval_channel::Cover`), a string
/// to give back to [`lunaris_helper_string_free`]; null while they are down.
#[no_mangle]
pub extern "C" fn lunaris_helper_cover() -> *mut std::os::raw::c_char {
    crate::pending::cover_json()
        .1
        .and_then(|json| std::ffi::CString::new(json).ok())
        .map_or(std::ptr::null_mut(), std::ffi::CString::into_raw)
}

/// Someone is connected through ID access (Lunadesk) now: the
/// bar at the top of the screen says so (qt_app.cpp).
#[no_mangle]
pub extern "C" fn lunaris_helper_id_session() -> bool {
    crate::pending::id_session_open()
}

/// Who is connected, with the connection ids the window disconnects, as
/// JSON (`pending::people_json`), a string to give back to
/// [`lunaris_helper_string_free`]; null while the agent does not say.
#[no_mangle]
pub extern "C" fn lunaris_helper_people() -> *mut std::os::raw::c_char {
    crate::pending::people_json()
        .and_then(|json| std::ffi::CString::new(json).ok())
        .map_or(std::ptr::null_mut(), std::ffi::CString::into_raw)
}

/// The person here disconnects the session of connection `id`.
///
/// # Safety
/// `id` must be null or a zero-terminated string.
#[no_mangle]
pub unsafe extern "C" fn lunaris_helper_disconnect(id: *const std::os::raw::c_char) {
    if id.is_null() {
        return;
    }
    if let Ok(id) = std::ffi::CStr::from_ptr(id).to_str() {
        crate::pending::disconnect(id);
    }
}

/// Frees a string of [`lunaris_helper_chat_take`] or [`lunaris_helper_viewers`].
///
/// # Safety
/// `s` must be null or a pointer that function returned, freed once.
#[no_mangle]
pub unsafe extern "C" fn lunaris_helper_string_free(s: *mut std::os::raw::c_char) {
    if !s.is_null() {
        drop(std::ffi::CString::from_raw(s));
    }
}

/// The person here knows the one of connection `id`; false: this agent is
/// not told, the warning goes by itself.
///
/// # Safety
/// `id` must be null or a zero-terminated string.
#[no_mangle]
pub unsafe extern "C" fn lunaris_helper_known(id: *const std::os::raw::c_char) -> bool {
    !id.is_null() && crate::pending::known(&std::ffi::CStr::from_ptr(id).to_string_lossy())
}

/// The person here wrote `text` in the chat, or offers the file at
/// `file_path` (either may be null or empty).
///
/// # Safety
/// `text` and `file_path` must each be null or a zero-terminated string.
#[no_mangle]
pub unsafe extern "C" fn lunaris_helper_chat_send(text: *const std::os::raw::c_char, file_path: *const std::os::raw::c_char) {
    let read = |p: *const std::os::raw::c_char| {
        if p.is_null() {
            String::new()
        } else {
            std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned()
        }
    };
    let (text, path) = (read(text), read(file_path));
    crate::pending::send_chat(text, Some(path).filter(|p| !p.is_empty()));
}
