//! The other windows of an application shown on its own (its dialogs), in
//! the same session as its main window: each on one of the session's extra
//! video tracks ("popup0".."popup2", made with the session), so that a
//! dialog shows as soon as it opens, without a session of its own.
//!
//! ```text
//!   window_state task (250 ms): apps::window_state(main)
//!     new dialog  -> free slot -> media_hub::join("window:<dialog>") -> pump
//!     dialog gone -> slot freed (its pipeline stops with its last viewer)
//!     -> {"type":"window_state", title, fullscreen, slots:[{slot,id,title,width,height}]}
//!   pump: VideoFrame -> RTP packets -> slot track
//! ```
//!
//! The viewer opens a window per slot and sends its input with the window's
//! id (`pointer_window`, `focus_window`, ...): only the windows listed here
//! (`apps::session_window`) are accepted.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lunaris_media::pipeline::{MediaEvent, PipelineCommand};
use lunaris_media::types::StreamConfig;
use rtc::rtp::{header::Header, packet::Packet, packetizer::Payloader};
use tokio::sync::mpsc;
use tracing::{info, warn};
use webrtc::data_channel::{DataChannel, RTCDataChannelState};
use webrtc::media_stream::track_local::{static_rtp::TrackLocalStaticRTP, TrackLocal, TrackLocalEvent};

use crate::bridge::VideoPayloader;
use crate::video::h264::reader::H264Reader;
use crate::video::h265::reader::H265Reader;
use crate::video::{frame_buffer, trim_bytes_to_range};

/// Extra video tracks of an application window's session.
pub const SLOTS: usize = 4;

/// One extra video track.
pub struct SlotTrack {
    pub track: Arc<TrackLocalStaticRTP>,
    pub ssrc: u32,
}

/// What the dialogs' pictures are encoded with: the session's own stream.
#[derive(Clone)]
pub struct SlotStream {
    pub codec: String,
    pub payload_type: u8,
    pub config: StreamConfig,
}

fn new_payloader(codec: &str) -> VideoPayloader {
    use crate::video::av1::LunarisAv1Payloader;
    use crate::video::h264::payloader::H264Payloader;
    use crate::video::h265::payloader::H265Payloader;
    match codec {
        "h265" => VideoPayloader::H265(H265Payloader::default()),
        "av1" => VideoPayloader::Av1(LunarisAv1Payloader::new()),
        _ => VideoPayloader::H264(H264Payloader::default()),
    }
}

/// The RTP packets of one encoded frame (as the session's packager makes
/// them, without its pacing: a dialog's frames are small).
fn frame_packets(payloader: &mut VideoPayloader, frame: Vec<u8>, timestamp: u32, payload_type: u8, ssrc: u32) -> Vec<Packet> {
    let mut samples = Vec::new();
    match payloader {
        VideoPayloader::H264(_) => {
            let mut reader = H264Reader::new(frame_buffer(frame));
            while let Ok(Some(nal)) = reader.next_nal() {
                if nal.header.nal_unit_type == crate::video::h264::NalUnitType::FillerData {
                    continue;
                }
                samples.push(trim_bytes_to_range(nal.full, nal.header_range.start..nal.payload_range.end));
            }
        }
        VideoPayloader::H265(_) => {
            let mut reader = H265Reader::new(frame_buffer(frame));
            while let Ok(Some(nal)) = reader.next_nal() {
                if nal.header.nal_unit_type == crate::video::h265::reader::NalUnitType::FdNut {
                    continue;
                }
                samples.push(trim_bytes_to_range(nal.full, nal.header_range.start..nal.payload_range.end));
            }
        }
        _ => {
            if !frame.is_empty() {
                samples.push(frame_buffer(frame));
            }
        }
    }
    let mut packets = Vec::new();
    let count = samples.len();
    for (n, sample) in samples.into_iter().enumerate() {
        let sample = sample.freeze();
        let payloads = match payloader {
            VideoPayloader::H264(p) => p.payload(1200 - 12, &sample),
            VideoPayloader::H265(p) => p.payload(1200 - 12, &sample),
            VideoPayloader::Av1(p) => p.payload(1200 - 12, &sample),
            VideoPayloader::Vp8(p) => p.payload(1200 - 12, &sample),
            VideoPayloader::Vp9(p) => p.payload(1200 - 12, &sample),
        };
        let Ok(payloads) = payloads else { continue };
        let len = payloads.len();
        for (i, payload) in payloads.into_iter().enumerate() {
            packets.push(Packet {
                header: Header {
                    version: 2,
                    marker: n + 1 == count && i + 1 == len,
                    timestamp,
                    payload_type,
                    ssrc,
                    ..Default::default()
                },
                payload,
            });
        }
    }
    packets
}

/// A dialog on a slot.
struct Assigned {
    id: String,
    /// "dialog" or "window" (another window of the application: its
    /// viewer's window can be resized).
    kind: &'static str,
    title: String,
    size: Arc<Mutex<Option<(u32, u32)>>>,
    pump: tokio::task::JoinHandle<()>,
    _membership: crate::media_hub::Membership,
}

impl Drop for Assigned {
    fn drop(&mut self) {
        self.pump.abort();
        crate::apps::forget_session_window(&self.id);
    }
}

/// Where a slot's key frame requests go (its current dialog's pipeline).
type SlotCommands = Arc<Mutex<Option<mpsc::Sender<PipelineCommand>>>>;

/// A slot's RTP numbering, which goes on from one dialog to the next: the
/// viewer's SRTP takes packets numbered again as replays and drops them
/// ("duplicated"), so a dialog opened again on the slot stayed blank.
struct SlotClock {
    seq: u16,
    started: Instant,
}

/// Sends a slot's frames on its track.
async fn pump(
    mut events: mpsc::Receiver<MediaEvent>,
    track: Arc<TrackLocalStaticRTP>,
    ssrc: u32,
    stream: SlotStream,
    size: Arc<Mutex<Option<(u32, u32)>>>,
    clock: Arc<Mutex<SlotClock>>,
    wake: Arc<tokio::sync::Notify>,
) {
    let mut payloader = new_payloader(&stream.codec);
    while let Some(event) = events.recv().await {
        match event {
            MediaEvent::EncoderStarted { size: s, .. } => {
                *size.lock().unwrap() = s;
                // Its viewer opens the dialog's window now, not at the next look.
                wake.notify_one();
            }
            MediaEvent::VideoFrame(frame) => {
                let packets = {
                    let mut clock = clock.lock().unwrap();
                    let timestamp = (clock.started.elapsed().as_nanos() * 90_000 / 1_000_000_000) as u32;
                    let mut packets = frame_packets(&mut payloader, frame.data, timestamp, stream.payload_type, ssrc);
                    for packet in &mut packets {
                        packet.header.sequence_number = clock.seq;
                        clock.seq = clock.seq.wrapping_add(1);
                    }
                    packets
                };
                for packet in packets {
                    let _ = track.write_rtp_with_extensions(packet, &[]).await;
                }
            }
            _ => {}
        }
    }
}

fn rand_u16() -> u16 {
    (uuid::Uuid::new_v4().as_u128() & 0xFFFF) as u16
}

/// A slot track's key frame requests (the viewer's PLI) to its dialog.
async fn slot_rtcp(track: Arc<TrackLocalStaticRTP>, commands: SlotCommands) {
    let mut last: Option<Instant> = None;
    loop {
        match track.poll().await {
            Some(TrackLocalEvent::OnRtcpPacket(packets)) => {
                let wants_key = packets.iter().any(|p| {
                    let any = p.as_any();
                    any.is::<rtc::rtcp::payload_feedbacks::picture_loss_indication::PictureLossIndication>()
                        || any.is::<rtc::rtcp::payload_feedbacks::full_intra_request::FullIntraRequest>()
                });
                if wants_key && last.is_none_or(|at| at.elapsed() >= Duration::from_millis(500)) {
                    last = Some(Instant::now());
                    if let Some(tx) = commands.lock().unwrap().as_ref() {
                        let _ = tx.try_send(PipelineCommand::RequestKeyframe);
                    }
                }
            }
            Some(_) => {}
            None => tokio::time::sleep(Duration::from_millis(250)).await,
        }
    }
}

/// Follows window `main` for its viewer: its title and fullscreen, and its
/// dialogs on the slots. Ends when the window is gone (`closed` sent).
pub fn spawn(
    main: String,
    channel: Arc<dyn DataChannel>,
    slots: Vec<SlotTrack>,
    stream: Option<SlotStream>,
) -> Vec<tokio::task::JoinHandle<()>> {
    let mut tasks = Vec::new();
    let commands: Vec<SlotCommands> = slots.iter().map(|_| Arc::new(Mutex::new(None))).collect();
    let clocks: Vec<Arc<Mutex<SlotClock>>> = slots
        .iter()
        .map(|_| Arc::new(Mutex::new(SlotClock { seq: rand_u16(), started: Instant::now() })))
        .collect();
    for (slot, c) in slots.iter().zip(&commands) {
        tasks.push(tokio::spawn(slot_rtcp(slot.track.clone(), c.clone())));
    }
    crate::apps::note_session_window(&main);
    // This session's windows (the main one, those on slots), for the
    // pointer's part of them (`hits`).
    let mine: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(vec![main.clone()]));
    tasks.push(tokio::spawn(hits(mine.clone(), channel.clone())));
    tasks.push(tokio::spawn(async move {
        // The window's input is accepted while this runs (aborted or not).
        struct Forget(String);
        impl Drop for Forget {
            fn drop(&mut self) {
                crate::apps::forget_session_window(&self.0);
            }
        }
        let _forget = Forget(main.clone());
        let mut assigned: Vec<Option<Assigned>> = (0..slots.len()).map(|_| None).collect();
        let mut last: Option<String> = None;
        let mut before: Option<std::collections::HashSet<String>> = None;
        let mut last_sent = Instant::now();
        let wake = Arc::new(tokio::sync::Notify::new());
        // The application's name and icon, told once (its viewer's taskbar
        // button shows them).
        let m = main.clone();
        let mut icon = tokio::task::spawn_blocking(move || crate::apps::icon_for(&m)).await.ok().flatten();
        loop {
            // A dialog shows within 100 ms of opening (a look costs about a
            // millisecond: one walk over the top-level windows).
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_millis(100)) => {}
                _ = wake.notified() => {}
            }
            let w = main.clone();
            let Ok(state) = tokio::task::spawn_blocking(move || crate::apps::window_state(&w)).await else {
                break;
            };
            let Some(state) = state else {
                // Gone: its viewer closes its windows at once (or waits
                // for its application's next window).
                // Its application gone too: no next window to wait for.
                let m = main.clone();
                let mut running = tokio::task::spawn_blocking(move || crate::apps::app_running(&m)).await.unwrap_or(true);
                // Linux: a program whose last window closed may take a
                // moment to exit (Firefox saves its session): still seen
                // running, its viewer would wait for a next window and ask
                // again, which starts it again. It is given 3 s to exit.
                #[cfg(any(target_os = "linux", target_os = "macos"))]
                {
                    let started = std::time::Instant::now();
                    while running && started.elapsed() < Duration::from_secs(3) {
                        tokio::time::sleep(Duration::from_millis(200)).await;
                        let m = main.clone();
                        running = tokio::task::spawn_blocking(move || crate::apps::app_running(&m)).await.unwrap_or(true);
                    }
                }
                crate::apps::window_closed(&main);
                if matches!(channel.ready_state().await, Ok(RTCDataChannelState::Open)) {
                    let message = serde_json::json!({ "type": "window_state", "closed": true, "running": running }).to_string();
                    let _ = channel.send_text(&message).await;
                }
                break;
            };

            // The application's windows open before the session are not
            // its to show (another of the person's Notepads).
            let before = before.get_or_insert_with(|| {
                state.others.iter().filter(|o| o.owner.is_none()).map(|o| o.info.id.clone()).collect::<std::collections::HashSet<_>>()
            });
            let wanted: Vec<&crate::apps::OtherWindow> = state
                .others
                .iter()
                .filter(|o| match &o.owner {
                    None => !before.contains(&o.info.id),
                    Some(owner) => !before.contains(owner),
                })
                .collect();

            // Windows gone free their slots; new ones take free slots.
            for (n, a) in assigned.iter_mut().enumerate() {
                if a.as_ref().is_some_and(|a| !wanted.iter().any(|p| p.info.id == a.id)) {
                    info!("Window {} of {} closed: slot {} free", a.as_ref().unwrap().id, main, n);
                    *commands[n].lock().unwrap() = None;
                    *a = None;
                }
            }
            for a in assigned.iter_mut().flatten() {
                if let Some(p) = wanted.iter().find(|p| p.info.id == a.id) {
                    a.title = p.info.title.clone();
                }
            }
            if let Some(stream) = &stream {
                for other in &wanted {
                    let popup = &other.info;
                    if assigned.iter().flatten().any(|a| a.id == popup.id) {
                        continue;
                    }
                    let Some(n) = assigned.iter().position(|a| a.is_none()) else {
                        warn!("Window {} of {}: no free slot", popup.id, main);
                        break;
                    };
                    let kind = if other.owner.is_some() { "dialog" } else { "window" };
                    let codec = stream.config.codec;
                    let joined = crate::media_hub::join(&popup.id, stream.config.clone(), |running| running.codec == codec && !running.yuv444);
                    let size = Arc::new(Mutex::new(None));
                    let _ = joined.commands.try_send(PipelineCommand::RequestKeyframe);
                    *commands[n].lock().unwrap() = Some(joined.commands.clone());
                    crate::apps::note_session_window(&popup.id);
                    info!("{} {} \"{}\" of {}: on slot {}", kind, popup.id, popup.title, main, n);
                    assigned[n] = Some(Assigned {
                        id: popup.id.clone(),
                        kind,
                        title: popup.title.clone(),
                        size: size.clone(),
                        pump: tokio::spawn(pump(joined.events, slots[n].track.clone(), slots[n].ssrc, stream.clone(), size, clocks[n].clone(), wake.clone())),
                        _membership: joined.membership,
                    });
                }
            }

            *mine.lock().unwrap() = std::iter::once(main.clone()).chain(assigned.iter().flatten().map(|a| a.id.clone())).collect();

            let slot_list: Vec<serde_json::Value> = assigned
                .iter()
                .enumerate()
                .filter_map(|(n, a)| {
                    let a = a.as_ref()?;
                    let (width, height) = (*a.size.lock().unwrap())?;
                    Some(serde_json::json!({"slot": n, "id": a.id, "kind": a.kind, "title": a.title, "width": width, "height": height}))
                })
                .collect();
            let message = window_state_message(&main, &state, slot_list);
            if let Some((name, data)) = icon.as_ref() {
                if matches!(channel.ready_state().await, Ok(RTCDataChannelState::Open)) {
                    let told = serde_json::json!({ "type": "window_icon", "id": main, "name": name, "icon": data }).to_string();
                    if channel.send_text(&told).await.is_ok() {
                        icon = None;
                    }
                }
            }
            if last.as_deref() == Some(message.as_str()) && last_sent.elapsed() < Duration::from_secs(5) {
                continue;
            }
            if matches!(channel.ready_state().await, Ok(RTCDataChannelState::Open)) && channel.send_text(&message).await.is_ok() {
                last = Some(message);
                last_sent = Instant::now();
            }
        }
    }));
    tasks
}

/// The part of a window of the session under the host's pointer (its title
/// bar, a button of it, a border, or its inside), told to the viewer when
/// it changes (`{"type":"window_hit","id":...,"hit":...}`). The viewer's
/// windows have no frame of their own: pressed on the title bar, the
/// viewer's window is moved there, by its buttons minimised, maximised or
/// closed there.
async fn hits(mine: Arc<Mutex<Vec<String>>>, channel: Arc<dyn DataChannel>) {
    let mut last: Option<(String, &'static str)> = None;
    let mut moving_told: Option<String> = None;
    loop {
        tokio::time::sleep(Duration::from_millis(30)).await;
        let ids = mine.lock().unwrap().clone();
        let Ok((found, moving)) =
            tokio::task::spawn_blocking(move || (crate::apps::hit_under_pointer(), crate::apps::moving_window(&ids))).await
        else {
            log::warn!("Window hits: the look failed; no more hits for this session");
            break;
        };
        // The application moves its window itself (its own title bar,
        // pressed in its inside): the viewer's window is moved instead
        // ("moving": it lets go of the button there).
        if moving != moving_told {
            if let Some(id) = &moving {
                if matches!(channel.ready_state().await, Ok(RTCDataChannelState::Open)) {
                    let message = serde_json::json!({ "type": "window_hit", "id": id, "hit": "moving" }).to_string();
                    if channel.send_text(&message).await.is_ok() {
                        log::info!("Window {id}: moved by its application: its viewer moves its own");
                    }
                }
            }
            moving_told = moving;
        }
        let found = found.filter(|(id, _)| mine.lock().unwrap().contains(id));
        // Over something else (another window, an application's own
        // see-through window over its content): the window last told of is
        // "client" again, or a press there would still move it.
        let Some((id, hit)) = found.or_else(|| last.as_ref().filter(|(_, h)| *h != "client").map(|(i, _)| (i.clone(), "client")))
        else {
            continue;
        };
        if last.as_ref().is_some_and(|(i, h)| *i == id && *h == hit) {
            continue;
        }
        if !matches!(channel.ready_state().await, Ok(RTCDataChannelState::Open)) {
            continue;
        }
        let message = serde_json::json!({ "type": "window_hit", "id": id, "hit": hit }).to_string();
        if channel.send_text(&message).await.is_ok() {
            last = Some((id, hit));
        }
    }
}

/// What the viewer is told of its window (`window_state`): its title, its
/// state on the host (fullscreen, maximised, minimised: the viewer's window
/// follows), the monitor it covers and its dialogs' tracks.
fn window_state_message(main: &str, state: &crate::apps::WindowState, slots: Vec<serde_json::Value>) -> String {
    serde_json::json!({
        "type": "window_state",
        "id": main,
        "title": state.title,
        "fullscreen": state.fullscreen,
        "maximized": state.maximized,
        "minimized": state.minimized,
        "monitor": state.monitor.as_ref().map(|(id, w, h)| serde_json::json!({ "id": id, "width": w, "height": h })),
        "slots": slots,
    })
    .to_string()
}

#[cfg(test)]
mod window_state_tests {
    use super::*;

    fn state() -> crate::apps::WindowState {
        crate::apps::WindowState {
            title: "notes.txt".into(),
            fullscreen: false,
            maximized: false,
            minimized: false,
            monitor: None,
            others: Vec::new(),
        }
    }

    fn told(state: &crate::apps::WindowState) -> serde_json::Value {
        serde_json::from_str(&window_state_message("window:7", state, Vec::new())).unwrap()
    }

    #[test]
    fn the_viewer_is_told_every_state() {
        let m = told(&state());
        assert_eq!(m["type"], "window_state");
        assert_eq!(m["id"], "window:7");
        assert_eq!(m["title"], "notes.txt");
        // Each state is always there (the viewer follows a change of it).
        for key in ["fullscreen", "maximized", "minimized"] {
            assert_eq!(m[key], false, "{key}");
        }
        assert!(m["monitor"].is_null());
        assert_eq!(m["slots"], serde_json::json!([]));
    }

    #[test]
    fn a_window_minimised_on_the_host_is_told_minimised() {
        let mut s = state();
        s.minimized = true;
        let m = told(&s);
        assert_eq!(m["minimized"], true);
        assert_eq!(m["maximized"], false, "minimised is not maximised");
        // Both (minimised from maximised): both told, the viewer restores
        // to maximised.
        s.maximized = true;
        let m = told(&s);
        assert_eq!((m["minimized"].clone(), m["maximized"].clone()), (true.into(), true.into()));
    }

    #[test]
    fn a_locked_screen_names_the_monitor_to_open() {
        let mut s = state();
        s.fullscreen = true;
        s.monitor = Some(("screen:0".into(), 1920, 1080));
        let m = told(&s);
        assert_eq!(m["fullscreen"], true);
        assert_eq!(m["monitor"], serde_json::json!({ "id": "screen:0", "width": 1920, "height": 1080 }));
    }

    #[test]
    fn the_dialogs_tracks_are_passed_on() {
        let slots = vec![serde_json::json!({ "slot": 0, "id": "window:9", "kind": "dialog", "title": "Print", "width": 776, "height": 652 })];
        let m: serde_json::Value = serde_json::from_str(&window_state_message("window:7", &state(), slots)).unwrap();
        assert_eq!(m["slots"][0]["id"], "window:9");
        assert_eq!(m["slots"][0]["width"], 776);
    }
}
