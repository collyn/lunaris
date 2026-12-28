use bytes::Bytes;

/// Qt's KeypadModifier: the key is on the numeric keypad.
const QT_KEYPAD_MODIFIER: i32 = 0x2000_0000;

/// Maps a Qt key code to the Windows virtual-key code of the physical key on a
/// US keyboard, which is what the agent injects (the web client does the same
/// from `KeyboardEvent.code`). Qt reports the produced character, so shifted
/// symbols map back to their unshifted key; the Shift modifier is still held
/// on the host, which then types the symbol itself.
pub fn map_qt_key_to_vk(key: i32, modifiers_mask: i32) -> u16 {
    if (modifiers_mask & QT_KEYPAD_MODIFIER) != 0 {
        let vk = match key {
            k @ 0x30..=0x39 => Some(96 + (k - 0x30) as u16), // Numpad0..9
            0x2a => Some(106),                               // Numpad *
            0x2b => Some(107),                               // Numpad +
            0x2d => Some(109),                               // Numpad -
            0x2e | 0x2c => Some(110),                        // Numpad decimal
            0x2f => Some(111),                               // Numpad /
            _ => None, // Enter and the NumLock-off navigation keys below
        };
        if let Some(vk) = vk {
            return vk;
        }
    }

    match key {
        0x20 => 32,                       // Space
        k @ 0x30..=0x39 => k as u16,      // 0..9
        k @ 0x41..=0x5a => k as u16,      // A..Z
        0x29 => 0x30,                     // ) on 0
        0x21 => 0x31,                     // ! on 1
        0x40 => 0x32,                     // @ on 2
        0x23 => 0x33,                     // # on 3
        0x24 => 0x34,                     // $ on 4
        0x25 => 0x35,                     // % on 5
        0x5e => 0x36,                     // ^ on 6
        0x26 => 0x37,                     // & on 7
        0x2a => 0x38,                     // * on 8
        0x28 => 0x39,                     // ( on 9
        0x3b | 0x3a => 186,               // ; :
        0x3d | 0x2b => 187,               // = +
        0x2c | 0x3c => 188,               // , <
        0x2d | 0x5f => 189,               // - _
        0x2e | 0x3e => 190,               // . >
        0x2f | 0x3f => 191,               // / ?
        0x60 | 0x7e => 192,               // ` ~
        0x5b | 0x7b => 219,               // [ {
        0x5c | 0x7c => 220,               // \ |
        0x5d | 0x7d => 221,               // ] }
        0x27 | 0x22 => 222,               // ' "

        0x01000003 => 8,                  // Backspace
        0x01000001 | 0x01000002 => 9,     // Tab / Backtab (Shift+Tab)
        0x0100000b => 12,                 // Clear (keypad 5 without NumLock)
        0x01000004 | 0x01000005 => 13,    // Return / Enter
        0x01000020 => 16,                 // Shift
        0x01000021 => 17,                 // Control
        0x01000023 | 0x01001103 => 18,    // Alt / AltGr
        0x01000008 => 19,                 // Pause
        0x01000024 => 20,                 // CapsLock
        0x01000000 => 27,                 // Escape
        0x01000016 => 33,                 // PageUp
        0x01000017 => 34,                 // PageDown
        0x01000011 => 35,                 // End
        0x01000010 => 36,                 // Home
        0x01000012 => 37,                 // Left
        0x01000013 => 38,                 // Up
        0x01000014 => 39,                 // Right
        0x01000015 => 40,                 // Down
        0x01000009 => 44,                 // PrintScreen
        0x01000006 => 45,                 // Insert
        0x01000007 => 46,                 // Delete
        0x01000022 | 0x01000053 => 91,    // Meta / Super_L (Windows / Command key)
        0x01000054 => 92,                 // Super_R
        0x01000055 => 93,                 // Menu (context menu key)
        0x01000025 => 144,                // NumLock
        0x01000026 => 145,                // ScrollLock

        // F1 to F24
        k @ 0x01000030..=0x01000047 => (112 + (k - 0x01000030)) as u16,
        _ => 0,
    }
}

pub struct InputSenders {
    pub keyboard: tokio::sync::mpsc::UnboundedSender<Bytes>,
    pub mouse_abs: tokio::sync::mpsc::UnboundedSender<Bytes>,
    pub mouse_rel: tokio::sync::mpsc::UnboundedSender<Bytes>,
    pub stream_width: u32,
    pub stream_height: u32,
}

/// The key at a physical position, from Qt's `nativeScanCode`. On Linux
/// (xcb and Wayland) that is the kernel's key code plus 8, so the position
/// is known whatever layout this computer has, which is what the web client
/// sends from `KeyboardEvent.code`. The table is the agent's own
/// (`connector/keys.rs`, turned round by `connector/sunshine/keymap.rs`):
/// Shift, Control and Alt come with their side, the keypad's Enter is Return.
/// 0 when the position is not known (other systems: Qt's code is used then).
///
/// The three volume keys are left to this computer: a Windows host presses
/// keys by `MapVirtualKeyW(vk)` without the extended flag for them
/// (lunaris-media `keyboard_key`, `vk_is_extended`), which are the scan
/// codes of other keys.
pub fn map_native_scan_to_vk(native_scan_code: u32) -> u16 {
    #[cfg(target_os = "linux")]
    {
        if native_scan_code < 9 {
            return 0;
        }
        match agent::connector::sunshine::keymap::vk_of_position(native_scan_code - 8) {
            Some(0xAD..=0xAF) | None => 0,
            Some(vk) => vk as u16,
        }
    }
    #[cfg(target_os = "macos")]
    {
        // Qt gives no scan code on macOS: the bridge passes the key's
        // virtual key code plus 1 (video_helper.cpp, `lunaris_native_key_position`).
        match native_scan_code {
            0 => 0,
            code => mac_keycode_to_vk(code - 1),
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = native_scan_code;
        0
    }
}

/// The Windows virtual-key code for a macOS virtual key code (`kVK_*`,
/// Carbon's Events.h). Those name positions on the keyboard, whatever the
/// layout types there, like `KeyboardEvent.code` in the web client: Command
/// is the Windows key, Option is Alt, Control is Control. 0 for a key with no
/// counterpart, and for the volume keys, which stay with this computer.
pub fn mac_keycode_to_vk(code: u32) -> u16 {
    match code {
        0 => 0x41,  // A
        1 => 0x53,  // S
        2 => 0x44,  // D
        3 => 0x46,  // F
        4 => 0x48,  // H
        5 => 0x47,  // G
        6 => 0x5A,  // Z
        7 => 0x58,  // X
        8 => 0x43,  // C
        9 => 0x56,  // V
        10 => 0xE2, // ISO section key: the key beside left Shift
        11 => 0x42, // B
        12 => 0x51, // Q
        13 => 0x57, // W
        14 => 0x45, // E
        15 => 0x52, // R
        16 => 0x59, // Y
        17 => 0x54, // T
        18 => 0x31, // 1
        19 => 0x32, // 2
        20 => 0x33, // 3
        21 => 0x34, // 4
        22 => 0x36, // 6
        23 => 0x35, // 5
        24 => 0xBB, // =
        25 => 0x39, // 9
        26 => 0x37, // 7
        27 => 0xBD, // -
        28 => 0x38, // 8
        29 => 0x30, // 0
        30 => 0xDD, // ]
        31 => 0x4F, // O
        32 => 0x55, // U
        33 => 0xDB, // [
        34 => 0x49, // I
        35 => 0x50, // P
        36 => 0x0D, // Return
        37 => 0x4C, // L
        38 => 0x4A, // J
        39 => 0xDE, // '
        40 => 0x4B, // K
        41 => 0xBA, // ;
        42 => 0xDC, // backslash
        43 => 0xBC, // ,
        44 => 0xBF, // /
        45 => 0x4E, // N
        46 => 0x4D, // M
        47 => 0xBE, // .
        48 => 0x09, // Tab
        49 => 0x20, // Space
        50 => 0xC0, // `
        51 => 0x08, // Delete (Backspace)
        53 => 0x1B, // Escape
        54 => 0x5C, // right Command
        55 => 0x5B, // Command
        56 => 0xA0, // Shift
        57 => 0x14, // Caps Lock
        58 => 0xA4, // Option
        59 => 0xA2, // Control
        60 => 0xA1, // right Shift
        61 => 0xA5, // right Option
        62 => 0xA3, // right Control
        65 => 0x6E, // keypad .
        67 => 0x6A, // keypad *
        69 => 0x6B, // keypad +
        71 => 0x90, // keypad Clear: where Num Lock is
        75 => 0x6F, // keypad /
        76 => 0x0D, // keypad Enter
        78 => 0x6D, // keypad -
        82..=89 => 0x60 + (code - 82) as u16, // keypad 0..7
        91 => 0x68, // keypad 8
        92 => 0x69, // keypad 9
        96 => 0x74,  // F5
        97 => 0x75,  // F6
        98 => 0x76,  // F7
        99 => 0x72,  // F3
        100 => 0x77, // F8
        101 => 0x78, // F9
        103 => 0x7A, // F11
        105 => 0x7C, // F13
        106 => 0x7F, // F16
        107 => 0x7D, // F14
        109 => 0x79, // F10
        110 => 0x5D, // the menu key of a PC keyboard
        111 => 0x7B, // F12
        113 => 0x7E, // F15
        114 => 0x2D, // Help: where Insert is
        115 => 0x24, // Home
        116 => 0x21, // Page Up
        117 => 0x2E, // forward Delete
        118 => 0x73, // F4
        119 => 0x23, // End
        120 => 0x71, // F2
        121 => 0x22, // Page Down
        122 => 0x70, // F1
        123 => 0x25, // Left
        124 => 0x27, // Right
        125 => 0x28, // Down
        126 => 0x26, // Up
        _ => 0,
    }
}

/// Alt, with or without a side (VK_MENU, VK_LMENU, VK_RMENU).
fn is_alt(vk: u16) -> bool {
    matches!(vk, 0x12 | 0xA4 | 0xA5)
}

/// The keys this viewer has pressed on the remote computer and not let go.
/// They are let go there when the viewer stops getting the keyboard (another
/// window is activated, the menu opens, the stream ends), because the
/// releases then never arrive here: moonlight-qt does the same with
/// `m_KeysDown` and `raiseAllKeys()` (app/streaming/input/keyboard.cpp
/// 521-537, called from input.cpp notifyFocusLost 273-285).
#[derive(Default)]
pub struct PressedKeys {
    down: Vec<u16>,
}

impl PressedKeys {
    /// Notes a key event; false when it is not to be sent.
    ///
    /// A release that is part of the key repeating is not sent: Qt reports a
    /// held key as release and press pairs, which would let the key go on
    /// the remote computer many times a second. The repeated presses are
    /// sent, as the web client sends its repeated `keydown`.
    pub fn note(&mut self, vk: u16, is_down: bool, is_auto_repeat: bool) -> bool {
        if is_down {
            if !self.down.contains(&vk) {
                self.down.push(vk);
            }
            true
        } else if is_auto_repeat {
            false
        } else {
            self.down.retain(|k| *k != vk);
            true
        }
    }

    /// The events that let every pressed key go, last pressed first, as
    /// (virtual key, is_down). After Alt, one more press and release of it:
    /// RustDesk does so (src/keyboard.rs release_remote_keys_for_events,
    /// 791-807: "the controlled side may hold the alt state, if local window
    /// is switched by [Alt + Tab]") - a lone Alt opens the window's menu on
    /// Windows, the second one closes it.
    pub fn release_all(&mut self) -> Vec<(u16, bool)> {
        let mut events = Vec::new();
        for vk in std::mem::take(&mut self.down).into_iter().rev() {
            events.push((vk, false));
            if is_alt(vk) {
                events.push((vk, true));
                events.push((vk, false));
            }
        }
        events
    }

    pub fn is_empty(&self) -> bool {
        self.down.is_empty()
    }
}

static PRESSED_KEYS: crate::per_session::PerSession<std::sync::Mutex<PressedKeys>> =
    crate::per_session::PerSession::new(|| std::sync::Mutex::new(PressedKeys { down: Vec::new() }));

/// The modifier bits of a key packet from Qt's modifiers
/// (ShiftModifier 0x02000000, ControlModifier 0x04000000, AltModifier
/// 0x08000000, MetaModifier 0x10000000).
fn packet_modifiers(modifiers_mask: i32) -> u8 {
    let mut modifiers = 0u8;
    if (modifiers_mask & 0x02000000) != 0 {
        modifiers |= 1;
    }
    if (modifiers_mask & 0x04000000) != 0 {
        modifiers |= 2;
    }
    if (modifiers_mask & 0x08000000) != 0 {
        modifiers |= 4;
    }
    if (modifiers_mask & 0x10000000) != 0 {
        modifiers |= 8;
    }
    modifiers
}

/// Type 0 key packet: [0, down, modifiers, vk (u16 big-endian)].
fn key_packet(vk: u16, is_down: bool, modifiers: u8) -> Bytes {
    Bytes::from(vec![0u8, if is_down { 1 } else { 0 }, modifiers, (vk >> 8) as u8, (vk & 0xFF) as u8])
}

pub fn handle_key_event(key: i32, modifiers_mask: i32, is_down: bool, senders: &InputSenders) {
    handle_key_event_at(key, modifiers_mask, 0, is_down, false, senders);
}

/// A key event of the stream view. `native_scan_code` names the key's
/// position when the window system gives it ([`map_native_scan_to_vk`]);
/// Qt's key code is used otherwise.
pub fn handle_key_event_at(
    key: i32,
    modifiers_mask: i32,
    native_scan_code: u32,
    is_down: bool,
    is_auto_repeat: bool,
    senders: &InputSenders,
) {
    let mut vk = map_native_scan_to_vk(native_scan_code);
    if vk == 0 {
        vk = map_qt_key_to_vk(key, modifiers_mask);
    }
    if vk > 0 {
        if !PRESSED_KEYS.lock().unwrap().note(vk, is_down, is_auto_repeat) {
            return;
        }
        let _ = senders.keyboard.send(key_packet(vk, is_down, packet_modifiers(modifiers_mask)));
    }
}

/// Lets go, on the remote computer, of every key this viewer holds there.
pub fn release_all_keys(senders: &InputSenders) {
    for (vk, is_down) in PRESSED_KEYS.lock().unwrap().release_all() {
        let _ = senders.keyboard.send(key_packet(vk, is_down, 0));
    }
}

/// The stream ended: nothing is held any more (there is nowhere to send to).
pub fn forget_pressed_keys() {
    PRESSED_KEYS.lock().unwrap().release_all();
}

pub fn get_client_timestamp() -> u32 {
    static SEQ: crate::per_session::PerSession<std::sync::atomic::AtomicU32> =
        crate::per_session::PerSession::new(|| std::sync::atomic::AtomicU32::new(0));
    SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
}

/// How far a locked pointer (games) moves for a move of this mouse, in
/// percent (the session settings' pointer speed).
static MOUSE_SPEED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(100);
pub const MOUSE_SPEEDS: std::ops::RangeInclusive<u32> = 10..=300;

pub fn set_mouse_speed(percent: i32) {
    let percent = u32::try_from(percent).unwrap_or(100).clamp(*MOUSE_SPEEDS.start(), *MOUSE_SPEEDS.end());
    MOUSE_SPEED.store(percent, std::sync::atomic::Ordering::Relaxed);
}

/// The picture's size in the window (window units, as the moves): a locked
/// pointer's moves are scaled to the stream by it. The window is larger when
/// the picture is fitted with bars (a 16:9 stream on a 16:10 Mac screen) or
/// shown 1:1 on a Retina screen: scaled by the window's size, the host's
/// pointer went less far than the one drawn over the picture, and clicks
/// landed away from it (2026-12-15). 0 = not known (the window's size).
static PICTURE_AREA: crate::per_session::PerSession<std::sync::atomic::AtomicU64> =
    crate::per_session::PerSession::new(|| std::sync::atomic::AtomicU64::new(0));

pub fn set_picture_area(width: f64, height: f64) {
    let unit = |v: f64| if v.is_finite() && v >= 1.0 { (v * 16.0).round().min(u32::MAX as f64) as u64 } else { 0 };
    let (w, h) = (unit(width), unit(height));
    let packed = if w > 0 && h > 0 { (w << 32) | h } else { 0 };
    PICTURE_AREA.store(packed, std::sync::atomic::Ordering::Relaxed);
}

/// The size moves are measured against: the picture's when known, else the
/// window's.
/// The stream's real size, as the host last said it (EncoderStatus); 0: not
/// said yet, the size asked for at the start is used. The host often streams
/// another size than asked for (a macOS host: its screen's or a window's;
/// a window that is resized): scaled by the size asked for, a locked
/// pointer's moves went that much too far or too short on the host, and the
/// drawn pointer and the host's drifted apart.
static STREAM_SIZE: crate::per_session::PerSession<std::sync::atomic::AtomicU64> =
    crate::per_session::PerSession::new(|| std::sync::atomic::AtomicU64::new(0));

pub fn set_stream_size(size: Option<(u32, u32)>) {
    let packed = size.map_or(0, |(w, h)| ((w as u64) << 32) | h as u64);
    STREAM_SIZE.store(packed, std::sync::atomic::Ordering::Relaxed);
}

fn stream_size(asked: (u32, u32)) -> (u32, u32) {
    let packed = STREAM_SIZE.load(std::sync::atomic::Ordering::Relaxed);
    let said = ((packed >> 32) as u32, (packed & 0xffff_ffff) as u32);
    if said.0 > 0 && said.1 > 0 { said } else { asked }
}

/// The stream's size, when the decoder has said it.
pub fn known_stream_size() -> Option<(u32, u32)> {
    let (w, h) = stream_size((0, 0));
    (w > 0 && h > 0).then_some((w, h))
}

/// Packet type 0: u8 0, i16 dx, i16 dy, u32 move number (big-endian), 9 bytes.
pub fn relative_move_packet(dx: i16, dy: i16, seq: u32) -> Vec<u8> {
    let mut buf = vec![0u8; 9];
    buf[1..3].copy_from_slice(&dx.to_be_bytes());
    buf[3..5].copy_from_slice(&dy.to_be_bytes());
    buf[5..9].copy_from_slice(&seq.to_be_bytes());
    buf
}

fn move_area(window_width: i32, window_height: i32) -> (f64, f64) {
    let packed = PICTURE_AREA.load(std::sync::atomic::Ordering::Relaxed);
    if packed == 0 {
        return (window_width as f64, window_height as f64);
    }
    ((packed >> 32) as f64 / 16.0, (packed & 0xffff_ffff) as f64 / 16.0)
}

/// How many stream pixels one window unit of move is.
fn stream_factor(speed: f64, stream: u32, area: f64) -> f64 {
    speed * if stream > 0 && area > 0.0 { stream as f64 / area } else { 1.0 }
}

fn mouse_speed() -> f64 {
    MOUSE_SPEED.load(std::sync::atomic::Ordering::Relaxed) as f64 / 100.0
}

pub fn handle_mouse_move(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    rx: i32,
    ry: i32,
    pointer_locked: bool,
    senders: &InputSenders,
) {
    let ts = get_client_timestamp();
    if !pointer_locked {
        let mut buf = vec![0u8; 13];
        buf[0] = 1; // Type 1: Absolute Mouse Position
        buf[1..3].copy_from_slice(&(x as i16).to_be_bytes());
        buf[3..5].copy_from_slice(&(y as i16).to_be_bytes());
        buf[5..7].copy_from_slice(&(width as i16).to_be_bytes());
        buf[7..9].copy_from_slice(&(height as i16).to_be_bytes());
        buf[9..13].copy_from_slice(&ts.to_be_bytes());
        let _ = senders.mouse_abs.send(Bytes::from(buf));
        RELATIVE_SCALER.lock().unwrap().reset();
    } else {
        let speed = mouse_speed();
        let (area_w, area_h) = move_area(width, height);
        let (stream_w, stream_h) = stream_size((senders.stream_width, senders.stream_height));
        let (scaled_rx, scaled_ry) = RELATIVE_SCALER.lock().unwrap().scale(
            rx,
            ry,
            stream_factor(speed, stream_w, area_w),
            stream_factor(speed, stream_h, area_h),
        );
        if scaled_rx == 0 && scaled_ry == 0 {
            // Less than a pixel of the stream so far: kept for the next move.
            return;
        }

        // Numbered: the host says which moves its pointer's position
        // includes (locked_pointer.rs).
        let seq = crate::locked_pointer::send(scaled_rx as i32, scaled_ry as i32);
        let _ = senders.mouse_rel.send(Bytes::from(relative_move_packet(scaled_rx, scaled_ry, seq)));
    }
}

/// Relative moves in the stream's pixels, from moves in the window's.
///
/// The part of a pixel that a move leaves over is carried to the next one.
/// Each move used to be rounded by itself: a mouse that reports 1000 times a
/// second moves a pixel or two at a time, so with a 1920 pixel stream in a
/// 1280 pixel window (x1.5) every single pixel became two (a third too
/// fast), while a faster hand (larger moves) was scaled right: the pointer
/// went further or less far for the same way of the hand ("it drifts",
/// 2026-12-07). In a window larger than the stream a slow move was lost
/// entirely (0.4 rounds to 0).
#[derive(Default)]
pub struct RelativeScaler {
    left_x: f64,
    left_y: f64,
}

impl RelativeScaler {
    pub const fn new() -> Self {
        Self { left_x: 0.0, left_y: 0.0 }
    }

    pub fn scale(&mut self, rx: i32, ry: i32, factor_x: f64, factor_y: f64) -> (i16, i16) {
        let one = |delta: i32, factor: f64, left: &mut f64| -> i16 {
            let exact = delta as f64 * factor + *left;
            let whole = exact.trunc().clamp(i16::MIN as f64, i16::MAX as f64);
            *left = (exact - whole).clamp(-1.0, 1.0);
            whole as i16
        };
        (one(rx, factor_x, &mut self.left_x), one(ry, factor_y, &mut self.left_y))
    }

    /// The pointer is no longer locked: what was left over belongs to no move.
    pub fn reset(&mut self) {
        *self = Self::new();
    }
}

static RELATIVE_SCALER: crate::per_session::PerSession<std::sync::Mutex<RelativeScaler>> =
    crate::per_session::PerSession::new(|| std::sync::Mutex::new(RelativeScaler::new()));

/// Mouse packet type 5: the remote computer's game mouse on or off (the
/// web client's src/gameMouse.ts sends the same). On the relative channel,
/// which does not resend: main.qml says it again every 2 s while it is on.
pub fn game_mouse_packet(on: bool) -> [u8; 2] {
    [5, u8::from(on)]
}

pub fn send_game_mouse(on: bool, senders: &InputSenders) {
    let _ = senders.mouse_rel.send(Bytes::copy_from_slice(&game_mouse_packet(on)));
}

pub fn handle_mouse_click(button: i32, is_down: bool, senders: &InputSenders) {
    if button > 0 {
        let mut buf = vec![0u8; 3];
        buf[0] = 2; // Type 2: Mouse Button Event
        buf[1] = if is_down { 1 } else { 0 };
        buf[2] = button as u8;
        let _ = senders.mouse_rel.send(Bytes::from(buf));
    }
}

/// Wheel deltas not yet sent, in Qt angle units (120 = one notch).
static WHEEL_REMAINDER: crate::per_session::PerSession<std::sync::Mutex<(i32, i32)>> =
    crate::per_session::PerSession::new(|| std::sync::Mutex::new((0, 0)));

/// Turns accumulated Qt wheel deltas into whole notches. Touchpads (two-finger
/// scrolling) report many small deltas (a few units each); dividing each one by
/// 120 on its own always gave 0, so touchpad scrolling did nothing.
fn take_wheel_notches(remainder: &mut (i32, i32), angle_x: i32, angle_y: i32) -> (i32, i32) {
    remainder.0 += angle_x;
    remainder.1 += angle_y;
    let notches = (remainder.0 / 120, remainder.1 / 120);
    remainder.0 -= notches.0 * 120;
    remainder.1 -= notches.1 * 120;
    notches
}

/// `angle_x`/`angle_y` are QWheelEvent::angleDelta (positive y = away from
/// the user, positive x = to the left).
pub fn handle_mouse_wheel(angle_x: i32, angle_y: i32, senders: &InputSenders) {
    let (notches_x, notches_y) = {
        let mut remainder = WHEEL_REMAINDER.lock().unwrap();
        take_wheel_notches(&mut remainder, angle_x, angle_y)
    };
    if notches_x == 0 && notches_y == 0 {
        return;
    }
    // Type 4 scroll packet: [4, dx, dy] in notches; the agent scrolls right
    // for dx > 0 and up for dy > 0 (the web client sends the same).
    let dx = (-notches_x).clamp(-127, 127) as i8;
    let dy = notches_y.clamp(-127, 127) as i8;
    let buf = vec![4u8, dx as u8, dy as u8];
    let _ = senders.mouse_rel.send(Bytes::from(buf));
}

#[cfg(test)]
mod tests {
    #[test]
    fn mouse_speed_is_kept_in_range() {
        use super::{mouse_speed, set_mouse_speed};
        set_mouse_speed(250);
        assert_eq!(mouse_speed(), 2.5);
        set_mouse_speed(1000);
        assert_eq!(mouse_speed(), 3.0);
        set_mouse_speed(-5);
        assert_eq!(mouse_speed(), 1.0);
        set_mouse_speed(1);
        assert_eq!(mouse_speed(), 0.1);
        set_mouse_speed(100);
    }

    /// The same way of the hand is the same way on the host, however the
    /// mouse cuts it into moves.
    #[test]
    fn a_locked_pointer_follows_the_picture_not_the_window() {
        use super::{move_area, set_picture_area, stream_factor, RelativeScaler};
        // A 1920x1080 stream fitted into a 1440x900 window (16:10 Mac
        // screen): the picture is 1440x810, bars above and below.
        set_picture_area(1440.0, 810.0);
        let (w, h) = move_area(1440, 900);
        assert_eq!((w, h), (1440.0, 810.0));
        let fx = stream_factor(1.0, 1920, w);
        let fy = stream_factor(1.0, 1080, h);
        // The same factor both ways: the host's pointer goes where the
        // drawn one does (it was 1080/900 = 1.2 down, 1.333 across).
        assert!((fx - fy).abs() < 1e-9, "{fx} {fy}");
        assert!((fy - 1080.0 / 810.0).abs() < 1e-9);
        // Moving down the whole picture moves down the whole stream.
        let mut s = RelativeScaler::new();
        let mut y = 0i32;
        for _ in 0..810 {
            y += s.scale(0, 1, fx, fy).1 as i32;
        }
        assert!((1079..=1080).contains(&y), "{y}");

        // Shown 1:1 on a Retina screen (scale 2): a 1920 stream is 960
        // points wide in a 1512 point window.
        set_picture_area(960.0, 540.0);
        assert_eq!(stream_factor(1.0, 1920, move_area(1512, 982).0), 2.0);

        // Not known (or nonsense): the window's size, as before.
        for (w, h) in [(0.0, 0.0), (f64::NAN, 500.0), (800.0, -1.0)] {
            set_picture_area(w, h);
            assert_eq!(move_area(1280, 720), (1280.0, 720.0), "{w} {h}");
        }
        assert_eq!(stream_factor(1.0, 0, 1280.0), 1.0, "no stream size yet");
    }

    /// Asked for 3840x2160, a macOS host streams its 1920x1080 screen: the
    /// moves are scaled by what it streams, not twice as far.
    #[test]
    fn a_locked_pointer_is_scaled_by_the_size_the_host_streams() {
        use super::{set_stream_size, stream_size};
        set_stream_size(None);
        assert_eq!(stream_size((3840, 2160)), (3840, 2160), "not said yet: the size asked for");
        set_stream_size(Some((1920, 1080)));
        assert_eq!(stream_size((3840, 2160)), (1920, 1080));
        set_stream_size(Some((0, 1080)));
        assert_eq!(stream_size((3840, 2160)), (3840, 2160), "nonsense: the size asked for");
        set_stream_size(None);
    }

    #[test]
    fn relative_moves_keep_what_rounding_leaves_over() {
        use super::RelativeScaler;
        let total = |moves: &[i32], factor: f64| -> i32 {
            let mut scaler = RelativeScaler::new();
            moves.iter().map(|m| scaler.scale(*m, 0, factor, 1.0).0 as i32).sum()
        };
        // 300 pixels of the window, a 1920 pixel stream in a 1280 pixel window.
        assert_eq!(total(&[1; 300], 1.5), 450);
        assert_eq!(total(&[3; 100], 1.5), 450);
        assert_eq!(total(&[300], 1.5), 450);
        assert_eq!(total(&[-1; 300], 1.5), -450);
        // A window larger than the stream: slow moves are not lost.
        assert_eq!(total(&[1; 300], 0.4), 120);
        // A turn: what was left over one way counts against the other.
        assert_eq!(total(&[1, -1, 1, -1], 1.5), 0);
        // Both axes, each with its own remainder; unscaled moves pass as they are.
        let mut scaler = RelativeScaler::new();
        assert_eq!(scaler.scale(1, 1, 1.5, 0.5), (1, 0));
        assert_eq!(scaler.scale(1, 1, 1.5, 0.5), (2, 1));
        assert_eq!(scaler.scale(7, -9, 1.0, 1.0), (7, -9));
        scaler.reset();
        assert_eq!(scaler.scale(1, 0, 1.5, 1.0), (1, 0));
        // More than a packet holds is cut, not wrapped.
        assert_eq!(RelativeScaler::new().scale(100_000, 0, 1.0, 1.0).0, i16::MAX);
    }

    use super::{game_mouse_packet, map_native_scan_to_vk, map_qt_key_to_vk, take_wheel_notches, PressedKeys};

    #[test]
    fn held_keys_are_let_go_when_the_keyboard_is_lost() {
        let mut keys = PressedKeys::default();
        assert!(keys.note(0xA2, true, false)); // Ctrl
        assert!(keys.note(0x43, true, false)); // C
        assert!(keys.note(0x43, false, false));
        assert!(keys.note(0x5B, true, false)); // Win
        assert_eq!(keys.release_all(), vec![(0x5B, false), (0xA2, false)]);
        assert!(keys.is_empty());
        assert!(keys.release_all().is_empty());
    }

    /// Alt+Tab taken by this computer: Alt was sent, its release never comes.
    #[test]
    fn alt_is_let_go_and_tapped_once_more() {
        let mut keys = PressedKeys::default();
        keys.note(0xA4, true, false);
        assert_eq!(keys.release_all(), vec![(0xA4, false), (0xA4, true), (0xA4, false)]);
    }

    #[test]
    fn a_repeating_key_stays_down() {
        let mut keys = PressedKeys::default();
        assert!(keys.note(0x57, true, false));
        // Qt: release and press pairs while the key is held.
        assert!(!keys.note(0x57, false, true));
        assert!(keys.note(0x57, true, true));
        assert!(!keys.is_empty());
        assert!(keys.note(0x57, false, false));
        assert!(keys.is_empty());
    }

    #[test]
    fn positions_from_a_mac_key_code() {
        assert_eq!(crate::input::mac_keycode_to_vk(0), 0x41); // kVK_ANSI_A
        assert_eq!(crate::input::mac_keycode_to_vk(12), 0x51); // Q, whatever the layout types there
        assert_eq!(crate::input::mac_keycode_to_vk(23), 0x35); // 5 (22 is 6)
        assert_eq!(crate::input::mac_keycode_to_vk(55), 0x5B); // Command: the Windows key
        assert_eq!(crate::input::mac_keycode_to_vk(58), 0xA4); // Option: left Alt
        assert_eq!(crate::input::mac_keycode_to_vk(59), 0xA2); // Control
        assert_eq!(crate::input::mac_keycode_to_vk(62), 0xA3); // right Control
        assert_eq!(crate::input::mac_keycode_to_vk(51), 0x08); // Delete is Backspace
        assert_eq!(crate::input::mac_keycode_to_vk(117), 0x2E); // forward Delete
        assert_eq!(crate::input::mac_keycode_to_vk(89), 0x67); // keypad 7
        assert_eq!(crate::input::mac_keycode_to_vk(92), 0x69); // keypad 9
        assert_eq!(crate::input::mac_keycode_to_vk(122), 0x70); // F1
        assert_eq!(crate::input::mac_keycode_to_vk(111), 0x7B); // F12
        assert_eq!(crate::input::mac_keycode_to_vk(126), 0x26); // Up
        // The volume keys stay here; unknown codes are not sent.
        assert_eq!(crate::input::mac_keycode_to_vk(72), 0);
        assert_eq!(crate::input::mac_keycode_to_vk(73), 0);
        assert_eq!(crate::input::mac_keycode_to_vk(74), 0);
        assert_eq!(crate::input::mac_keycode_to_vk(52), 0);
        assert_eq!(crate::input::mac_keycode_to_vk(500), 0);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn positions_from_the_native_scan_code() {
        // The kernel's key code plus 8.
        assert_eq!(map_native_scan_to_vk(30 + 8), 0x41); // KEY_A
        assert_eq!(map_native_scan_to_vk(16 + 8), 0x51); // KEY_Q, whatever the layout types there
        assert_eq!(map_native_scan_to_vk(42 + 8), 0xA0); // left Shift
        assert_eq!(map_native_scan_to_vk(54 + 8), 0xA1); // right Shift
        assert_eq!(map_native_scan_to_vk(97 + 8), 0xA3); // right Ctrl
        assert_eq!(map_native_scan_to_vk(100 + 8), 0xA5); // right Alt (AltGr)
        assert_eq!(map_native_scan_to_vk(125 + 8), 0x5B); // Super
        assert_eq!(map_native_scan_to_vk(127 + 8), 0x5D); // menu key
        assert_eq!(map_native_scan_to_vk(99 + 8), 0x2C); // Print Screen
        assert_eq!(map_native_scan_to_vk(96 + 8), 0x0D); // keypad Enter
        assert_eq!(map_native_scan_to_vk(86 + 8), 0xE2); // the key beside left Shift (ISO)
        assert_eq!(map_native_scan_to_vk(15 + 8), 0x09); // Tab
        // Not sent: the volume keys, and no position at all.
        assert_eq!(map_native_scan_to_vk(115 + 8), 0);
        assert_eq!(map_native_scan_to_vk(0), 0);
        assert_eq!(map_native_scan_to_vk(8), 0);
        assert_eq!(map_native_scan_to_vk(5000), 0);
    }

    #[test]
    fn the_game_mouse_packet_is_the_web_client_s() {
        assert_eq!(game_mouse_packet(true), [5, 1]);
        assert_eq!(game_mouse_packet(false), [5, 0]);
    }

    #[test]
    fn touchpad_deltas_add_up_to_notches() {
        let mut rem = (0, 0);
        let mut total = 0;
        for _ in 0..24 {
            total += take_wheel_notches(&mut rem, 0, 15).1; // small touchpad steps
        }
        assert_eq!(total, 3);
        assert_eq!(take_wheel_notches(&mut rem, 0, -120), (0, -1));
        assert_eq!(take_wheel_notches(&mut rem, 240, 0), (2, 0));
    }

    const SHIFT: i32 = 0x0200_0000;
    const KEYPAD: i32 = 0x2000_0000;

    #[test]
    fn symbols_map_to_their_physical_key() {
        assert_eq!(map_qt_key_to_vk(0x2d, 0), 189); // - (was Insert)
        assert_eq!(map_qt_key_to_vk(0x2e, 0), 190); // . (was Delete)
        assert_eq!(map_qt_key_to_vk(0x21, SHIFT), 0x31); // ! is Shift+1 (was PageUp)
        assert_eq!(map_qt_key_to_vk(0x40, SHIFT), 0x32); // @
        assert_eq!(map_qt_key_to_vk(0x7b, SHIFT), 219); // {
        assert_eq!(map_qt_key_to_vk(0x22, SHIFT), 222); // "
        assert_eq!(map_qt_key_to_vk(0x41, 0), 0x41); // A
        assert_eq!(map_qt_key_to_vk(0x01000002, SHIFT), 9); // Backtab
    }

    #[test]
    fn keypad_keys() {
        assert_eq!(map_qt_key_to_vk(0x37, KEYPAD), 103); // Numpad7
        assert_eq!(map_qt_key_to_vk(0x2d, KEYPAD), 109); // Numpad -
        assert_eq!(map_qt_key_to_vk(0x01000005, KEYPAD), 13); // Numpad Enter
        assert_eq!(map_qt_key_to_vk(0x01000010, KEYPAD), 36); // Home (NumLock off)
    }
}
