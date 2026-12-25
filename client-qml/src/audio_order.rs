//! The stream's sound packets, in order.
//!
//! Packets used to be decoded as they arrived: a lost one shortened the sound
//! by its 10 ms (a click, and the playout buffer one packet nearer to running
//! dry), and one that came late or twice was played out of place. Here a gap
//! waits a short time for the missing packet, which the host sends again when
//! asked (the sound track takes NACK as the picture does); what does not come
//! in that time is reported lost, so the decoder fills it (Opus concealment).
//!
//! The wait is paid from the playout buffer (40 ms, audio.rs): the packets
//! behind the gap are held back while it lasts, so it has to stay below what
//! is buffered. Requests go out every 20 ms (bridge.rs), which on a local
//! network brings the packet back in time; over a slow path the gap is
//! concealed, as a lost packet with no retransmission would be.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// How long the packets behind a gap wait for the missing one.
pub const HOLD: Duration = Duration::from_millis(25);
/// More packets missing in a row than this are not concealed one by one (a
/// pause in the stream, or a new one): playing goes on from what arrived.
const CONCEAL_MOST: u16 = 5;
/// A packet this far ahead of the one expected starts the order anew.
const JUMP: u16 = 100;

/// What the decoder is given next.
#[derive(Debug, PartialEq, Eq)]
pub enum Next<P> {
    Packet(P),
    /// One packet that never came: to be concealed.
    Lost,
}

pub struct InOrder<P> {
    /// The sequence number played next.
    expected: Option<u16>,
    /// Packets ahead of a gap, by their distance from `expected`, with when
    /// each arrived.
    held: BTreeMap<u16, (P, Instant)>,
}

impl<P> Default for InOrder<P> {
    fn default() -> Self {
        Self { expected: None, held: BTreeMap::new() }
    }
}

impl<P> InOrder<P> {
    /// A packet arrived: what can be played now.
    pub fn push(&mut self, sequence: u16, packet: P, now: Instant) -> Vec<Next<P>> {
        let Some(expected) = self.expected else {
            self.expected = Some(sequence.wrapping_add(1));
            return vec![Next::Packet(packet)];
        };
        let ahead = sequence.wrapping_sub(expected);
        if ahead >= 0x8000 {
            // Already played or given up: a duplicate, or a retransmission
            // that came too late.
            return Vec::new();
        }
        if ahead >= JUMP {
            self.held.clear();
            self.expected = Some(sequence.wrapping_add(1));
            return vec![Next::Packet(packet)];
        }
        self.held.entry(ahead).or_insert((packet, now));
        let mut out = Vec::new();
        self.take_run(&mut out);
        out
    }

    /// When `expire` has something to give, if a gap is waiting.
    pub fn deadline(&self) -> Option<Instant> {
        self.held.values().next().map(|(_, arrived)| *arrived + HOLD)
    }

    /// The gaps whose wait is over are given up: reported lost, followed by
    /// the packets that waited behind them.
    pub fn expire(&mut self, now: Instant) -> Vec<Next<P>> {
        let mut out = Vec::new();
        while let Some((&ahead, &(_, arrived))) = self.held.iter().next() {
            if arrived + HOLD > now {
                break;
            }
            if ahead <= CONCEAL_MOST {
                out.extend((0..ahead).map(|_| Next::Lost));
            }
            self.skip(ahead);
            self.take_run(&mut out);
        }
        out
    }

    /// `expected` moves on by `count`; what is held moves with it.
    fn skip(&mut self, count: u16) {
        if count == 0 {
            return;
        }
        self.expected = self.expected.map(|e| e.wrapping_add(count));
        self.held = std::mem::take(&mut self.held).into_iter().map(|(ahead, held)| (ahead - count, held)).collect();
    }

    /// The held packets that follow on from `expected` without a gap.
    fn take_run(&mut self, out: &mut Vec<Next<P>>) {
        let mut run = 0;
        while let Some((packet, _)) = self.held.remove(&run) {
            out.push(Next::Packet(packet));
            run += 1;
        }
        self.skip(run);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    #[test]
    fn packets_in_order_pass_straight_through() {
        let t = Instant::now();
        let mut order = InOrder::default();
        for n in 0..5u16 {
            assert_eq!(order.push(65534u16.wrapping_add(n), n, t), vec![Next::Packet(n)]);
            assert_eq!(order.deadline(), None);
        }
    }

    #[test]
    fn a_packet_sent_again_in_time_takes_its_place() {
        let t = Instant::now();
        let mut order = InOrder::default();
        assert_eq!(order.push(10, 'a', t), vec![Next::Packet('a')]);
        // 11 is lost; 12 and 13 wait for it.
        assert_eq!(order.push(12, 'c', ms(t, 20)), vec![]);
        assert_eq!(order.push(13, 'd', ms(t, 30)), vec![]);
        assert_eq!(order.deadline(), Some(ms(t, 20) + HOLD));
        assert_eq!(order.expire(ms(t, 40)), vec![]);
        assert_eq!(order.push(11, 'b', ms(t, 41)), vec![Next::Packet('b'), Next::Packet('c'), Next::Packet('d')]);
        assert_eq!(order.deadline(), None);
        assert_eq!(order.push(14, 'e', ms(t, 50)), vec![Next::Packet('e')]);
    }

    #[test]
    fn a_packet_that_does_not_come_is_reported_lost() {
        let t = Instant::now();
        let mut order = InOrder::default();
        order.push(10, 'a', t);
        assert_eq!(order.push(13, 'd', ms(t, 30)), vec![]);
        assert_eq!(order.expire(ms(t, 30) + HOLD), vec![Next::Lost, Next::Lost, Next::Packet('d')]);
        // The retransmission arrives after all: not played out of place.
        assert_eq!(order.push(11, 'b', ms(t, 70)), vec![]);
        assert_eq!(order.push(14, 'e', ms(t, 70)), vec![Next::Packet('e')]);
    }

    #[test]
    fn each_gap_has_its_own_wait() {
        let t = Instant::now();
        let mut order = InOrder::default();
        order.push(10, 'a', t);
        order.push(12, 'c', ms(t, 20));
        order.push(14, 'e', ms(t, 40));
        // The first gap is given up at 45 ms; 14 arrived at 40 and waits on.
        assert_eq!(order.expire(ms(t, 45)), vec![Next::Lost, Next::Packet('c')]);
        assert_eq!(order.deadline(), Some(ms(t, 40) + HOLD));
        assert_eq!(order.push(13, 'd', ms(t, 50)), vec![Next::Packet('d'), Next::Packet('e')]);
    }

    #[test]
    fn a_long_pause_is_not_concealed_packet_by_packet() {
        let t = Instant::now();
        let mut order = InOrder::default();
        order.push(10, 'a', t);
        assert_eq!(order.push(40, 'b', ms(t, 300)), vec![]);
        assert_eq!(order.expire(ms(t, 300) + HOLD), vec![Next::Packet('b')]);
        // A new stream's numbers: played at once.
        assert_eq!(order.push(9000, 'c', ms(t, 400)), vec![Next::Packet('c')]);
        assert_eq!(order.push(9001, 'd', ms(t, 410)), vec![Next::Packet('d')]);
    }

    #[test]
    fn a_duplicate_is_played_once() {
        let t = Instant::now();
        let mut order = InOrder::default();
        order.push(10, 'a', t);
        assert_eq!(order.push(10, 'a', t), vec![]);
        order.push(12, 'c', t);
        assert_eq!(order.push(12, 'x', t), vec![]);
        assert_eq!(order.push(11, 'b', t), vec![Next::Packet('b'), Next::Packet('c')]);
    }
}
