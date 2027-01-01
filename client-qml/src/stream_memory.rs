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
//! A computer of the home window can also be given its settings beforehand
//! ("Stream settings", `choose`). Those stay until they are changed or taken
//! back there: the settings for every computer changing does not end them.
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
    /// 0 x 0: the remote screen's own size ("Native").
    pub width: u32,
    pub height: u32,
    /// 0: this screen's refresh rate ("Match display").
    pub fps: u32,
    pub bitrate: u32,
    pub codec: String,
}

/// What else can be chosen for a computer in the home window. It counts for
/// the sessions opened there; a link of the web page brings that page's.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct More {
    /// "" = Auto.
    encoder: String,
    /// "" = the computer's main one.
    display: String,
    /// "" = Auto (GPU), "native_gpu" | "software".
    decoder: String,
    /// "" = WebRTC, "webtransport".
    input_protocol: String,
    mouse_queue: Option<u32>,
    path: crate::connection_path::Path,
    /// Windows of its applications: over what their link says, the size as
    /// their largest; 0 and "" as the link says.
    windows: Values,
}

impl More {
    /// Only what a session can be asked for.
    fn clean(mut self) -> Self {
        let word = |s: &str, most: usize| s.len() <= most && s.chars().all(|c| !c.is_control());
        if !word(&self.encoder, 32) || self.encoder == "auto" {
            self.encoder.clear();
        }
        if !word(&self.display, 256) || self.display == "default" || self.display.starts_with("window:") {
            self.display.clear();
        }
        if !matches!(self.decoder.as_str(), "native_gpu" | "software") {
            self.decoder.clear();
        }
        if self.input_protocol != "webtransport" {
            self.input_protocol.clear();
        }
        self.mouse_queue = self.mouse_queue.filter(|q| *q <= 65536 && *q != 256);
        let as_sent = Values { width: 1920, height: 1080, fps: 60, bitrate: 8000, codec: "auto".into() };
        if !self.windows.over(&as_sent).sane() {
            self.windows = Values::default();
        }
        self
    }

    fn put_into(&self, args: &mut AppArgs) {
        if !self.encoder.is_empty() {
            args.encoder = Some(self.encoder.clone());
        }
        if !self.display.is_empty() {
            args.display_id = Some(self.display.clone());
        }
        if !self.decoder.is_empty() {
            args.render_backend = crate::bridge::normalize_render_backend(&self.decoder, false);
            args.disable_cuda = crate::bridge::render_backend_disables_cuda(&args.render_backend);
        }
        if !self.input_protocol.is_empty() {
            args.input_protocol = self.input_protocol.clone();
        }
        if let Some(queue) = self.mouse_queue {
            args.mouse_queue_limit = queue;
        }
        args.connection_path = self.path;
    }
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

    /// These, and `other`'s where there is none (0, "").
    fn over(&self, other: &Values) -> Values {
        let pick = |mine: u32, theirs: u32| if mine > 0 { mine } else { theirs };
        let sized = self.width > 0 && self.height > 0;
        Values {
            width: if sized { self.width } else { other.width },
            height: if sized { self.height } else { other.height },
            fps: pick(self.fps, other.fps),
            bitrate: pick(self.bitrate, other.bitrate),
            codec: if self.codec.is_empty() { other.codec.clone() } else { self.codec.clone() },
        }
    }

    /// Values a session can be asked for (the file is the person's own, but
    /// an edited or damaged one must not start a nonsense session).
    fn sane(&self) -> bool {
        ((self.width, self.height) == (0, 0) || (self.width, self.height) == crate::bridge::THIS_SCREEN || ((160..=7680).contains(&self.width) && (120..=4320).contains(&self.height)))
            && (0..=360).contains(&self.fps)
            // "Auto", what the network carries.
            && (crate::auto_bitrate::is_auto(self.bitrate) || (250..=1_000_000).contains(&self.bitrate))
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
    /// Chosen in the home window (`choose`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    chosen: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    more: More,
}

impl Record {
    /// Made when every session of the home started with 60 fps and 8 Mbps:
    /// where that was left as it was, today's defaults ("Match display",
    /// "Auto") count; what was chosen stays.
    /// True when that changed it.
    fn follow_new_defaults(&mut self, now: &Values) -> bool {
        let was = self.link.clone();
        if (self.link.fps, now.fps) == (60, 0) {
            self.link.fps = 0;
            self.mine.fps = if self.mine.fps == 60 { 0 } else { self.mine.fps };
        }
        if (self.link.bitrate, now.bitrate) == (8000, 0) {
            self.link.bitrate = 0;
            self.mine.bitrate = if self.mine.bitrate == 8000 { 0 } else { self.mine.bitrate };
        }
        self.link != was
    }
}

fn is_default(more: &More) -> bool {
    *more == More::default()
}

type Store = BTreeMap<String, Record>;

/// The computer (and screen or application windows) a session is of.
pub fn key_of(args: &AppArgs) -> String {
    key_for(args, crate::bridge::app_window_args(args))
}

fn key_for(args: &AppArgs, windows: bool) -> String {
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
    if record.chosen && record.mine.sane() {
        // A link of the web page brings that page's own values; the ones
        // chosen in the home window stay for the sessions opened there.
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
    let (chosen, more) = store.get(&key).map(|r| (r.chosen, r.more.clone())).unwrap_or_default();
    if !mine.sane() || (mine == link && is_default(&more)) {
        // Back to the page's values: nothing of its own to keep.
        return store.remove(&key).is_some();
    }
    keep(store, key, Record { link, mine, at, chosen, more });
    true
}

fn keep(store: &mut Store, key: String, record: Record) {
    store.insert(key, record);
    while store.len() > MAX_RECORDS {
        let Some(oldest) = store.iter().min_by_key(|(_, r)| r.at).map(|(k, _)| k.clone()) else { break };
        store.remove(&oldest);
    }
}

/// A session is opened from the home window with `args` (every computer's
/// settings): the ones chosen there for this computer count against these.
fn anchor_in(store: &mut Store, args: &AppArgs) -> bool {
    let now = Values::of(args);
    let moved = store.get_mut(&key_of(args)).is_some_and(|record| record.follow_new_defaults(&now));
    match store.get_mut(&key_of(args)) {
        Some(record) if record.chosen && record.link != now => {
            record.link = now;
            true
        }
        _ => moved,
    }
}

/// Chooses `mine` and `more` for the computer of `args`, or (None) nothing
/// of its own.
fn choose_in(store: &mut Store, args: &AppArgs, mine: Option<Values>, more: More, at: u64) {
    let (key, link) = (key_for(args, false), Values::of(args));
    match mine.filter(|m| m.sane() && (*m != link || !is_default(&more))) {
        Some(mine) => keep(store, key, Record { link, mine, at, chosen: true, more }),
        None => {
            store.remove(&key);
        }
    }
}

/// What else was chosen for the computer of `args`, put into a session
/// opened from the home window.
fn put_more(store: &Store, args: &mut AppArgs) {
    if let Some(record) = store.get(&key_of(args)).filter(|r| r.chosen) {
        record.more.clone().clean().put_into(args);
    }
}

/// Windows of an application: what was chosen for them, over their link's.
fn put_windows(store: &Store, args: &mut AppArgs) {
    if !crate::bridge::app_window_args(args) {
        return;
    }
    if let Some(record) = store.get(&key_for(args, false)).filter(|r| r.chosen) {
        record.more.clone().clean().windows.over(&Values::of(args)).put_into(args);
    }
}

/// A session of the computer `id` of the home's lists, with every
/// computer's settings.
fn session_of(id: &str) -> AppArgs {
    let (host, source) = crate::hosts::split_key(id);
    let mut args = crate::id_app::session_args(host, "", "");
    args.source_id = source.map(str::to_string);
    args
}

/// What a session of the computer `id` of the home's lists starts with
/// ("" = every computer's), what `more` was chosen, and whether anything is
/// its `own`; `every` is what it has without that.
pub fn of_computer(id: &str) -> serde_json::Value {
    let mut args = session_of(id);
    let every = Values::of(&args);
    let mut store = load(&store_path());
    let more = store.get(&key_for(&args, false)).filter(|r| r.chosen).map(|r| r.more.clone().clean()).unwrap_or_default();
    apply_in(&mut store, &mut args);
    let values = Values::of(&args);
    let own = values != every || !is_default(&more);
    let mut json = serde_json::to_value(values).unwrap_or_default();
    json["own"] = own.into();
    json["more"] = serde_json::to_value(more).unwrap_or_default();
    json["every"] = serde_json::to_value(every).unwrap_or_default();
    json
}

/// "Stream settings" of the computer `id`: `values` as `of_computer` gives
/// them, or "" for every computer's.
pub fn choose(id: &str, values: &str) {
    if id.is_empty() {
        return;
    }
    let path = store_path();
    let mut store = load(&path);
    let given: serde_json::Value = serde_json::from_str(values).unwrap_or_default();
    let more: More = serde_json::from_value(given["more"].clone()).unwrap_or_default();
    choose_in(&mut store, &session_of(id), serde_json::from_value(given).ok(), more.clean(), now());
    save(&path, &store);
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
    let path = store_path();
    let mut store = load(&path);
    if anchor_in(&mut store, args) {
        save(&path, &store);
    }
    put_more(&store, args);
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
    put_windows(&store, args);
    let after = Values::of(args);
    if after != before {
        println!(
            "Stream settings kept for this computer: {}x{} {} fps {} kbps {} (the link said {}x{} {} fps {} kbps {})",
            after.width, after.height, after.fps, after.bitrate, after.codec, before.width, before.height, before.fps, before.bitrate, before.codec
        );
    }
}

/// Makes a session of a whole computer one of its application `app` or its
/// open window `window`: streamed as that computer is, but at the window's
/// own size (up to 4K); what was chosen for application windows goes over
/// it as the session starts (`apply`).
pub fn for_window(args: &mut AppArgs, app: Option<u32>, window: Option<&str>) {
    apply(args);
    (args.width, args.height) = (3840, 2160);
    args.app_id = app;
    args.display_id = window.map(str::to_string);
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
            source_no_files: false,
            untrusted: false,
            link_stream: None,
            connection_path: Default::default(),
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

    // "Stream settings" of the home window.
    #[test]
    fn what_was_chosen_beforehand_stays() {
        let mut store = Store::new();
        let every = args("h1", 1920, 1080, 60, 8000, "h264");
        let mine = Values { width: 2560, height: 1440, fps: 120, bitrate: 50000, codec: "h265".into() };
        choose_in(&mut store, &every, Some(mine.clone()), More::default(), 1);

        // Every computer's settings changed: this one keeps its own.
        let mut next = args("h1", 1280, 720, 30, 5000, "auto");
        assert!(anchor_in(&mut store, &next));
        apply_in(&mut store, &mut next);
        assert_eq!(Values::of(&next), mine);
        // Changed during that session: kept, and still the home's.
        next.bitrate = 20000;
        remember_in(&mut store, &next, 2);
        let mut again = args("h1", 1366, 768, 60, 8000, "auto");
        anchor_in(&mut store, &again);
        apply_in(&mut store, &mut again);
        assert_eq!((again.width, again.bitrate), (2560, 20000));

        // A link of the web page: the page's values, nothing lost here.
        let mut link = args("h1", 1920, 1080, 60, 30000, "auto");
        assert!(!apply_in(&mut store, &mut link));
        assert_eq!((link.width, link.bitrate), (1920, 30000));
        assert_eq!(store.len(), 1);

        // Nonsense is not kept, and "Use defaults" forgets.
        choose_in(&mut store, &every, None, More::default(), 3);
        assert!(store.is_empty());
        choose_in(&mut store, &every, Some(Values { fps: 999, ..mine }), More::default(), 4);
        assert!(store.is_empty());
    }

    #[test]
    fn the_screens_own_size_and_rate() {
        let mut store = Store::new();
        let every = args("h1", 1920, 1080, 60, 8000, "auto");
        choose_in(&mut store, &every, Some(Values { width: 0, height: 0, fps: 0, bitrate: 8000, codec: "auto".into() }), More::default(), 1);
        let mut next = args("h1", 1920, 1080, 60, 8000, "auto");
        apply_in(&mut store, &mut next);
        assert_eq!((next.width, next.height, next.fps), (0, 0, 0));
        assert!(!Values { width: 0, ..Values::of(&every) }.sane(), "half a size is none");
    }

    #[test]
    fn choices_from_before_the_defaults_were_auto() {
        let mut store = Store::new();
        let was = args("h1", 1920, 1080, 60, 8000, "auto");
        choose_in(&mut store, &was, Some(Values { width: 0, height: 0, ..Values::of(&was) }), More::default(), 1);
        let was = args("h2", 1920, 1080, 60, 8000, "auto");
        choose_in(&mut store, &was, Some(Values { fps: 30, bitrate: 20000, ..Values::of(&was) }), More::default(), 1);
        for (id, want) in [("h1", (0, 0, 0)), ("h2", (1920, 30, 20000))] {
            let mut next = args(id, 1920, 1080, 0, 0, "auto");
            assert!(anchor_in(&mut store, &next));
            apply_in(&mut store, &mut next);
            assert_eq!((next.width, next.fps, next.bitrate), want);
            assert!(!anchor_in(&mut store, &args(id, 1920, 1080, 0, 0, "auto")), "once");
        }
    }

    #[test]
    fn what_else_was_chosen() {
        let mut store = Store::new();
        let every = args("h1", 1920, 1080, 60, 8000, "auto");
        let more = More {
            encoder: "vaapi".into(),
            display: "virtual:alone".into(),
            decoder: "software".into(),
            input_protocol: "webtransport".into(),
            mouse_queue: Some(1024),
            path: crate::connection_path::Path::Direct,
            windows: Values { width: 2560, height: 1440, fps: 30, ..Default::default() },
        };
        // The picture is every computer's: kept for the rest.
        choose_in(&mut store, &every, Some(Values::of(&every)), more.clone(), 1);
        let kept: Store = serde_json::from_str(&serde_json::to_string(&store).unwrap()).unwrap();
        assert_eq!(kept["h1||screen"].more, more);

        let mut next = every.clone();
        put_more(&store, &mut next);
        apply_in(&mut store, &mut next);
        assert_eq!((next.encoder.as_deref(), next.display_id.as_deref()), (Some("vaapi"), Some("virtual:alone")));
        assert_eq!((next.render_backend.as_str(), next.disable_cuda, next.input_protocol.as_str()), ("software", true, "webtransport"));
        assert_eq!((next.mouse_queue_limit, next.connection_path), (1024, crate::connection_path::Path::Direct));
        // A change during the session, and back again, loses none of it.
        next.fps = 30;
        remember_in(&mut store, &next, 2);
        next.fps = 60;
        remember_in(&mut store, &next, 3);
        assert_eq!(store["h1||screen"].more, more);

        // Windows of an application, over what the page sent.
        let mut window = args("h1", 3840, 2160, 60, 20000, "h264");
        window.app_id = Some(3);
        put_windows(&store, &mut window);
        assert_eq!((window.width, window.fps, window.bitrate, window.codec.as_str()), (2560, 30, 20000, "h264"));
        let mut screen = args("h1", 3840, 2160, 60, 20000, "h264");
        put_windows(&store, &mut screen);
        assert_eq!(screen.width, 3840);

        // Not a session's.
        let odd = More { decoder: "x".into(), display: "window:12".into(), mouse_queue: Some(9_999_999), windows: Values { fps: 9000, ..Default::default() }, ..Default::default() };
        assert!(is_default(&odd.clean()));
    }

    // A record kept by a version before "chosen".
    #[test]
    fn an_older_record_is_read() {
        let text = r#"{"h1||screen":{"link":{"width":1920,"height":1080,"fps":60,"bitrate":8000,"codec":"auto"},"mine":{"width":1920,"height":1080,"fps":30,"bitrate":8000,"codec":"auto"},"at":1}}"#;
        let mut store: Store = serde_json::from_str(text).unwrap();
        let mut a = args("h1", 1920, 1080, 60, 8000, "auto");
        apply_in(&mut store, &mut a);
        assert_eq!(a.fps, 30);
        assert_eq!(serde_json::to_string(&store).unwrap(), text);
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
        let mine = Values { width: 1920, height: 1080, fps: 999, bitrate: 20000, codec: "auto".into() };
        store.insert("h1||screen".into(), Record { link, mine, at: 1, chosen: false, more: More::default() });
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
