//! Test builds only (`--features test-loss`): sound packets lost on the way
//! out, to see what a viewer does about them.
//!
//! `LUNARIS_TEST_AUDIO_LOSS=<percent>` drops that share of the outgoing Opus
//! RTP packets at the wire-most slot: after the NACK responder has kept its
//! copy, so a viewer that asks gets the packet again (and that one can be
//! lost too, as on a real path).

use std::collections::VecDeque;
use std::time::Instant;

use rtc::interceptor::{Interceptor, Packet, StreamInfo, TaggedPacket};
use rtc::sansio::Protocol;
use rtc::shared::error::Error;

pub struct AudioLossInterceptor {
    percent: u32,
    payload_type: u8,
    random: u32,
    seen: u64,
    dropped: u64,
    read_queue: VecDeque<TaggedPacket>,
    write_queue: VecDeque<TaggedPacket>,
}

impl AudioLossInterceptor {
    /// The loss asked for in the environment, if any.
    pub fn from_env(payload_type: u8) -> Option<Self> {
        let percent: u32 = std::env::var("LUNARIS_TEST_AUDIO_LOSS").ok()?.trim().parse().ok()?;
        (1..=90).contains(&percent).then(|| {
            log::warn!("TEST BUILD: {percent}% of the outgoing sound packets are dropped (LUNARIS_TEST_AUDIO_LOSS)");
            Self { percent, payload_type, random: 0x2545_f491, seen: 0, dropped: 0, read_queue: VecDeque::new(), write_queue: VecDeque::new() }
        })
    }
}

impl Protocol<TaggedPacket, TaggedPacket, ()> for AudioLossInterceptor {
    type Rout = TaggedPacket;
    type Wout = TaggedPacket;
    type Eout = ();
    type Error = Error;
    type Time = Instant;

    fn handle_read(&mut self, msg: TaggedPacket) -> Result<(), Self::Error> {
        self.read_queue.push_back(msg);
        Ok(())
    }

    fn poll_read(&mut self) -> Option<Self::Rout> {
        self.read_queue.pop_front()
    }

    fn handle_write(&mut self, msg: TaggedPacket) -> Result<(), Self::Error> {
        if let Packet::Rtp(rtp) = &msg.message.packet {
            if rtp.header.payload_type == self.payload_type {
                self.seen += 1;
                self.random = self.random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                if (self.random >> 8) % 100 < self.percent {
                    self.dropped += 1;
                    if self.dropped % 100 == 0 {
                        log::info!("TEST BUILD: {} of {} sound packets dropped", self.dropped, self.seen);
                    }
                    return Ok(());
                }
            }
        }
        self.write_queue.push_back(msg);
        Ok(())
    }

    fn poll_write(&mut self) -> Option<Self::Wout> {
        self.write_queue.pop_front()
    }
}

impl Interceptor for AudioLossInterceptor {
    fn bind_local_stream(&mut self, _info: &StreamInfo) {}
    fn unbind_local_stream(&mut self, _info: &StreamInfo) {}
    fn bind_remote_stream(&mut self, _info: &StreamInfo) {}
    fn unbind_remote_stream(&mut self, _info: &StreamInfo) {}
}
