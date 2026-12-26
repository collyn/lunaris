//! webrtc-rs itself relays through the bridge: a peer allowed relay
//! candidates only, whose relay gets no answer over UDP but takes TURN over a
//! stream, opens a data channel to a peer and exchanges messages with it.
//!
//! This is the case of a viewer on a network without UDP to the relay, and it
//! checks what the unit tests cannot: that webrtc-rs uses a TURN server on
//! 127.0.0.1 from sockets bound to the computer's network addresses.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UdpSocket;
use tokio::sync::mpsc;
use webrtc::data_channel::{DataChannel, DataChannelEvent};
use webrtc::peer_connection::{
    PeerConnection, PeerConnectionBuilder, PeerConnectionEventHandler, RTCConfigurationBuilder, RTCIceCandidateInit,
    RTCIceServer, RTCIceTransportPolicy, RTCPeerConnectionIceEvent, RTCSessionDescription,
};

/// The TURN server the Lunaris server embeds, on UDP; user "u", password "p".
async fn turn_server() -> (SocketAddr, turn::server::Server) {
    use turn::auth::{generate_auth_key, AuthHandler};
    use turn::relay::relay_static::RelayAddressGeneratorStatic;
    use turn::server::config::{ConnConfig, ServerConfig};
    struct Auth;
    impl AuthHandler for Auth {
        fn auth_handle(&self, username: &str, realm: &str, _: SocketAddr) -> Result<Vec<u8>, turn::Error> {
            Ok(generate_auth_key(username, realm, "p"))
        }
    }
    let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let addr = socket.local_addr().unwrap();
    let server = turn::server::Server::new(ServerConfig {
        conn_configs: vec![ConnConfig {
            conn: Arc::new(socket),
            relay_addr_generator: Box::new(RelayAddressGeneratorStatic {
                relay_address: "127.0.0.1".parse().unwrap(),
                address: "127.0.0.1".into(),
                net: Arc::new(webrtc_util::vnet::net::Net::new(None)),
            }),
        }],
        realm: "test".into(),
        auth_handler: Arc::new(Auth),
        channel_bind_timeout: Duration::from_secs(0),
        alloc_close_notify: None,
    })
    .await
    .unwrap();
    (addr, server)
}

/// TURN over TCP in front of the UDP server, one UDP socket per connection
/// (as the Lunadesk relay's stream listener behaves). Returns its port.
async fn tcp_front(turn: SocketAddr) -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            tokio::spawn(async move {
                let udp = UdpSocket::bind("127.0.0.1:0").await.unwrap();
                udp.connect(turn).await.unwrap();
                let (mut reader, mut writer) = tcp.into_split();
                let up = async {
                    let mut buf = Vec::new();
                    let mut chunk = [0u8; 4096];
                    loop {
                        while let Ok(Some(len)) = turn_stream::frame_len(&buf) {
                            udp.send(turn_stream::unpadded(&buf[..len])).await.unwrap();
                            buf.drain(..len);
                        }
                        match reader.read(&mut chunk).await {
                            Ok(0) | Err(_) => return,
                            Ok(n) => buf.extend_from_slice(&chunk[..n]),
                        }
                    }
                };
                let down = async {
                    let mut datagram = [0u8; 2048];
                    while let Ok(n) = udp.recv(&mut datagram).await {
                        let mut out = Vec::new();
                        turn_stream::put_on_stream(&datagram[..n], &mut out);
                        if writer.write_all(&out).await.is_err() {
                            return;
                        }
                    }
                };
                tokio::select! { _ = up => {}, _ = down => {} }
            });
        }
    });
    port
}

struct Events {
    ice: mpsc::UnboundedSender<RTCIceCandidateInit>,
    channel: mpsc::UnboundedSender<Arc<dyn DataChannel>>,
}

#[async_trait::async_trait]
impl PeerConnectionEventHandler for Events {
    async fn on_ice_candidate(&self, event: RTCPeerConnectionIceEvent) {
        if let Ok(c) = event.candidate.to_json() {
            let _ = self.ice.send(c);
        }
    }
    async fn on_data_channel(&self, data_channel: Arc<dyn DataChannel>) {
        let _ = self.channel.send(data_channel);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn data_channel_over_a_relay_reached_by_stream() {
    let (turn_addr, turn) = turn_server().await;
    let port = tcp_front(turn_addr).await;
    // The relay's UDP port gets no answer (nothing listens there): blocked.
    let closed = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let blocked = closed.local_addr().unwrap().port();
    drop(closed);
    let given = vec![common::RtcIceServer {
        urls: vec![format!("turn:localhost:{blocked}?transport=udp"), format!("turn:localhost:{port}?transport=tcp")],
        username: Some("u".into()),
        credential: Some("p".into()),
    }];
    let (servers, bridge) = turn_stream::prepare(given).await;
    let bridge = bridge.expect("a bridge for the blocked relay");
    let servers: Vec<RTCIceServer> = servers
        .into_iter()
        .map(|s| RTCIceServer { urls: s.urls, username: s.username.unwrap_or_default(), credential: s.credential.unwrap_or_default() })
        .collect();

    let (a_ice_tx, mut a_ice) = mpsc::unbounded_channel();
    let (a_chan_tx, _a_chan) = mpsc::unbounded_channel();
    // The wildcard: sockets on the computer's network addresses, no loopback.
    let a: Arc<dyn PeerConnection> = Arc::new(
        PeerConnectionBuilder::new()
            .with_configuration(
                RTCConfigurationBuilder::default()
                    .with_ice_servers(servers)
                    .with_ice_transport_policy(RTCIceTransportPolicy::Relay)
                    .build(),
            )
            .with_handler(Arc::new(Events { ice: a_ice_tx, channel: a_chan_tx }))
            .with_udp_addrs(vec!["0.0.0.0:0"])
            .build()
            .await
            .unwrap(),
    );
    bridge.keep_while(&a);
    let (b_ice_tx, mut b_ice) = mpsc::unbounded_channel();
    let (b_chan_tx, mut b_chan) = mpsc::unbounded_channel();
    let b: Arc<dyn PeerConnection> = Arc::new(
        PeerConnectionBuilder::new()
            .with_configuration(RTCConfigurationBuilder::default().with_ice_servers(Vec::new()).build())
            .with_handler(Arc::new(Events { ice: b_ice_tx, channel: b_chan_tx }))
            .with_udp_addrs(vec!["0.0.0.0:0"])
            .build()
            .await
            .unwrap(),
    );

    let channel = a.create_data_channel("relayed", None).await.unwrap();
    let offer = a.create_offer(None).await.unwrap();
    a.set_local_description(offer.clone()).await.unwrap();
    b.set_remote_description(RTCSessionDescription::offer(offer.sdp).unwrap()).await.unwrap();
    let answer = b.create_answer(None).await.unwrap();
    b.set_local_description(answer.clone()).await.unwrap();
    a.set_remote_description(RTCSessionDescription::answer(answer.sdp).unwrap()).await.unwrap();

    let (relay_seen_tx, mut relay_seen) = mpsc::unbounded_channel();
    let to_b = b.clone();
    tokio::spawn(async move {
        while let Some(c) = a_ice.recv().await {
            assert!(c.candidate.contains("typ relay"), "only relay candidates: {}", c.candidate);
            let _ = relay_seen_tx.send(c.candidate.clone());
            let _ = to_b.add_ice_candidate(c).await;
        }
    });
    let to_a = a.clone();
    tokio::spawn(async move {
        while let Some(c) = b_ice.recv().await {
            let _ = to_a.add_ice_candidate(c).await;
        }
    });
    let relay = tokio::time::timeout(Duration::from_secs(15), relay_seen.recv()).await.expect("a relay candidate").unwrap();
    assert!(relay.contains("127.0.0.1"), "relayed by the test server: {relay}");

    // B echoes what it gets.
    let b_side = tokio::time::timeout(Duration::from_secs(20), b_chan.recv()).await.expect("the channel reaches B").unwrap();
    tokio::spawn(async move {
        while let Some(event) = b_side.poll().await {
            if let DataChannelEvent::OnMessage(msg) = event {
                let _ = b_side.send(msg.data).await;
            }
        }
    });
    let mut opened = false;
    let mut echoed = Vec::new();
    let wait = tokio::time::Instant::now() + Duration::from_secs(20);
    while echoed.len() < 3 {
        let event = tokio::time::timeout_at(wait, channel.poll()).await.expect("events in time").expect("the channel lives");
        match event {
            DataChannelEvent::OnOpen => {
                opened = true;
                for text in ["one", "two", "three"] {
                    channel.send(bytes::BytesMut::from(text.as_bytes())).await.unwrap();
                }
            }
            DataChannelEvent::OnMessage(msg) => echoed.push(String::from_utf8(msg.data.to_vec()).unwrap()),
            _ => {}
        }
    }
    assert!(opened);
    echoed.sort();
    assert_eq!(echoed, ["one", "three", "two"]);

    a.close().await.unwrap();
    b.close().await.unwrap();
    turn.close().await.unwrap();
}
