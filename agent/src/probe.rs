//! The connection check of the web page (`SignalingMessage::IncomingProbe`,
//! web/src/connectionCheck.ts): a WebRTC connection set up as a file
//! session's (files::peer), with one unordered channel without
//! retransmissions, `probe`, whose messages are sent back as they came. The
//! page sees which way the connection went (local network, direct, relay),
//! how long the round trip takes and what is lost.
//!
//! Nothing is shown, read or changed on this computer, so the person here is
//! not asked about it. Messages are echoed only while they are small, at
//! most `MAX_ECHOES` of them, and the connection is closed after
//! `LIFETIME` whatever the page does.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc;
use tracing::info;
use webrtc::data_channel::{DataChannelEvent, RTCDataChannelInit};
use webrtc::peer_connection::PeerConnection;

/// The longest a check stays open.
const LIFETIME: Duration = Duration::from_secs(30);
/// Pings answered per check (the page sends a few dozen).
const MAX_ECHOES: usize = 500;
/// The largest ping answered, in bytes.
const MAX_PING: usize = 1200;

/// Opens the check's connection to `client_id`; returns it with the offer
/// to send. It closes itself after [`LIFETIME`].
pub async fn start(
    client_id: String,
    agent_tx: mpsc::UnboundedSender<common::AgentMessage>,
    servers: Option<Vec<common::RtcIceServer>>,
) -> anyhow::Result<(Arc<dyn PeerConnection>, String)> {
    let pc = crate::files::peer(&client_id, &agent_tx, servers).await?;
    let channel = pc
        .create_data_channel(
            "probe",
            Some(RTCDataChannelInit { ordered: false, max_retransmits: Some(0), ..Default::default() }),
        )
        .await?;
    let echo = channel.clone();
    let closing = pc.clone();
    tokio::spawn(async move {
        let echoing = async {
            let mut echoed = 0usize;
            while let Some(event) = echo.poll().await {
                let DataChannelEvent::OnMessage(msg) = event else { continue };
                if msg.data.len() > MAX_PING || echoed >= MAX_ECHOES {
                    continue;
                }
                echoed += 1;
                let sent = if msg.is_string {
                    match std::str::from_utf8(&msg.data) {
                        Ok(text) => echo.send_text(text).await,
                        Err(_) => continue,
                    }
                } else {
                    echo.send(msg.data).await
                };
                if sent.is_err() {
                    break;
                }
            }
        };
        let _ = tokio::time::timeout(LIFETIME, echoing).await;
        let _ = closing.close().await;
    });
    info!("Connection check of {} started", client_id);
    crate::files::offer(pc).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use webrtc::data_channel::{DataChannel, RTCDataChannelMessage};
    use webrtc::peer_connection::{
        PeerConnectionBuilder, PeerConnectionEventHandler, RTCConfigurationBuilder, RTCIceCandidateInit,
        RTCPeerConnectionIceEvent, RTCSessionDescription, SettingEngineBuilder,
    };

    struct PageEvents {
        ice: mpsc::UnboundedSender<RTCIceCandidateInit>,
        ready: mpsc::UnboundedSender<Arc<dyn DataChannel>>,
    }

    #[async_trait::async_trait]
    impl PeerConnectionEventHandler for PageEvents {
        async fn on_ice_candidate(&self, event: RTCPeerConnectionIceEvent) {
            if let Ok(c) = event.candidate.to_json() {
                let _ = self.ice.send(c);
            }
        }
        async fn on_data_channel(&self, data_channel: Arc<dyn DataChannel>) {
            let _ = self.ready.send(data_channel);
        }
    }

    /// The web page's end, over loopback: what comes back is what was sent,
    /// and a ping over the size limit gets no answer.
    #[tokio::test]
    async fn pings_come_back_as_they_were_sent() {
        let (agent_tx, mut agent_rx) = mpsc::unbounded_channel::<common::AgentMessage>();
        let (agent_pc, offer) = start("page".into(), agent_tx, Some(Vec::new())).await.unwrap();
        assert!(offer.contains("webrtc-datachannel"));
        let (ice_tx, mut ice_rx) = mpsc::unbounded_channel();
        let (ready_tx, mut ready_rx) = mpsc::unbounded_channel();
        let settings = SettingEngineBuilder::new()
            .with_include_loopback_candidate(true)
            .with_network_types(vec![rtc::ice::network_type::NetworkType::Udp4])
            .build();
        let pc: Arc<dyn PeerConnection> = Arc::new(
            PeerConnectionBuilder::new()
                .with_setting_engine(settings)
                .with_configuration(RTCConfigurationBuilder::default().with_ice_servers(Vec::new()).build())
                .with_handler(Arc::new(PageEvents { ice: ice_tx, ready: ready_tx }))
                .with_udp_addrs(vec!["127.0.0.1:0"])
                .build()
                .await
                .unwrap(),
        );
        pc.set_remote_description(RTCSessionDescription::offer(offer).unwrap()).await.unwrap();
        let answer = pc.create_answer(None).await.unwrap();
        pc.set_local_description(answer.clone()).await.unwrap();
        agent_pc.set_remote_description(RTCSessionDescription::answer(answer.sdp).unwrap()).await.unwrap();
        let (to_page, to_agent) = (pc.clone(), agent_pc.clone());
        tokio::spawn(async move {
            while let Some(common::AgentMessage::Signaling(sig)) = agent_rx.recv().await {
                if let common::SignalingMessage::IceCandidate { candidate: c, .. } = sig {
                    let _ = to_page
                        .add_ice_candidate(RTCIceCandidateInit {
                            candidate: c.candidate,
                            sdp_mid: c.sdp_mid,
                            sdp_mline_index: c.sdp_mline_index,
                            username_fragment: c.username_fragment,
                            ..Default::default()
                        })
                        .await;
                }
            }
        });
        tokio::spawn(async move {
            while let Some(candidate) = ice_rx.recv().await {
                let _ = to_agent.add_ice_candidate(candidate).await;
            }
        });
        let channel = tokio::time::timeout(Duration::from_secs(30), ready_rx.recv()).await.expect("the channel opens").unwrap();
        let (tx, mut messages) = mpsc::unbounded_channel::<RTCDataChannelMessage>();
        let reader = channel.clone();
        tokio::spawn(async move {
            while let Some(event) = reader.poll().await {
                if let DataChannelEvent::OnMessage(msg) = event {
                    if tx.send(msg).is_err() {
                        break;
                    }
                }
            }
        });
        // Unordered and without retransmission: a ping may be lost on a real
        // network, never over loopback.
        async fn next(messages: &mut mpsc::UnboundedReceiver<RTCDataChannelMessage>) -> RTCDataChannelMessage {
            tokio::time::timeout(Duration::from_secs(10), messages.recv()).await.expect("an echo in time").unwrap()
        }
        channel.send_text("ping 1").await.unwrap();
        let echo = next(&mut messages).await;
        assert!(echo.is_string);
        assert_eq!(&echo.data[..], b"ping 1");
        channel.send(bytes::BytesMut::from(&[0u8, 1, 2, 250][..])).await.unwrap();
        let echo = next(&mut messages).await;
        assert!(!echo.is_string);
        assert_eq!(&echo.data[..], &[0u8, 1, 2, 250]);
        channel.send(bytes::BytesMut::from(&vec![7u8; MAX_PING + 1][..])).await.unwrap();
        channel.send_text("ping 2").await.unwrap();
        assert_eq!(&next(&mut messages).await.data[..], b"ping 2", "the oversized ping got no answer");
        let _ = pc.close().await;
        let _ = agent_pc.close().await;
    }
}
