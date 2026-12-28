//! Bitrate "Auto": the stream uses what the network carries.
//!
//! The agent lowers the bitrate by itself only for a browser, whose WebRTC
//! tells it an estimate (REMB); this program's does not. So the receiving
//! side measures here and asks for another bitrate with the `set_bitrate`
//! message the settings menu uses too, which every agent knows.
//!
//! Two signs say that the path is full: packets wait longer on their way
//! than they did (the agent writes when each left, `abs-send-time`; the two
//! clocks need not agree, only the change counts), or many are lost. Then
//! the bitrate goes under what really arrived, at once; while the path is
//! free and the picture uses what it has, it goes up step by step.

use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::per_session::PerSession;

/// How often the path is judged.
const TICK: Duration = Duration::from_millis(500);
/// Never under this (kbps): text stays readable.
const LEAST: f64 = 1_000.0;
/// Packets wait this much longer than at best: the path is full (ms).
const QUEUE_FULL_MS: f64 = 30.0;
/// Below this it is free.
const QUEUE_FREE_MS: f64 = 12.0;
const LOSS_FULL: f64 = 0.05;
const LOSS_FREE: f64 = 0.02;
/// The next step down waits until the last one can be seen in the queue.
const AFTER_DOWN: Duration = Duration::from_millis(1_000);
/// And the way up starts again after this.
const HOLD: Duration = Duration::from_secs(3);
/// The best delay counts for this long (a path can change, clocks drift).
const BEST_FOR: Duration = Duration::from_secs(30);
/// Steps down in a row that did not shorten the wait: it is not a queue of
/// ours, the path is longer than before.
const NOT_OURS: u32 = 4;

/// The number the SDP gives the `abs-send-time` header extension (0: none).
static SEND_TIME_ID: PerSession<AtomicU8> = PerSession::new(|| AtomicU8::new(0));
/// The size of the picture (width << 16 | height), 0 until it is known.
static SIZE: PerSession<AtomicU32> = PerSession::new(|| AtomicU32::new(0));

/// The session's size, frame rate and kind of "Auto"; None on a fixed bitrate.
static ASKED: PerSession<Mutex<Option<(u32, u32, u32, u32)>>> = PerSession::new(|| Mutex::new(None));

/// A session begins, asked for with `bitrate` (or a kind of "Auto"). Gives the
/// bitrate to ask for.
pub fn begin(width: u32, height: u32, fps: u32, bitrate: u32) -> u32 {
    SIZE.store(0, Ordering::Relaxed);
    SEND_TIME_ID.store(0, Ordering::Relaxed);
    *ASKED.lock().unwrap_or_else(|e| e.into_inner()) = is_auto(bitrate).then_some((width, height, fps, bitrate));
    if is_auto(bitrate) { start(width, height, fps, bitrate) } else { bitrate }
}

/// What follows the network for this session's stream, on "Auto" only.
pub fn of_session() -> Option<Auto> {
    let (width, height, fps, kind) = (*ASKED.lock().unwrap_or_else(|e| e.into_inner()))?;
    Some(Auto::new(width, height, fps, kind, Instant::now()))
}

/// The remote computer's offer: which header extension says when a packet left.
pub fn read_offer(sdp: &str) {
    let id = sdp
        .lines()
        .filter_map(|l| l.trim().strip_prefix("a=extmap:"))
        .find(|l| l.contains("abs-send-time"))
        .and_then(|l| l.split([' ', '/']).next()?.parse().ok())
        .unwrap_or(0);
    SEND_TIME_ID.store(id, Ordering::Relaxed);
}

pub fn send_time_id() -> u8 {
    SEND_TIME_ID.load(Ordering::Relaxed)
}

pub fn set_size(width: u32, height: u32) {
    if (1..=0xffff).contains(&width) && (1..=0xffff).contains(&height) {
        SIZE.store(width << 16 | height, Ordering::Relaxed);
    }
}

/// What a sharp picture of this size and rate uses (kbps): 20 Mbps for
/// 1080p at 60 fps, as the quality choices count (StreamOptions.qml).
fn base(width: u32, height: u32, fps: u32) -> f64 {
    let (width, height) = if width > 0 && height > 0 { (width, height) } else { (1920, 1080) };
    20_000.0 * (width as f64 * height as f64) / (1920.0 * 1080.0) * (fps.max(1) as f64 / 60.0).powf(0.6)
}

/// The kinds of "Auto", written where a bitrate is (StreamOptions.qml): how
/// far up it goes. They all give way to the network the same.
const BALANCED: u32 = 0;
const SAVER: u32 = 1;
const SHARPEST: u32 = 2;

pub fn is_auto(bitrate: u32) -> bool {
    matches!(bitrate, BALANCED | SAVER | SHARPEST)
}

/// (where it starts, the most) as shares of `base`.
fn shares(kind: u32) -> (f64, f64) {
    match kind {
        SAVER => (0.25, 0.4),
        SHARPEST => (0.75, 2.0),
        _ => (0.5, 1.0),
    }
}

/// The bitrate a session on "Auto" starts with (kbps).
fn start(width: u32, height: u32, fps: u32, kind: u32) -> u32 {
    (base(width, height, fps) * shares(kind).0).clamp(2_000.0, 30_000.0).round() as u32
}

/// The most it goes up to.
fn most(width: u32, height: u32, fps: u32, kind: u32) -> f64 {
    (base(width, height, fps) * shares(kind).1).clamp(4_000.0, 100_000.0)
}

/// The path of one stream, from its packets.
pub struct Auto {
    asked: (u32, u32, u32, u32),
    target: f64,
    told: f64,
    told_at: Instant,
    down_at: Option<Instant>,
    /// Where the path was last found full (kbps).
    full: Option<f64>,
    downs: u32,
    /// How many times in a row it was full at about the same bitrate.
    same: u32,
    tick_at: Instant,
    bytes: u64,
    arrived: u32,
    missing: u32,
    highest: Option<u16>,
    /// The first packet's clock difference: the others count from it.
    first: Option<u32>,
    least_ms: Option<f64>,
    /// The least delay of each second or so, the oldest first.
    best: std::collections::VecDeque<(Instant, f64)>,
    /// The wait at the last step down, and at the last look (ms).
    last_wait: f64,
    waited: f64,
}

impl Auto {
    pub fn new(width: u32, height: u32, fps: u32, kind: u32, now: Instant) -> Self {
        let target = start(width, height, fps, kind) as f64;
        Auto {
            asked: (width, height, fps, kind),
            target,
            told: target,
            told_at: now,
            down_at: None,
            full: None,
            downs: 0,
            same: 0,
            tick_at: now,
            bytes: 0,
            arrived: 0,
            missing: 0,
            highest: None,
            first: None,
            least_ms: None,
            best: Default::default(),
            last_wait: 0.0,
            waited: 0.0,
        }
    }

    /// A packet came. `sent` is its `abs-send-time` (24 bits, 1/2^18 s) and
    /// `clock` this computer's time (seconds). Gives the bitrate to ask for
    /// when it is to change.
    pub fn packet(&mut self, seq: u16, bytes: usize, sent: Option<u32>, clock: f64, now: Instant) -> Option<u32> {
        self.bytes += bytes as u64;
        let ahead = self.highest.map_or(1, |h| seq.wrapping_sub(h) as i16);
        // One sent again carries the time it first left: it says nothing.
        if ahead > 0 {
            self.arrived += 1;
            self.missing += ahead as u32 - 1;
            self.highest = Some(seq);
            if let Some(sent) = sent {
                let here = (clock * 262_144.0) as u64 as u32;
                let difference = here.wrapping_sub(sent) & 0xff_ffff;
                let first = *self.first.get_or_insert(difference);
                let changed = ((difference.wrapping_sub(first) << 8) as i32) >> 8;
                let ms = changed as f64 / 262.144;
                self.least_ms = Some(self.least_ms.map_or(ms, |l| l.min(ms)));
            }
        }
        let since = now.duration_since(self.tick_at);
        (since >= TICK).then(|| self.judge(since, now)).flatten()
    }

    fn judge(&mut self, since: Duration, now: Instant) -> Option<u32> {
        let rate = self.bytes as f64 * 8.0 / 1000.0 / since.as_secs_f64();
        let loss = self.missing as f64 / (self.missing + self.arrived).max(1) as f64;
        // A few packets lost say nothing about the share.
        let loss = if self.missing < 5 { 0.0 } else { loss };
        let wait = self.wait(now);
        // The last step down works: the queue empties, there is no need of another.
        let emptying = wait < self.waited * 0.95 && loss <= LOSS_FULL;
        self.waited = wait;
        (self.tick_at, self.bytes, self.arrived, self.missing, self.least_ms) = (now, 0, 0, 0, None);

        let size = SIZE.load(Ordering::Relaxed);
        let (width, height) = if size > 0 { (size >> 16, size & 0xffff) } else { (self.asked.0, self.asked.1) };
        let most = most(width, height, self.asked.2, self.asked.3);

        let down_since = self.down_at.map(|at| now.duration_since(at));
        if wait > QUEUE_FULL_MS || loss > LOSS_FULL {
            if !emptying && down_since.is_none_or(|s| s >= AFTER_DOWN) {
                self.downs = if wait > QUEUE_FULL_MS && self.downs > 0 && wait >= self.last_wait * 0.9 { self.downs + 1 } else { 1 };
                self.last_wait = wait;
                if self.downs > NOT_OURS {
                    // The path itself is longer now: this is its best.
                    self.best.clear();
                    self.downs = 0;
                } else {
                    if self.downs == 1 {
                        // (While the queue empties less arrives than fits.)
                        let full = rate.min(self.target).max(LEAST);
                        let same = self.full.is_some_and(|f| (f * 0.8..f * 1.25).contains(&full));
                        self.same = if same { (self.same + 1).min(4) } else { 0 };
                        self.full = Some(full);
                    }
                    // Under what arrived, so that the queue empties.
                    // (A long one shows that this is what the path carries;
                    // else little may arrive because the picture is still.)
                    let share = if wait > 100.0 { 0.15 } else { 0.5 };
                    self.target = (rate * 0.8).min(self.target * 0.95).max(self.target * share).max(LEAST);
                }
                self.down_at = Some(now);
            }
        } else if wait < QUEUE_FREE_MS && loss < LOSS_FREE {
            self.downs = 0;
            // Only a picture that uses its bitrate shows that more fits.
            if down_since.is_none_or(|s| s >= HOLD) && rate >= self.target * 0.6 {
                // Near where it was full it tries more ever more seldom:
                // each try that fails is seen.
                let near = self.full.is_some_and(|f| (f * 0.6..f * 1.1).contains(&self.target));
                self.target *= if near { 1.0 + 0.01 / f64::from(1u32 << self.same) } else { 1.07 };
            }
        }
        self.target = self.target.min(most);
        self.tell(now)
    }

    /// How much longer packets take than at best (ms).
    fn wait(&mut self, now: Instant) -> f64 {
        let Some(least) = self.least_ms else { return 0.0 };
        while self.best.front().is_some_and(|(at, _)| now.duration_since(*at) > BEST_FOR) {
            self.best.pop_front();
        }
        self.best.push_back((now, least));
        least - self.best.iter().map(|(_, ms)| *ms).fold(f64::MAX, f64::min)
    }

    fn tell(&mut self, now: Instant) -> Option<u32> {
        // Few and large steps: some encoders (VAAPI) start again with a key
        // frame for each, which can be seen as a short stop.
        let less = self.target < self.told * 0.95;
        let more = self.target > self.told * 1.3 && now.duration_since(self.told_at) >= Duration::from_secs(3);
        (less || more).then(|| {
            (self.told, self.told_at) = (self.target, now);
            self.target.round() as u32
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A path of `carries` kbps with room for `room` ms in its queue, the
    /// picture using all of the bitrate asked for. Gives the bitrate asked
    /// for and the queue (ms) at the end, and the most and least of the
    /// bitrate over the last half.
    struct Path {
        auto: Auto,
        asked: f64,
        begun: Instant,
        at: f64,
        queue: f64,
        seq: u16,
        part: f64,
    }

    impl Path {
        fn new() -> Self {
            let begun = Instant::now();
            let auto = Auto::new(1920, 1080, 60, SHARPEST, begun);
            Path { asked: auto.target, auto, begun, at: 0.0, queue: 0.0, seq: 65_000, part: 0.0 }
        }

        fn run(&mut self, seconds: f64, carries: f64, room: f64, far: f64, uses: f64) -> (f64, f64) {
            let (mut least, mut top) = (f64::MAX, 0.0f64);
            for _ in 0..(seconds * 100.0) as usize {
                self.at += 0.01;
                let rate = self.asked * uses;
                self.part += rate * 10.0 / 8.0 / 1200.0;
                let packets = self.part as usize;
                self.part -= packets as f64;
                for _ in 0..packets {
                    self.seq = self.seq.wrapping_add(1);
                    if self.queue > room {
                        self.queue -= 1200.0 * 8.0 / carries;
                        continue;
                    }
                    self.queue += 1200.0 * 8.0 / carries;
                    // The other computer's clock is 1000 s off.
                    let sent = (((self.at + 1000.0) * 262_144.0) as u64 & 0xff_ffff) as u32;
                    let clock = self.at + (self.queue + far) / 1000.0;
                    let now = self.begun + Duration::from_secs_f64(clock);
                    if let Some(kbps) = self.auto.packet(self.seq, 1200, Some(sent), clock, now) {
                        self.asked = kbps as f64;
                    }
                }
                self.queue = (self.queue - 10.0).max(0.0);
                (least, top) = (least.min(self.asked), top.max(self.asked));
            }
            (least, top)
        }
    }

    #[test]
    fn a_fast_network_is_used_up_to_the_most() {
        let mut p = Path::new();
        assert_eq!(p.asked, 15_000.0);
        p.run(30.0, 500_000.0, 200.0, 2.0, 1.0);
        assert!(p.asked > 30_000.0 && p.asked <= 40_000.0, "{}", p.asked);
        for (kind, most) in [(SAVER, 8_000.0), (BALANCED, 20_000.0)] {
            let mut p = Path::new();
            p.auto = Auto::new(1920, 1080, 60, kind, p.begun);
            p.asked = p.auto.target;
            p.run(30.0, 500_000.0, 200.0, 2.0, 1.0);
            assert!(p.asked > most * 0.75 && p.asked <= most, "{kind}: {}", p.asked);
        }
    }

    #[test]
    fn a_slow_network_is_not_filled() {
        let mut p = Path::new();
        p.run(10.0, 4_000.0, 1_000.0, 20.0, 1.0);
        let (least, top) = p.run(30.0, 4_000.0, 1_000.0, 20.0, 1.0);
        assert!(least > 2_000.0 && top < 4_800.0, "{least} to {top}");
        assert!(p.queue < 100.0, "{}", p.queue);
    }

    #[test]
    fn it_follows_a_network_that_gets_slower_and_better_again() {
        let mut p = Path::new();
        p.run(20.0, 100_000.0, 200.0, 5.0, 1.0);
        assert!(p.asked > 25_000.0);
        p.run(6.0, 8_000.0, 200.0, 5.0, 1.0);
        assert!(p.asked < 9_000.0 && p.asked > 4_000.0, "{}", p.asked);
        p.run(40.0, 100_000.0, 200.0, 5.0, 1.0);
        assert!(p.asked > 25_000.0, "{}", p.asked);
    }

    #[test]
    fn a_path_that_only_drops_is_seen_by_the_loss() {
        let mut p = Path::new();
        // Room for next to nothing: the delay never says anything.
        p.run(10.0, 5_000.0, 15.0, 5.0, 1.0);
        let (_, top) = p.run(20.0, 5_000.0, 15.0, 5.0, 1.0);
        // One try (a step of 30 %) over it, no more.
        assert!(top < 5_200.0 * 1.3, "{top}");
    }

    #[test]
    fn a_longer_way_is_not_a_full_one() {
        let mut p = Path::new();
        p.run(20.0, 100_000.0, 200.0, 5.0, 1.0);
        p.run(40.0, 100_000.0, 200.0, 80.0, 1.0);
        assert!(p.asked > 15_000.0, "{}", p.asked);
    }

    #[test]
    fn a_still_picture_changes_nothing() {
        let mut p = Path::new();
        assert_eq!(p.run(30.0, 100_000.0, 200.0, 5.0, 0.1), (15_000.0, 15_000.0));
    }

    #[test]
    fn packets_sent_again_are_not_late_ones() {
        let begun = Instant::now();
        let mut auto = Auto::new(1920, 1080, 60, BALANCED, begun);
        for n in 0..2_000u32 {
            let clock = 5.0 + n as f64 / 1000.0;
            let now = begun + Duration::from_millis(n as u64);
            let sent = |clock: f64| Some((clock * 262_144.0) as u64 as u32 & 0xff_ffff);
            // Every tenth comes again, as it left 90 ms ago.
            assert_eq!(auto.packet(n as u16, 100, sent(clock), clock, now), None);
            if n % 10 == 0 && n > 100 {
                assert_eq!(auto.packet((n - 90) as u16, 100, sent(clock - 0.09), clock, now), None);
            }
        }
        assert_eq!(auto.target, 10_000.0);
    }

    #[test]
    fn the_offer_names_the_send_time() {
        read_offer("v=0\r\na=extmap:3/recvonly http://www.webrtc.org/experiments/rtp-hdrext/abs-send-time\r\n");
        assert_eq!(send_time_id(), 3);
        read_offer("v=0\r\na=extmap:2 urn:ietf:params:rtp-hdrext:sdes:mid\r\n");
        assert_eq!(send_time_id(), 0);
    }

    #[test]
    fn the_start_fits_the_picture() {
        assert_eq!((start(1920, 1080, 60, 0), start(0, 0, 60, 0), start(3840, 2160, 60, 0), start(1280, 720, 30, 1)), (10_000, 10_000, 30_000, 2_000));
    }
}
