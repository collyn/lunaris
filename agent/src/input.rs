use crate::buffer::ByteBuffer;
use num_derive::FromPrimitive;
use num_traits::FromPrimitive;
use tracing::warn;

// ── Input protocol types ────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButtonAction {
    Press,
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, FromPrimitive)]
pub enum MouseButton {
    Left = 1,
    Middle = 2,
    Right = 3,
    X1 = 4,
    X2 = 5,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyAction {
    Down,
    Up,
}

bitflags::bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct KeyModifiers: i8 {
        const SHIFT = 0x01;
        const CTRL  = 0x02;
        const ALT   = 0x04;
        const META  = 0x08;
    }
}

bitflags::bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct KeyFlags: i8 {
        const NONE = 0;
    }
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchEventType {
    Down,
    Move,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, FromPrimitive)]
pub enum ControllerType {
    Unknown = 0,
    Xbox = 1,
    PlayStation = 2,
    Nintendo = 3,
}

bitflags::bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ControllerButtons: u32 {
        const A              = 0x0001;
        const B              = 0x0002;
        const X              = 0x0004;
        const Y              = 0x0008;
        const UP             = 0x0010;
        const DOWN           = 0x0020;
        const LEFT           = 0x0040;
        const RIGHT          = 0x0080;
        const LB             = 0x0100;
        const RB             = 0x0200;
        const START          = 0x0400;
        const BACK           = 0x0800;
        const LS_CLICK       = 0x1000;
        const RS_CLICK       = 0x2000;
        const SPECIAL        = 0x4000;
    }
}

bitflags::bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ControllerCapabilities: u32 {
        const ANALOG_TRIGGERS = 0x01;
        const RUMBLE          = 0x02;
        const TRIGGER_RUMBLE  = 0x04;
        const TOUCHPAD        = 0x08;
        const ACCEL           = 0x10;
        const GYRO            = 0x20;
        const BATTERY         = 0x40;
        const RGB_LED         = 0x80;
    }
}

// ── Transport Channel IDs ───────────────────────────────────────────────

#[allow(dead_code)]
pub struct TransportChannelId;

#[allow(dead_code)]
impl TransportChannelId {
    pub const GENERAL: u8 = 0;
    pub const STATS: u8 = 1;
    pub const HOST_VIDEO: u8 = 2;
    pub const HOST_AUDIO: u8 = 3;
    pub const MOUSE_RELIABLE: u8 = 4;
    pub const MOUSE_ABSOLUTE: u8 = 5;
    pub const MOUSE_RELATIVE: u8 = 6;
    pub const KEYBOARD: u8 = 7;
    pub const TOUCH: u8 = 8;
    pub const CONTROLLERS: u8 = 9;
    pub const CONTROLLER0: u8 = 10;
    pub const CONTROLLER1: u8 = 11;
    pub const CONTROLLER2: u8 = 12;
    pub const CONTROLLER3: u8 = 13;
    pub const CONTROLLER4: u8 = 14;
    pub const CONTROLLER5: u8 = 15;
    pub const CONTROLLER6: u8 = 16;
    pub const CONTROLLER7: u8 = 17;
    pub const CONTROLLER8: u8 = 18;
    pub const CONTROLLER9: u8 = 19;
    pub const CONTROLLER10: u8 = 20;
    pub const CONTROLLER11: u8 = 21;
    pub const CONTROLLER12: u8 = 22;
    pub const CONTROLLER13: u8 = 23;
    pub const CONTROLLER14: u8 = 24;
    pub const CONTROLLER15: u8 = 25;
    pub const RTT: u8 = 26;
    pub const MOUSE_RAW: u8 = 27;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportChannel(pub u8);

// ── Inbound Packet ──────────────────────────────────────────────────────

#[derive(Debug)]
#[allow(dead_code)]
pub enum InboundPacket {
    MouseMove {
        delta_x: i16,
        delta_y: i16,
        timestamp: u32,
    },
    MousePosition {
        x: i16,
        y: i16,
        reference_width: i16,
        reference_height: i16,
        timestamp: u32,
    },
    MouseButton {
        action: MouseButtonAction,
        button: MouseButton,
    },
    /// The viewer turns the game mouse on or off (agent/src/game_mouse).
    GameMouse {
        on: bool,
    },
    HighResScroll {
        delta_x: i16,
        delta_y: i16,
    },
    Scroll {
        delta_x: i8,
        delta_y: i8,
    },
    Key {
        action: KeyAction,
        modifiers: KeyModifiers,
        key: u16,
        flags: KeyFlags,
    },
    Text {
        text: String,
    },
    Touch {
        pointer_id: u32,
        x: f32,
        y: f32,
        pressure_or_distance: f32,
        contact_area_major: f32,
        contact_area_minor: f32,
        rotation: Option<u16>,
        event_type: TouchEventType,
    },
    ControllerConnected {
        id: u8,
        ty: ControllerType,
        supported_buttons: ControllerButtons,
        capabilities: ControllerCapabilities,
    },
    ControllerDisconnected {
        id: u8,
    },
    ControllerState {
        id: u8,
        buttons: ControllerButtons,
        left_trigger: u8,
        right_trigger: u8,
        left_stick_x: i16,
        left_stick_y: i16,
        right_stick_x: i16,
        right_stick_y: i16,
    },
    RequestVideoIdr,
    /// Dynamic bitrate change from web client.
    SetBitrate { kbps: u32 },
    /// Dynamic FPS change from web client.
    SetFps { fps: u32 },
    /// `{"type":"host_mute","value":1}`: this computer's sound off while
    /// this viewer is here (0: back on). The viewer still hears it.
    HostMute { on: bool },
    /// `{"type":"privacy","value":1}`: this computer's screens covered for
    /// the people here while this viewer is connected (cover.rs).
    Privacy { on: bool },
    /// `{"type":"focus_window"}`: the viewer's window of a `window:<hwnd>`
    /// stream got the focus; that window comes to the front here.
    /// `id`: which window of the session ("window:<hwnd>"; none: the
    /// session's own).
    FocusWindow { id: Option<String> },
    /// `{"type":"resize_window","width":W,"height":H,"maximized":bool}`:
    /// the viewer's window of a `window:<hwnd>` stream was resized (or
    /// maximised); the window follows.
    ResizeWindow { id: Option<String>, width: u32, height: u32, maximized: bool },
    /// `{"type":"fullscreen_window","on":bool}`: the viewer's full-screen
    /// button (F11): the window goes full screen (macOS: its own full
    /// screen), or back.
    FullscreenWindow { id: Option<String>, on: bool },
    /// `{"type":"close_window"}`: the viewer's window was closed.
    CloseWindow { id: Option<String> },
    /// `{"type":"pointer_window","id":"window:<hwnd>"}`: the pointer is over
    /// the viewer's window of that window: absolute moves are relative to it.
    PointerWindow { id: String },
}

#[allow(dead_code)]
impl InboundPacket {
    pub const CONTROLLER_CHANNELS: [u8; 16] = [
        TransportChannelId::CONTROLLER0,
        TransportChannelId::CONTROLLER1,
        TransportChannelId::CONTROLLER2,
        TransportChannelId::CONTROLLER3,
        TransportChannelId::CONTROLLER4,
        TransportChannelId::CONTROLLER5,
        TransportChannelId::CONTROLLER6,
        TransportChannelId::CONTROLLER7,
        TransportChannelId::CONTROLLER8,
        TransportChannelId::CONTROLLER9,
        TransportChannelId::CONTROLLER10,
        TransportChannelId::CONTROLLER11,
        TransportChannelId::CONTROLLER12,
        TransportChannelId::CONTROLLER13,
        TransportChannelId::CONTROLLER14,
        TransportChannelId::CONTROLLER15,
    ];

    pub fn deserialize(channel: TransportChannel, bytes: &[u8]) -> Option<Self> {
        let mut buffer = ByteBuffer::new(bytes);

        match channel {
            TransportChannel(TransportChannelId::GENERAL) => {
                if buffer.remaining() < 2 {
                    return None;
                }
                let len = buffer.get_u16();
                let text = match buffer.get_utf8_raw(len as usize) {
                    Ok(t) => t,
                    Err(err) => {
                        warn!("Failed to read general message: {}", err);
                        return None;
                    }
                };
                Self::parse_general_command(&text)
            }
            TransportChannel(TransportChannelId::HOST_VIDEO) => {
                if buffer.remaining() < 1 {
                    return None;
                }
                let ty = buffer.get_u8();
                if ty == 0 {
                    Some(InboundPacket::RequestVideoIdr)
                } else {
                    None
                }
            }
            TransportChannel(
                TransportChannelId::MOUSE_ABSOLUTE
                | TransportChannelId::MOUSE_RELIABLE
                | TransportChannelId::MOUSE_RELATIVE
                | TransportChannelId::MOUSE_RAW,
            ) => {
                if buffer.remaining() < 1 {
                    return None;
                }
                let ty = buffer.get_u8();
                if ty == 0 {
                    if buffer.remaining() < 4 {
                        return None;
                    }
                    let delta_x = buffer.get_i16();
                    let delta_y = buffer.get_i16();
                    let timestamp = if buffer.remaining() >= 4 {
                        buffer.get_u32()
                    } else {
                        0
                    };
                    Some(InboundPacket::MouseMove {
                        delta_x,
                        delta_y,
                        timestamp,
                    })
                } else if ty == 1 {
                    if buffer.remaining() < 8 {
                        return None;
                    }
                    let x = buffer.get_i16();
                    let y = buffer.get_i16();
                    let reference_width = buffer.get_i16();
                    let reference_height = buffer.get_i16();
                    let timestamp = if buffer.remaining() >= 4 {
                        buffer.get_u32()
                    } else {
                        0
                    };
                    Some(InboundPacket::MousePosition {
                        x,
                        y,
                        reference_width,
                        reference_height,
                        timestamp,
                    })
                } else if ty == 2 {
                    if buffer.remaining() < 2 {
                        return None;
                    }
                    let action = if buffer.get_bool() {
                        MouseButtonAction::Press
                    } else {
                        MouseButtonAction::Release
                    };
                    let button = MouseButton::from_u8(buffer.get_u8())?;
                    Some(InboundPacket::MouseButton { action, button })
                } else if ty == 3 {
                    if buffer.remaining() < 4 {
                        return None;
                    }
                    let delta_x = buffer.get_i16();
                    let delta_y = buffer.get_i16();
                    Some(InboundPacket::HighResScroll { delta_x, delta_y })
                } else if ty == 4 {
                    if buffer.remaining() < 2 {
                        return None;
                    }
                    let delta_x = buffer.get_i8();
                    let delta_y = buffer.get_i8();
                    Some(InboundPacket::Scroll { delta_x, delta_y })
                } else if ty == 5 {
                    if buffer.remaining() < 1 {
                        return None;
                    }
                    Some(InboundPacket::GameMouse { on: buffer.get_u8() != 0 })
                } else {
                    None
                }
            }
            TransportChannel(TransportChannelId::KEYBOARD) => {
                if buffer.remaining() < 1 {
                    return None;
                }
                let ty = buffer.get_u8();
                if ty == 0 {
                    if buffer.remaining() < 4 {
                        return None;
                    }
                    let action = if buffer.get_bool() {
                        KeyAction::Down
                    } else {
                        KeyAction::Up
                    };
                    let modifiers = KeyModifiers::from_bits(buffer.get_u8() as i8)?;
                    let key = buffer.get_u16();
                    Some(InboundPacket::Key {
                        action,
                        modifiers,
                        key,
                        flags: KeyFlags::empty(),
                    })
                } else if ty == 1 {
                    // Text (phone keyboards): u16 big-endian byte length, then UTF-8.
                    if buffer.remaining() < 2 {
                        return None;
                    }
                    let len = buffer.get_u16() as usize;
                    // The length is in bytes (get_utf8_raw counts characters).
                    if buffer.remaining() < len {
                        return None;
                    }
                    let mut raw = vec![0u8; len];
                    buffer.get_u8_array(&mut raw);
                    let text = String::from_utf8(raw).ok()?;
                    Some(InboundPacket::Text { text })
                } else {
                    None
                }
            }
            TransportChannel(TransportChannelId::TOUCH) => {
                if buffer.remaining() < 27 {
                    return None;
                }
                let event_type = match buffer.get_u8() {
                    0 => TouchEventType::Down,
                    1 => TouchEventType::Move,
                    2 => TouchEventType::Cancel,
                    _ => return None,
                };
                let pointer_id = buffer.get_u32();
                let x = buffer.get_f32();
                let y = buffer.get_f32();
                let pressure_or_distance = buffer.get_f32();
                let contact_area_major = buffer.get_f32();
                let contact_area_minor = buffer.get_f32();
                let rotation = buffer.get_u16();

                Some(InboundPacket::Touch {
                    pointer_id,
                    x,
                    y,
                    pressure_or_distance,
                    contact_area_major,
                    contact_area_minor,
                    rotation: Some(rotation),
                    event_type,
                })
            }
            _ => None,
        }
    }

    /// Lightweight JSON command parser for dynamic settings.
    /// Parses commands like: {"type":"set_bitrate","value":8000}
    /// Returns the value as u32 if the command matches.
    /// A JSON command on the general channel, by its `type`:
    /// `{"type":"set_bitrate","value":20000}` or `{"type":"set_fps","value":60}`.
    /// The JSON is parsed rather than searched for text, so a word anywhere in
    /// it (a "Stopwatch" field once read as a stop, issue #3) cannot change
    /// what the command is. The value is bounded by whoever applies it.
    fn parse_general_command(text: &str) -> Option<Self> {
        let json: serde_json::Value = serde_json::from_str(text).ok()?;
        let id = json.get("id").and_then(|v| v.as_str()).filter(|v| v.starts_with("window:")).map(str::to_string);
        match json.get("type")?.as_str()? {
            "focus_window" => return Some(Self::FocusWindow { id }),
            "close_window" => return Some(Self::CloseWindow { id }),
            "fullscreen_window" => {
                return Some(Self::FullscreenWindow { id, on: json.get("on").and_then(|v| v.as_bool())? });
            }
            "pointer_window" => return Some(Self::PointerWindow { id: id? }),
            "resize_window" => {
                let size = |k: &str| json.get(k).and_then(|v| v.as_u64()).map(|v| v.min(16384) as u32);
                let maximized = json.get("maximized").and_then(|v| v.as_bool()).unwrap_or(false);
                return Some(Self::ResizeWindow { id, width: size("width")?, height: size("height")?, maximized });
            }
            _ => {}
        }
        let value = json.get("value")?;
        // Whole numbers; a fraction is cut (as the text scan did before).
        let value = value
            .as_u64()
            .or_else(|| value.as_f64().filter(|v| *v >= 0.0).map(|v| v as u64))?
            .min(u32::MAX as u64) as u32;
        match json.get("type")?.as_str()? {
            "set_bitrate" => Some(Self::SetBitrate { kbps: value }),
            "set_fps" => Some(Self::SetFps { fps: value }),
            "host_mute" => Some(Self::HostMute { on: value != 0 }),
            "privacy" => Some(Self::Privacy { on: value != 0 }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The web client's text event: type 1, u16 big-endian length, UTF-8.
    fn text_packet(text: &str) -> Vec<u8> {
        let mut v = vec![1u8];
        v.extend_from_slice(&(text.len() as u16).to_be_bytes());
        v.extend_from_slice(text.as_bytes());
        v
    }

    #[test]
    fn the_viewer_turns_the_game_mouse_on_and_off() {
        let on = InboundPacket::deserialize(TransportChannel(TransportChannelId::MOUSE_RELIABLE), &[5, 1]);
        assert!(matches!(on, Some(InboundPacket::GameMouse { on: true })));
        let off = InboundPacket::deserialize(TransportChannel(TransportChannelId::MOUSE_RELIABLE), &[5, 0]);
        assert!(matches!(off, Some(InboundPacket::GameMouse { on: false })));
        assert!(InboundPacket::deserialize(TransportChannel(TransportChannelId::MOUSE_RELIABLE), &[5]).is_none());
    }

    #[test]
    fn text_from_a_phone_keyboard() {
        let packet = InboundPacket::deserialize(TransportChannel(TransportChannelId::KEYBOARD), &text_packet("việt"));
        match packet {
            Some(InboundPacket::Text { text }) => assert_eq!(text, "việt"),
            other => panic!("unexpected {:?}", other.is_some()),
        }
    }

    /// A general channel message: u16 big-endian length, then the JSON.
    fn general(text: &str) -> Option<InboundPacket> {
        let mut v = (text.len() as u16).to_be_bytes().to_vec();
        v.extend_from_slice(text.as_bytes());
        InboundPacket::deserialize(TransportChannel(TransportChannelId::GENERAL), &v)
    }

    #[test]
    fn general_commands_go_by_their_type() {
        assert!(matches!(general(r#"{"type":"set_fps","value":30,"why":"Stopwatch"}"#), Some(InboundPacket::SetFps { fps: 30 })));
        assert!(matches!(general(r#"{"type": "set_bitrate", "value": 20000}"#), Some(InboundPacket::SetBitrate { kbps: 20000 })));
        assert!(matches!(general(r#"{"value":60,"type":"set_fps"}"#), Some(InboundPacket::SetFps { fps: 60 })));
        assert!(matches!(general(r#"{"type":"set_fps","value":29.97}"#), Some(InboundPacket::SetFps { fps: 29 })));
        assert!(matches!(general(r#"{"type":"host_mute","value":1}"#), Some(InboundPacket::HostMute { on: true })));
        assert!(matches!(general(r#"{"type":"host_mute","value":0}"#), Some(InboundPacket::HostMute { on: false })));
        assert!(matches!(general(r#"{"type":"privacy","value":1}"#), Some(InboundPacket::Privacy { on: true })));
        assert!(matches!(general(r#"{"type":"privacy","value":0}"#), Some(InboundPacket::Privacy { on: false })));
        assert!(matches!(general(r#"{"type":"focus_window"}"#), Some(InboundPacket::FocusWindow { id: None })));
        assert!(matches!(general(r#"{"type":"close_window"}"#), Some(InboundPacket::CloseWindow { id: None })));
        assert!(matches!(
            general(r#"{"type":"resize_window","width":800,"height":600}"#),
            Some(InboundPacket::ResizeWindow { id: None, width: 800, height: 600, maximized: false })
        ));
        match general(r#"{"type":"pointer_window","id":"window:42"}"#) {
            Some(InboundPacket::PointerWindow { id }) => assert_eq!(id, "window:42"),
            _ => panic!("pointer_window"),
        }
        assert!(general(r#"{"type":"pointer_window","id":"0"}"#).is_none());
        assert!(general(r#"{"type":"resize_window","width":800}"#).is_none());
        assert!(matches!(
            general(r#"{"type":"fullscreen_window","id":"window:7","on":true}"#),
            Some(InboundPacket::FullscreenWindow { id: Some(ref w), on: true }) if w == "window:7"
        ));
        assert!(general(r#"{"type":"fullscreen_window"}"#).is_none(), "on or off must be said");
        assert!(matches!(general(r#"{"type":"set_bitrate","value":99999999999}"#), Some(InboundPacket::SetBitrate { kbps: u32::MAX })));
        // A stop, or the word in it, is no command; nor is a broken one.
        assert!(general(r#"{"type":"stop"}"#).is_none());
        assert!(general("Stop").is_none());
        assert!(general(r#"{"type":"set_fps","value":-5}"#).is_none());
        assert!(general(r#"{"type":"set_fps"}"#).is_none());
        assert!(general(r#"{"type":"set_fps","value":"#).is_none());
    }

    #[test]
    fn short_text_packet_is_rejected() {
        assert!(InboundPacket::deserialize(TransportChannel(TransportChannelId::KEYBOARD), &[1, 0]).is_none());
        assert!(InboundPacket::deserialize(TransportChannel(TransportChannelId::KEYBOARD), &[1, 0, 9, b'a']).is_none());
    }
}
