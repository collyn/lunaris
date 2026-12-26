use super::*;
use std::time::Duration;

fn server(urls: &[&str]) -> RtcIceServer {
    RtcIceServer {
        urls: urls.iter().map(|u| u.to_string()).collect(),
        username: Some("u".into()),
        credential: Some("p".into()),
    }
}

#[test]
fn stream_urls() {
    let tls = |host: &str, port| Some(StreamUrl { tls: true, host: host.into(), port });
    assert_eq!(stream_url("turns:relay-a.lunadesk.net:443?transport=tcp"), tls("relay-a.lunadesk.net", 443));
    assert_eq!(stream_url("turns:relay.example"), tls("relay.example", 5349));
    assert_eq!(stream_url("turns:[2001:db8::1]:443?transport=tcp"), tls("2001:db8::1", 443));
    assert_eq!(
        stream_url("turn:relay.example:443?transport=tcp"),
        Some(StreamUrl { tls: false, host: "relay.example".into(), port: 443 })
    );
    assert_eq!(stream_url("turn:relay.example:3478?transport=udp"), None);
    assert_eq!(stream_url("turn:relay.example:3478"), None);
    assert_eq!(stream_url("turns:relay.example:443?transport=udp"), None);
    assert_eq!(stream_url("stun:stun.l.google.com:19302"), None);
    assert_eq!(stream_url("turns::443?transport=tcp"), None);
    assert_eq!(stream_url("turns:relay.example:0?transport=tcp"), None);
    assert_eq!(stream_url("turns:relay.example:x?transport=tcp"), None);
    assert_eq!(udp_turn_url("turn:relay.example:3478?transport=udp"), Some(("relay.example".into(), 3478)));
    assert_eq!(udp_turn_url("turn:relay.example"), Some(("relay.example".into(), 3478)));
    assert_eq!(udp_turn_url("turn:relay.example:443?transport=tcp"), None);
}

#[test]
fn framing() {
    // STUN: 20-byte header plus its length, never padded.
    let mut stun = vec![0x00, 0x01, 0x00, 0x08, 0x21, 0x12, 0xa4, 0x42];
    stun.extend_from_slice(&[7; 12]);
    stun.extend_from_slice(&[1; 8]);
    let mut out = Vec::new();
    put_on_stream(&stun, &mut out);
    assert_eq!(out, stun);
    assert_eq!(frame_len(&out), Ok(Some(28)));
    assert_eq!(frame_len(&out[..27]), Ok(None));
    assert_eq!(unpadded(&out), &stun[..]);

    // ChannelData of 5 bytes: padded to 4 + 8 on the stream, 4 + 5 back.
    let chan = [0x40, 0x01, 0x00, 0x05, 1, 2, 3, 4, 5];
    out.clear();
    put_on_stream(&chan, &mut out);
    assert_eq!(out, [0x40, 0x01, 0x00, 0x05, 1, 2, 3, 4, 5, 0, 0, 0]);
    assert_eq!(frame_len(&out), Ok(Some(12)));
    assert_eq!(frame_len(&out[..11]), Ok(None));
    assert_eq!(unpadded(&out), &chan[..]);
    // Already a multiple of 4: nothing added.
    out.clear();
    put_on_stream(&[0x4f, 0xff, 0x00, 0x04, 9, 9, 9, 9], &mut out);
    assert_eq!(out.len(), 8);

    // Two messages back to back.
    let mut both = stun.clone();
    put_on_stream(&chan, &mut both);
    assert_eq!(frame_len(&both), Ok(Some(28)));
    assert_eq!(frame_len(&both[28..]), Ok(Some(12)));

    assert_eq!(frame_len(&[0x00, 0x01]), Ok(None));
    assert!(frame_len(&[0x80, 0, 0, 0]).is_err());
    assert!(frame_len(&[0x00, 0x01, 0x00, 0x03, 0x21, 0x12, 0xa4, 0x42]).is_err(), "STUN length not a multiple of 4");
    assert!(frame_len(&[0x00, 0x01, 0x00, 0x00, 1, 2, 3, 4]).is_err(), "no magic cookie");
    assert!(frame_len(&[0x00, 0x01, 0x10, 0x00, 0x21, 0x12, 0xa4, 0x42]).is_err(), "STUN too long");
}

/// Nothing to bridge: the list is handed back as it is.
#[tokio::test]
async fn prepare_without_stream_urls() {
    let servers = vec![server(&["stun:stun.l.google.com:19302"]), server(&["turn:relay.example:3478?transport=udp"])];
    let (out, bridge) = prepare(servers.clone()).await;
    assert!(bridge.is_none());
    assert_eq!(out, servers);
}

/// A relay that answers over UDP keeps its UDP URLs only.
#[tokio::test]
async fn prepare_when_udp_answers() {
    let (relay, _turn) = turn_server().await;
    let udp = format!("turn:localhost:{}?transport=udp", relay.port());
    let servers = vec![server(&[&udp, "turns:localhost:443?transport=tcp", "turn:localhost:443?transport=tcp"])];
    let (out, bridge) = prepare(servers).await;
    assert!(bridge.is_none());
    assert_eq!(out, vec![server(&[&udp])]);
}

/// A relay with no answer over UDP is reached through a bridge in place of
/// its first TLS URL; the other stream URLs go, UDP ones stay.
#[tokio::test]
async fn prepare_when_udp_is_blocked() {
    let closed = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let port = closed.local_addr().unwrap().port();
    drop(closed);
    let udp = format!("turn:localhost:{port}?transport=udp");
    let servers = vec![
        server(&["stun:stun.l.google.com:19302"]),
        server(&[&udp, "turn:localhost:443?transport=tcp", "turns:localhost:443?transport=tcp", "turns:other:443?transport=tcp"]),
        server(&["turns:third:443"]),
    ];
    let started = Instant::now();
    let (out, bridge) = prepare(servers).await;
    assert!(started.elapsed() < Duration::from_secs(3));
    let bridge = bridge.expect("a bridge");
    let local = format!("turn:{}?transport=udp", bridge.local_addr());
    assert!(bridge.local_addr().ip().is_loopback());
    assert_eq!(out, vec![server(&["stun:stun.l.google.com:19302"]), server(&[&udp, &local])]);
}

/// A real TURN server (the crate the Lunaris server embeds) on UDP, for
/// tests; its username "u", password "p".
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

/// A TLS listener for "localhost" in front of a UDP TURN server, as the
/// Lunadesk relay's stream listener is: each connection gets its own UDP
/// socket to the server. Returns its port and a connector that trusts it.
async fn tls_front(turn: SocketAddr, channel_data: Arc<std::sync::atomic::AtomicUsize>) -> (u16, tokio_rustls::TlsConnector) {
    let key = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
    let cert = key.cert.der().clone();
    let private = rustls::pki_types::PrivateKeyDer::try_from(key.signing_key.serialize_der()).unwrap();
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let server_config = rustls::ServerConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert.clone()], private)
        .unwrap();
    let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(server_config));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            let acceptor = acceptor.clone();
            let channel_data = channel_data.clone();
            tokio::spawn(async move {
                let Ok(tls) = acceptor.accept(tcp).await else { return };
                let udp = UdpSocket::bind("127.0.0.1:0").await.unwrap();
                udp.connect(turn).await.unwrap();
                let (mut reader, mut writer) = tokio::io::split(tls);
                let up = async {
                    let mut buf = Vec::new();
                    let mut chunk = [0u8; 4096];
                    loop {
                        while let Ok(Some(len)) = frame_len(&buf) {
                            if is_channel_data(&buf) {
                                assert_eq!(len % 4, 0, "ChannelData padded on the stream");
                                channel_data.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            }
                            udp.send(unpadded(&buf[..len])).await.unwrap();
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
                        put_on_stream(&datagram[..n], &mut out);
                        if writer.write_all(&out).await.is_err() || writer.flush().await.is_err() {
                            return;
                        }
                    }
                };
                tokio::select! { _ = up => {}, _ = down => {} }
            });
        }
    });
    let mut roots = rustls::RootCertStore::empty();
    roots.add(cert).unwrap();
    let client_config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    (port, tokio_rustls::TlsConnector::from(Arc::new(client_config)))
}

/// A TURN client on UDP allocates through the bridge, and data relayed both
/// ways (Send indications, then ChannelData of odd sizes, so padded) comes
/// through whole.
#[tokio::test]
async fn allocation_and_data_through_the_bridge() {
    use webrtc_util::Conn;
    let (turn_addr, turn) = turn_server().await;
    let channel_data = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (port, connector) = tls_front(turn_addr, channel_data.clone()).await;
    let bridge = Bridge::start_with(StreamUrl { tls: true, host: "localhost".into(), port }, Some(connector)).await.unwrap();

    let client = turn::client::Client::new(turn::client::ClientConfig {
        stun_serv_addr: bridge.local_addr().to_string(),
        turn_serv_addr: bridge.local_addr().to_string(),
        username: "u".into(),
        password: "p".into(),
        realm: "test".into(),
        software: String::new(),
        rto_in_ms: 0,
        conn: Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap()),
        vnet: None,
    })
    .await
    .unwrap();
    client.listen().await.unwrap();
    let relay = tokio::time::timeout(Duration::from_secs(10), client.allocate()).await.expect("allocation in time").unwrap();
    let relay_addr = relay.local_addr().unwrap();
    assert_eq!(relay_addr.ip(), IpAddr::V4(Ipv4Addr::LOCALHOST));

    let peer = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let peer_addr = peer.local_addr().unwrap();
    let mut buf = vec![0u8; 2048];
    // The first sends go out as Send indications; later ones, once the
    // channel is bound, as ChannelData.
    for size in [1usize, 5, 7, 333, 1001, 1, 2, 3] {
        let payload: Vec<u8> = (0..size).map(|i| (i * 7 + size) as u8).collect();
        relay.send_to(&payload, peer_addr).await.unwrap();
        let (n, from) = tokio::time::timeout(Duration::from_secs(5), peer.recv_from(&mut buf)).await.expect("to the peer").unwrap();
        assert_eq!(from, relay_addr);
        assert_eq!(&buf[..n], &payload[..], "to the peer, {size} bytes");

        let back: Vec<u8> = payload.iter().map(|b| !b).collect();
        peer.send_to(&back, relay_addr).await.unwrap();
        let (n, from) = tokio::time::timeout(Duration::from_secs(5), relay.recv_from(&mut buf)).await.expect("from the peer").unwrap();
        assert_eq!(from, peer_addr);
        assert_eq!(&buf[..n], &back[..], "from the peer, {size} bytes");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    assert!(channel_data.load(std::sync::atomic::Ordering::Relaxed) > 0, "ChannelData went over the stream");

    relay.close().await.unwrap();
    client.close().await.unwrap();
    drop(bridge);
    turn.close().await.unwrap();
}

/// A dropped bridge lets its port go.
#[tokio::test]
async fn drop_ends_the_bridge() {
    let bridge = Bridge::start_with(StreamUrl { tls: false, host: "127.0.0.1".into(), port: 9 }, None).await.unwrap();
    let local = bridge.local_addr();
    drop(bridge);
    let mut freed = false;
    for _ in 0..50 {
        if UdpSocket::bind(local).await.is_ok() {
            freed = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(freed, "the bridge's port is still held");
}

/// A bridge kept for an owner ends once the owner is gone.
#[tokio::test]
async fn keep_while_ends_with_its_owner() {
    let bridge = Bridge::start_with(StreamUrl { tls: false, host: "127.0.0.1".into(), port: 9 }, None).await.unwrap();
    let local = bridge.local_addr();
    let owner = Arc::new(());
    bridge.keep_while(&owner);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(UdpSocket::bind(local).await.is_err(), "held while the owner lives");
    drop(owner);
    let mut freed = false;
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        if UdpSocket::bind(local).await.is_ok() {
            freed = true;
            break;
        }
    }
    assert!(freed, "the bridge outlived its owner");
}
