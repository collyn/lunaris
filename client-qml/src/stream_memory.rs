//! The stream settings a person changed during a session (resolution, frame
//! rate, bitrate, codec), kept per computer and used again the next time it
//! is opened.
//!
//! A session's settings come from its `lunaris://` link, which the web page
//! fills from its own settings for the computer (web/src/streamPrefs.ts);
//! what was changed here never reached the page, so every new session
//! started from the page's values again. Each record keeps the link's values
//! it was made against: while the page still sends those, this app's choice
//! is used; once the page sends others (they were changed there since), the
//! page's win and the record is dropped. The last change wins, wherever it
//! was made.
//!
//! Kept in `stream_memory.json` beside `client_config.json`; a computer's
//! screen and its application windows are kept apart.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::bridge::AppArgs;

/// The most computers kept (the oldest are forgotten).
const MAX_RECORDS: usize = 300;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Values {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate: u32,
    pub codec: String,
}

impl Values {
    pub fn of(args: &AppArgs) -> Self {
        Values { width: args.width, height: args.height, fps: args.fps, bitrate: args.bitrate, codec: args.codec.clone() }
    }

    fn put_into(&self, args: &mut AppArgs) {
        args.width = self.width;
        args.height = self.height;
        args.fps = self.fps;
        args.bitrate = self.bitrate;
        args.codec = self.codec.clone();
    }

    /// Values a session can be asked for (the file is the person's own, but
    /// an edited or damaged one must not start a nonsense session).
    fn sane(&self) -> bool {
        (160..=7680).contains(&self.width)
            && (120..=4320).contains(&self.height)
            && (1..=360).contains(&self.fps)
            && (250..=1_000_000).contains(&self.bitrate)
            && matches!(self.codec.as_str(), "auto" | "h264" | "h265" | "hevc" | "av1" | "h264_444" | "h264-444")
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Record {
    /// The link's values when the choice was made.
    link: Values,
    /// What was chosen in the session.
    mine: Values,
    /// When (seconds since 1970): the oldest go first.
    at: u64,
}

type Store = BTreeMap<String, Record>;

/// The computer (and screen or application windows) a session is of.
pub fn key_of(args: &AppArgs) -> String {
    let windows = args.app_id.is_some_and(|id| id > 0) || args.display_id.as_deref().is_some_and(|d| d.starts_with("window:"));
    format!(
        "{}|{}|{}",
        args.host_id,
        args.source_id.as_deref().unwrap_or(""),
        if windows { "windows" } else { "screen" }
    )
}

fn store_path() -> PathBuf {
    crate::bridge::config_path().with_file_name("stream_memory.json")
}

fn load(path: &Path) -> Store {
    std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn save(path: &Path, store: &Store) {
    if let Ok(text) = serde_json::to_vec_pretty(store) {
        if let Err(e) = crate::secure_fs::write_private(path, &text) {
            eprintln!("Stream settings could not be kept: {e}");
        }
    }
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// The settings kept for `args`'s computer, put into `args` (once: the
/// link's own values are kept in `args.link_stream`). True when `store`
/// changed (a record dropped).
fn apply_in(store: &mut Store, args: &mut AppArgs) -> bool {
    if args.link_stream.is_some() {
        return false;
    }
    let link = Values::of(args);
    args.link_stream = Some(link.clone());
    let key = key_of(args);
    let Some(record) = store.get(&key) else { return false };
    if record.link == link && record.mine.sane() {
        record.mine.put_into(args);
        return false;
    }
    // Changed on the web page since (or not usable): the page's values.
    store.remove(&key);
    true
}

/// What the session of `args` runs with now, kept for its computer. True
/// when `store` changed.
fn remember_in(store: &mut Store, args: &AppArgs, at: u64) -> bool {
    let Some(link) = args.link_stream.clone() else { return false };
    let key = key_of(args);
    let mine = Values::of(args);
    if mine == link || !mine.sane() {
        // Back to the page's values: nothing of its own to keep.
        return store.remove(&key).is_some();
    }
    store.insert(key, Record { link, mine, at });
    while store.len() > MAX_RECORDS {
        let Some(oldest) = store.iter().min_by_key(|(_, r)| r.at).map(|(k, _)| k.clone()) else { break };
        store.remove(&oldest);
    }
    true
}

/// The picture a person chose for every computer (Settings of the home
/// window, `app_settings.json`): `picture` is { "width", "height", "fps",
/// "bitrate", "codec" }, each left out when it was not chosen.
fn with_defaults(args: &mut AppArgs, settings: &serde_json::Value) {
    let picture = &settings["picture"];
    let number = |key: &str, now: u32| picture[key].as_u64().and_then(|v| u32::try_from(v).ok()).unwrap_or(now);
    let chosen = Values {
        width: number("width", args.width),
        height: number("height", args.height),
        fps: number("fps", args.fps),
        bitrate: number("bitrate", args.bitrate),
        codec: picture["codec"].as_str().unwrap_or(&args.codec).to_string(),
    };
    if chosen.sane() {
        (args.width, args.height, args.fps, args.bitrate, args.codec) = (chosen.width, chosen.height, chosen.fps, chosen.bitrate, chosen.codec);
    }
}

/// Puts them into a session opened from the home window; what was chosen
/// for that computer (`apply`) still goes over them.
pub fn apply_defaults(args: &mut AppArgs) {
    let path = crate::bridge::app_config_file("app_settings.json");
    if let Some(settings) = std::fs::read(path).ok().and_then(|d| serde_json::from_slice::<serde_json::Value>(&d).ok()) {
        with_defaults(args, &settings);
    }
}

/// Puts the settings kept for this computer into `args` (a session about to
/// start, or the settings menu about to show them).
pub fn apply(args: &mut AppArgs) {
    if args.link_stream.is_some() {
        return;
    }
    let path = store_path();
    let mut store = load(&path);
    let before = Values::of(args);
    if apply_in(&mut store, args) {
        save(&path, &store);
    }
    let after = Values::of(args);
    if after != before {
        println!(
            "Stream settings kept for this computer: {}x{} {} fps {} kbps {} (the link said {}x{} {} fps {} kbps {})",
            after.width, after.height, after.fps, after.bitrate, after.codec, before.width, before.height, before.fps, before.bitrate, before.codec
        );
    }
}

/// Keeps what the session of `args` was changed to.
pub fn remember(args: &AppArgs) {
    let path = store_path();
    let mut store = load(&path);
    if remember_in(&mut store, args, now()) {
        save(&path, &store);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(host: &str, w: u32, h: u32, fps: u32, bitrate: u32, codec: &str) -> AppArgs {
        AppArgs {
            host_id: host.into(),
            server_url: "wss://example:8443".into(),
            token: String::new(),
            width: w,
            height: h,
            fps,
            bitrate,
            codec: codec.into(),
            app_id: None,
            mouse_queue_limit: 0,
            host_name: String::new(),
            disable_cuda: false,
            render_backend: String::new(),
            input_protocol: String::new(),
            encoder: None,
            display_id: None,
            source_id: None,
            untrusted: false,
            link_stream: None,
        }
    }

    #[test]
    fn the_picture_chosen_for_every_computer() {
        let mut a = args("h1", 1920, 1080, 60, 8000, "h264");
        with_defaults(&mut a, &serde_json::json!({ "theme": "dark", "codec": "av1" }));
        assert_eq!((a.width, a.bitrate, a.codec.as_str()), (1920, 8000, "h264"), "nothing chosen, an old version's store left alone");
        with_defaults(&mut a, &serde_json::json!({ "picture": { "codec": "auto", "bitrate": 20000 } }));
        assert_eq!((a.width, a.bitrate, a.codec.as_str()), (1920, 20000, "auto"));
        with_defaults(&mut a, &serde_json::json!({ "picture": { "codec": "vp8", "width": 2560 } }));
        assert_eq!((a.width, a.codec.as_str()), (1920, "auto"), "not a session's values");
    }

    #[test]
    fn a_change_is_used_next_time() {
        let mut store = Store::new();
        let mut first = args("h1", 1920, 1080, 60, 20000, "auto");
        assert!(!apply_in(&mut store, &mut first));
        first.fps = 120;
        first.bitrate = 50000;
        assert!(remember_in(&mut store, &first, 1));

        let mut next = args("h1", 1920, 1080, 60, 20000, "auto");
        apply_in(&mut store, &mut next);
        assert_eq!((next.fps, next.bitrate), (120, 50000));
        // Applied once: a second call changes nothing.
        apply_in(&mut store, &mut next);
        assert_eq!((next.fps, next.bitrate), (120, 50000));
        assert_eq!(next.link_stream, Some(Values { width: 1920, height: 1080, fps: 60, bitrate: 20000, codec: "auto".into() }));
    }

    #[test]
    fn a_change_on_the_web_page_wins() {
        let mut store = Store::new();
        let mut first = args("h1", 1920, 1080, 60, 20000, "auto");
        apply_in(&mut store, &mut first);
        first.bitrate = 50000;
        remember_in(&mut store, &first, 1);

        // The page now sends 30 Mbit/s: its value, and the record is gone.
        let mut next = args("h1", 1920, 1080, 60, 30000, "auto");
        assert!(apply_in(&mut store, &mut next));
        assert_eq!(next.bitrate, 30000);
        assert!(store.is_empty());
    }

    #[test]
    fn back_to_the_link_values_forgets() {
        let mut store = Store::new();
        let mut s = args("h1", 1920, 1080, 60, 20000, "h264");
        apply_in(&mut store, &mut s);
        s.codec = "h265".into();
        remember_in(&mut store, &s, 1);
        s.codec = "h264".into();
        assert!(remember_in(&mut store, &s, 2));
        assert!(store.is_empty());
    }

    #[test]
    fn computers_screens_and_windows_kept_apart() {
        let mut store = Store::new();
        let mut screen = args("h1", 1920, 1080, 60, 20000, "auto");
        apply_in(&mut store, &mut screen);
        screen.fps = 30;
        remember_in(&mut store, &screen, 1);

        let mut window = args("h1", 1920, 1080, 60, 20000, "auto");
        window.app_id = Some(4);
        apply_in(&mut store, &mut window);
        assert_eq!(window.fps, 60);

        let mut other = args("h2", 1920, 1080, 60, 20000, "auto");
        apply_in(&mut store, &mut other);
        assert_eq!(other.fps, 60);
    }

    #[test]
    fn nonsense_is_not_used() {
        let mut store = Store::new();
        let link = Values { width: 1920, height: 1080, fps: 60, bitrate: 20000, codec: "auto".into() };
        let mine = Values { width: 1920, height: 1080, fps: 0, bitrate: 20000, codec: "auto".into() };
        store.insert("h1||screen".into(), Record { link, mine, at: 1 });
        let mut s = args("h1", 1920, 1080, 60, 20000, "auto");
        apply_in(&mut store, &mut s);
        assert_eq!(s.fps, 60);
    }

    #[test]
    fn the_oldest_go_first() {
        let mut store = Store::new();
        for n in 0..(MAX_RECORDS as u64 + 5) {
            let mut s = args(&format!("h{n}"), 1920, 1080, 60, 20000, "auto");
            apply_in(&mut store, &mut s);
            s.fps = 30;
            remember_in(&mut store, &s, n);
        }
        assert_eq!(store.len(), MAX_RECORDS);
        assert!(!store.contains_key("h0||screen"));
        assert!(store.contains_key(&format!("h{}||screen", MAX_RECORDS + 4)));
    }
}
