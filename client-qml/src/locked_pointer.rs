//! Where a locked pointer is drawn: the host's pointer, moved on by the
//! moves sent that its position does not include yet.
//!
//! A locked pointer sends relative moves (input.rs). The pointer drawn here
//! was moved by the window's own moves and never put back where the host's
//! is: the mouse speed, the stream's scale and the host's screen edges made
//! the two drift apart, and a click went elsewhere than the drawn pointer
//! (2026-12-22). With the game mouse it was drawn where the host said, a
//! whole round trip behind the hand. Each move now carries a number; the
//! host says with each position the number of the last move applied before
//! it (`input_seq`, agent/src/bridge.rs MoveAcks). The pointer is drawn at
//! that position plus the moves sent since: on the hand at once, and where
//! the host's pointer is as soon as the host has applied each move. Moves
//! the host says nothing of for several round trips (an agent that does not
//! number them, moves dropped) are left out. As the web's
//! web/src/lockedPointer.ts. Positions in the stream's pixels.

use std::collections::VecDeque;
use std::sync::Mutex;

#[derive(Clone, Copy)]
struct Step {
    seq: u32,
    dx: i32,
    dy: i32,
    at: f64,
}

/// Whether sequence number `a` is at or before `b` (wrapping).
pub fn seq_at_or_before(a: u32, b: u32) -> bool {
    (b.wrapping_sub(a) as i32) >= 0
}

pub struct LockedPointer {
    steps: VecDeque<Step>,
    base: Option<(i32, i32)>,
    acked: Option<u32>,
    /// How long the host takes to say a move was applied (ms, smoothed).
    ack_delay: f64,
    /// Whether the host numbers the moves it applied (an older agent does not).
    host_acks: bool,
    next_seq: u32,
}

impl Default for LockedPointer {
    fn default() -> Self {
        Self::new()
    }
}

impl LockedPointer {
    pub const fn new() -> Self {
        Self { steps: VecDeque::new(), base: None, acked: None, ack_delay: 80.0, host_acks: false, next_seq: 1 }
    }

    /// The number of the next move (never 0: the host takes 0 for a move
    /// without a number).
    pub fn next_seq(&mut self) -> u32 {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.wrapping_add(1).max(1);
        seq
    }

    /// A move was sent.
    pub fn sent(&mut self, seq: u32, dx: i32, dy: i32, at: f64) {
        self.steps.push_back(Step { seq, dx, dy, at });
        if self.steps.len() > 512 {
            self.steps.pop_front();
        }
    }

    /// The host says its pointer is at (x, y), with the moves up to `input_seq` applied.
    pub fn host(&mut self, x: i32, y: i32, input_seq: Option<u32>, at: f64) {
        self.base = Some((x, y));
        let Some(seq) = input_seq else { return };
        self.host_acks = true;
        if self.acked.is_some_and(|acked| !seq_at_or_before(acked, seq)) {
            return; // older news
        }
        self.acked = Some(seq);
        while let Some(step) = self.steps.front().copied() {
            if !seq_at_or_before(step.seq, seq) {
                break;
            }
            self.steps.pop_front();
            if step.seq == seq {
                self.ack_delay = self.ack_delay * 0.8 + (at - step.at).max(0.0) * 0.2;
            }
        }
    }

    /// How long a move may wait for the host's word before it is left out.
    pub fn wait_limit(&self) -> f64 {
        (self.ack_delay * 3.0 + 50.0).clamp(150.0, 1000.0)
    }

    /// Where to draw the pointer in a `width` x `height` stream (no bounds
    /// when not known); None before the host said where its pointer is.
    pub fn position(&mut self, at: f64, size: Option<(u32, u32)>) -> Option<(i32, i32)> {
        let (mut x, mut y) = self.base?;
        if self.host_acks {
            let limit = self.wait_limit();
            self.steps.retain(|step| at - step.at <= limit);
            for step in &self.steps {
                x = x.saturating_add(step.dx);
                y = y.saturating_add(step.dy);
            }
        }
        if let Some((w, h)) = size.filter(|(w, h)| *w > 0 && *h > 0) {
            x = x.clamp(0, w as i32 - 1);
            y = y.clamp(0, h as i32 - 1);
        }
        Some((x, y))
    }

    /// A new session: nothing of the last one holds.
    pub fn reset(&mut self) {
        *self = Self::new();
    }
}

static POINTER: crate::per_session::PerSession<Mutex<LockedPointer>> =
    crate::per_session::PerSession::new(|| Mutex::new(LockedPointer::new()));

fn now_ms() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64() * 1000.0
}

/// Numbers a move about to be sent and keeps it.
pub fn send(dx: i32, dy: i32) -> u32 {
    let mut pointer = POINTER.lock().unwrap_or_else(|e| e.into_inner());
    let seq = pointer.next_seq();
    pointer.sent(seq, dx, dy, now_ms());
    seq
}

/// What the host said of its pointer.
pub fn host(x: i32, y: i32, input_seq: Option<u32>) {
    POINTER.lock().unwrap_or_else(|e| e.into_inner()).host(x, y, input_seq, now_ms());
}

/// Where the locked pointer is drawn.
pub fn position(size: Option<(u32, u32)>) -> Option<(i32, i32)> {
    POINTER.lock().unwrap_or_else(|e| e.into_inner()).position(now_ms(), size)
}

/// A new session.
pub fn reset() {
    POINTER.lock().unwrap_or_else(|e| e.into_inner()).reset();
}

#[cfg(test)]
mod tests {
    use super::*;

    const HD: Option<(u32, u32)> = Some((1920, 1080));

    #[test]
    fn sequence_numbers_compare_across_the_wrap() {
        assert!(seq_at_or_before(5, 5));
        assert!(seq_at_or_before(4, 5));
        assert!(!seq_at_or_before(6, 5));
        assert!(seq_at_or_before(u32::MAX, 1));
        assert!(!seq_at_or_before(1, u32::MAX));
    }

    #[test]
    fn numbers_are_never_zero() {
        let mut p = LockedPointer::new();
        p.next_seq = u32::MAX;
        assert_eq!(p.next_seq(), u32::MAX);
        assert_eq!(p.next_seq(), 1);
    }

    #[test]
    fn nothing_is_drawn_before_the_host_says_where_its_pointer_is() {
        let mut p = LockedPointer::new();
        p.sent(1, 10, 0, 0.0);
        assert_eq!(p.position(0.0, HD), None);
    }

    #[test]
    fn moves_are_drawn_at_once_and_not_twice_once_applied() {
        let mut p = LockedPointer::new();
        p.host(100, 100, Some(0), 0.0);
        p.sent(1, 10, 5, 1.0);
        p.sent(2, 10, 5, 5.0);
        assert_eq!(p.position(6.0, HD), Some((120, 110)));
        p.host(112, 106, Some(1), 40.0);
        assert_eq!(p.position(41.0, HD), Some((122, 111)));
        p.host(124, 112, Some(2), 44.0);
        assert_eq!(p.position(45.0, HD), Some((124, 112)));
    }

    #[test]
    fn the_host_holding_its_pointer_at_an_edge_wins() {
        let mut p = LockedPointer::new();
        p.host(1910, 500, Some(0), 0.0);
        p.sent(1, 50, 0, 1.0);
        assert_eq!(p.position(2.0, HD), Some((1919, 500)));
        p.host(1919, 500, Some(1), 30.0);
        assert_eq!(p.position(31.0, HD), Some((1919, 500)));
    }

    #[test]
    fn older_news_does_not_bring_applied_moves_back() {
        let mut p = LockedPointer::new();
        p.host(0, 0, Some(0), 0.0);
        p.sent(1, 10, 0, 1.0);
        p.sent(2, 10, 0, 2.0);
        p.host(20, 0, Some(2), 30.0);
        p.host(10, 0, Some(1), 31.0);
        assert_eq!(p.position(32.0, HD), Some((10, 0)));
    }

    #[test]
    fn a_host_that_numbers_no_move_is_drawn_where_it_says() {
        let mut p = LockedPointer::new();
        p.host(300, 300, None, 0.0);
        p.sent(1, 40, 0, 1.0);
        assert_eq!(p.position(2.0, HD), Some((300, 300)));
    }

    #[test]
    fn moves_never_applied_are_left_out_after_a_few_round_trips() {
        let mut p = LockedPointer::new();
        p.host(300, 300, Some(0), 0.0);
        p.sent(1, 40, 0, 10.0);
        assert_eq!(p.position(20.0, HD), Some((340, 300)));
        let later = 10.0 + p.wait_limit() + 1.0;
        assert_eq!(p.position(later, HD), Some((300, 300)));
    }

    #[test]
    fn the_wait_follows_how_long_the_host_takes() {
        let mut p = LockedPointer::new();
        p.host(0, 0, Some(0), 0.0);
        for i in 1..=40u32 {
            p.sent(i, 1, 0, i as f64 * 10.0);
            p.host(i as i32, 0, Some(i), i as f64 * 10.0 + 200.0);
        }
        assert!(p.wait_limit() > 500.0, "{}", p.wait_limit());
    }
}
