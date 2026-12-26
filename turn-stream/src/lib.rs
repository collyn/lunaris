//! TURN over TLS (and TCP) for webrtc-rs.
//!
//! webrtc-rs 0.21 reaches a TURN server over UDP only: it skips every
//! `turns:` URL and every `?transport=tcp` one. On a network that lets no
//! UDP out to the relay (mobile carriers, guest Wi-Fi), the peer then has no
//! relay at all, though the relay also listens on TLS port 443.
//!
//! [`prepare`] bridges that gap: when the relay does not answer over UDP, it
//! opens a UDP port on 127.0.0.1 and hands webrtc-rs `turn:127.0.0.1:<port>`
//! in place of the relay's `turns:` URL (same username and credential).
//! Every UDP source that sends to the port (webrtc-rs runs one TURN client per
//! local socket) gets its own TLS connection to the relay, and each datagram
//! is written to it as one message of RFC 8656 §3.1 TURN over a stream:
//! messages framed by their own length, ChannelData padded to 4 bytes both
//! ways, STUN never. Only the leg to the relay is a stream; the allocation is
//! still UDP (webrtc-rs asks for REQUESTED-TRANSPORT UDP as usual).
//!
//! The bridge lives as long as the [`Bridge`] value: keep it next to the peer
//! connection and drop it with it.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use common::RtcIceServer;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};
use tokio::sync::mpsc;
use tokio::task::JoinSet;

/// A relay that does not answer a STUN Binding over UDP in this time is
/// taken as unreachable over UDP.
const PROBE_WAIT: Duration = Duration::from_millis(1200);
/// The second Binding request goes out this long after the first (a lost
/// datagram is not a blocked network).
const PROBE_RESEND: Duration = Duration::from_millis(400);
/// What a probe found holds this long for the same relay.
const PROBE_KEEP: Duration = Duration::from_secs(60);
/// Connecting to the relay (TCP and TLS) must be done in this time.
const CONNECT_WAIT: Duration = Duration::from_secs(5);
/// UDP sources bridged at once (webrtc-rs uses one per local IPv4 address).
const MAX_SOURCES: usize = 16;
/// A connection with nothing from webrtc-rs for this long is closed: longer
/// than an allocation lives without a refresh (600 s), so nothing it held
/// is still in use.
const IDLE: Duration = Duration::from_secs(11 * 60);
/// How often a bridge kept for a peer connection looks whether it is gone.
const OWNER_CHECK: Duration = Duration::from_secs(2);
/// Datagrams waiting for one connection; beyond, they are dropped as a full
/// UDP buffer would drop them.
const OUTBOX: usize = 512;
/// A STUN message on a stream is at most this long (they are a few hundred
/// bytes); ChannelData at most 4 + 65535 + 3.
const MAX_STUN: usize = 4096;
/// First byte of ChannelData: channel numbers 0x4000-0x4FFF (RFC 8656 §12).
const CHANNEL_FIRST: u8 = 0x40;
const CHANNEL_LAST: u8 = 0x4f;
const MAGIC_COOKIE: [u8; 4] = [0x21, 0x12, 0xa4, 0x42];

/// A TURN server reached over a stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamUrl {
    pub tls: bool,
    pub host: String,
    pub port: u16,
}

/// Parses a `turns:` URL, or a `turn:` URL with `?transport=tcp`; None for
/// anything webrtc-rs reaches by itself (UDP TURN, STUN) or cannot parse.
pub fn stream_url(url: &str) -> Option<StreamUrl> {
    let url = url.trim();
    let (tls, rest) = if let Some(rest) = url.strip_prefix("turns:") {
        (true, rest)
    } else {
        (false, url.strip_prefix("turn:")?)
    };
    let (authority, query) = match rest.split_once('?') {
        Some((a, q)) => (a, Some(q)),
        None => (rest, None),
    };
    let transport = query
        .into_iter()
        .flat_map(|q| q.split('&'))
        .find_map(|kv| kv.strip_prefix("transport="))
        .map(|t| t.to_ascii_lowercase());
    match (tls, transport.as_deref()) {
        // turns: is TLS over TCP; turns:?transport=udp would be DTLS.
        (true, None | Some("tcp")) | (false, Some("tcp")) => {}
        _ => return None,
    }
    let (host, port) = split_host_port(authority)?;
    let port = port.unwrap_or(if tls { 5349 } else { 3478 });
    Some(StreamUrl { tls, host, port })
}

/// The host and port of a UDP `turn:` URL, if it is one.
fn udp_turn_url(url: &str) -> Option<(String, u16)> {
    let rest = url.trim().strip_prefix("turn:")?;
    let (authority, query) = match rest.split_once('?') {
        Some((a, q)) => (a, q),
        None => (rest, ""),
    };
    let transport = query.split('&').find_map(|kv| kv.strip_prefix("transport=")).unwrap_or("udp");
    if !transport.eq_ignore_ascii_case("udp") {
        return None;
    }
    let (host, port) = split_host_port(authority)?;
    Some((host, port.unwrap_or(3478)))
}

/// "host", "host:port", "[v6]" or "[v6]:port".
fn split_host_port(authority: &str) -> Option<(String, Option<u16>)> {
    if authority.is_empty() || authority.contains(['/', '@', ' ']) {
        return None;
    }
    let (host, port) = if let Some(rest) = authority.strip_prefix('[') {
        let (host, after) = rest.split_once(']')?;
        match after {
            "" => (host, None),
            p => (host, Some(p.strip_prefix(':')?)),
        }
    } else {
        match authority.split_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (authority, None),
        }
    };
    if host.is_empty() {
        return None;
    }
    let port = match port {
        Some(p) => Some(p.parse::<u16>().ok().filter(|p| *p != 0)?),
        None => None,
    };
    Some((host.to_string(), port))
}

/// One whole message at the start of `buf`: its length on the stream
/// (`Some(n)`), `None` when more bytes are needed, or an error for bytes that
/// are neither STUN nor ChannelData.
pub fn frame_len(buf: &[u8]) -> Result<Option<usize>, &'static str> {
    if buf.len() < 4 {
        return Ok(None);
    }
    let len = u16::from_be_bytes([buf[2], buf[3]]) as usize;
    let total = match buf[0] {
        0x00..=0x3f => {
            if !len.is_multiple_of(4) || 20 + len > MAX_STUN {
                return Err("not a STUN message");
            }
            if buf.len() < 8 {
                return Ok(None);
            }
            if buf[4..8] != MAGIC_COOKIE {
                return Err("not a STUN message");
            }
            20 + len
        }
        CHANNEL_FIRST..=CHANNEL_LAST => 4 + ((len + 3) & !3),
        _ => return Err("neither STUN nor ChannelData"),
    };
    Ok((buf.len() >= total).then_some(total))
}

fn is_channel_data(packet: &[u8]) -> bool {
    packet.first().is_some_and(|b| (CHANNEL_FIRST..=CHANNEL_LAST).contains(b))
}

/// Appends a datagram to `out` as written on a stream: ChannelData padded to
/// a multiple of 4 bytes.
pub fn put_on_stream(packet: &[u8], out: &mut Vec<u8>) {
    out.extend_from_slice(packet);
    if is_channel_data(packet) {
        out.resize(out.len() + ((4 - packet.len() % 4) % 4), 0);
    }
}

/// A whole message read from a stream as the datagram it stands for:
/// ChannelData without its padding.
pub fn unpadded(frame: &[u8]) -> &[u8] {
    if is_channel_data(frame) && frame.len() >= 4 {
        let len = u16::from_be_bytes([frame[2], frame[3]]) as usize;
        &frame[..(4 + len).min(frame.len())]
    } else {
        frame
    }
}

/// Runs a bridge until dropped.
pub struct Bridge {
    task: tokio::task::JoinHandle<()>,
    local: SocketAddr,
}

impl Bridge {
    /// The UDP address webrtc-rs is told to use as its TURN server.
    pub fn local_addr(&self) -> SocketAddr {
        self.local
    }

    /// Starts a bridge to `relay` on a new 127.0.0.1 port.
    pub async fn start(relay: StreamUrl) -> std::io::Result<Bridge> {
        let tls = if relay.tls { Some(tls_connector()?) } else { None };
        Self::start_with(relay, tls).await
    }

    /// `start` with the TLS settings given (tests trust their own certificate).
    async fn start_with(relay: StreamUrl, tls: Option<tokio_rustls::TlsConnector>) -> std::io::Result<Bridge> {
        let socket = Arc::new(UdpSocket::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0)).await?);
        let local = socket.local_addr()?;
        let task = tokio::spawn(run(socket, Arc::new(relay), tls));
        Ok(Bridge { task, local })
    }
}

impl Bridge {
    /// Keeps the bridge running as long as `owner` (the peer connection that
    /// uses it) is alive, and ends it after.
    pub fn keep_while<T: ?Sized + Send + Sync + 'static>(self, owner: &Arc<T>) {
        let owner = Arc::downgrade(owner);
        tokio::spawn(async move {
            let _bridge = self;
            while owner.strong_count() > 0 {
                tokio::time::sleep(OWNER_CHECK).await;
            }
        });
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        // The connections run in a JoinSet the task owns: they end with it.
        self.task.abort();
    }
}

/// The ICE servers to hand webrtc-rs, and the bridge they rely on.
///
/// URLs webrtc-rs cannot use (`turns:`, `?transport=tcp`) are taken out.
/// When the first of them is for a relay that gets no answer over UDP, it is
/// replaced by `turn:127.0.0.1:<port>?transport=udp`, a bridge to it, with
/// the entry's username and credential. A relay that answers over UDP is
/// left to its UDP URLs: a relayed path over TCP is slower when a packet is
/// lost (later ones wait for it), so it is only for networks without UDP.
pub async fn prepare(servers: Vec<RtcIceServer>) -> (Vec<RtcIceServer>, Option<Bridge>) {
    // The first stream URL: TLS first (it passes where plain TCP to 443 may be
    // inspected and cut), plain TCP otherwise.
    let all_urls = || servers.iter().flat_map(|s| s.urls.iter());
    let chosen = all_urls()
        .filter_map(|u| stream_url(u).map(|s| (u.clone(), s)))
        .min_by_key(|(_, s)| !s.tls);
    let Some((chosen_url, relay)) = chosen else {
        return (servers, None);
    };
    let udp_of_relay = all_urls().filter_map(|u| udp_turn_url(u)).find(|(host, _)| *host == relay.host);
    let reachable = match udp_of_relay {
        Some((host, port)) => udp_reachable(&host, port).await,
        None => false,
    };
    let bridge = if reachable {
        None
    } else {
        match Bridge::start(relay.clone()).await {
            Ok(bridge) => {
                tracing::info!(
                    "TURN relay {}:{} gets no answer over UDP: reached over {} through {}",
                    relay.host,
                    relay.port,
                    if relay.tls { "TLS" } else { "TCP" },
                    bridge.local_addr()
                );
                Some(bridge)
            }
            Err(e) => {
                tracing::warn!("TURN over {} unavailable: {e}", if relay.tls { "TLS" } else { "TCP" });
                None
            }
        }
    };
    let servers = servers
        .into_iter()
        .filter_map(|mut server| {
            server.urls = std::mem::take(&mut server.urls)
                .into_iter()
                .filter_map(|u| match (&bridge, u == chosen_url) {
                    (Some(b), true) => Some(format!("turn:{}?transport=udp", b.local_addr())),
                    _ if stream_url(&u).is_some() => None,
                    _ => Some(u),
                })
                .collect();
            (!server.urls.is_empty()).then_some(server)
        })
        .collect();
    (servers, bridge)
}

/// Whether a STUN Binding request to `host:port` over UDP is answered (the
/// answer is kept for a minute per relay).
async fn udp_reachable(host: &str, port: u16) -> bool {
    type Seen = HashMap<(String, u16), (Instant, bool)>;
    static SEEN: OnceLock<Mutex<Seen>> = OnceLock::new();
    let seen = SEEN.get_or_init(Default::default);
    let key = (host.to_string(), port);
    if let Some((at, answer)) = seen.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        if at.elapsed() < PROBE_KEEP {
            return *answer;
        }
    }
    let answer = tokio::time::timeout(PROBE_WAIT, stun_binding(host, port)).await.unwrap_or(false);
    seen.lock().unwrap_or_else(|e| e.into_inner()).insert(key, (Instant::now(), answer));
    answer
}

async fn stun_binding(host: &str, port: u16) -> bool {
    // webrtc-rs pairs IPv4 sockets with IPv4 TURN addresses: probe that one.
    let Ok(addrs) = tokio::net::lookup_host((host, port)).await else { return false };
    let Some(addr) = addrs.into_iter().min_by_key(|a| !a.is_ipv4()) else { return false };
    let bind = if addr.is_ipv4() { SocketAddr::from(([0, 0, 0, 0], 0)) } else { SocketAddr::from(([0u16; 8], 0)) };
    let Ok(socket) = UdpSocket::bind(bind).await else { return false };
    let mut id = [0u8; 12];
    if ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut id).is_err() {
        return false;
    }
    let mut request = vec![0x00, 0x01, 0x00, 0x00];
    request.extend_from_slice(&MAGIC_COOKIE);
    request.extend_from_slice(&id);
    let mut buf = [0u8; 1500];
    for _ in 0..2 {
        if socket.send_to(&request, addr).await.is_err() {
            return false;
        }
        let deadline = tokio::time::Instant::now() + PROBE_RESEND;
        while let Ok(Ok((n, from))) = tokio::time::timeout_at(deadline, socket.recv_from(&mut buf)).await {
            // A Binding success or error response to this request: either
            // way the relay hears us over UDP.
            if from == addr && n >= 20 && matches!(buf[..2], [0x01, 0x01] | [0x01, 0x11]) && buf[8..20] == id {
                return true;
            }
        }
    }
    false
}

fn tls_connector() -> std::io::Result<tokio_rustls::TlsConnector> {
    let mut roots = rustls::RootCertStore::empty();
    roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
    if roots.is_empty() {
        return Err(std::io::Error::other("no trusted certificate authorities on this computer"));
    }
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(std::io::Error::other)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(tokio_rustls::TlsConnector::from(Arc::new(config)))
}

trait Stream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Stream for T {}

async fn connect(relay: &StreamUrl, tls: Option<&tokio_rustls::TlsConnector>) -> std::io::Result<Box<dyn Stream>> {
    let tcp = TcpStream::connect((relay.host.as_str(), relay.port)).await?;
    let _ = tcp.set_nodelay(true);
    match tls {
        None => Ok(Box::new(tcp)),
        Some(connector) => {
            let name = rustls::pki_types::ServerName::try_from(relay.host.clone()).map_err(std::io::Error::other)?;
            Ok(Box::new(connector.connect(name, tcp).await?))
        }
    }
}

/// Reads datagrams from webrtc-rs and hands each source's to its connection.
async fn run(socket: Arc<UdpSocket>, relay: Arc<StreamUrl>, tls: Option<tokio_rustls::TlsConnector>) {
    let mut sources: HashMap<SocketAddr, mpsc::Sender<Vec<u8>>> = HashMap::new();
    let mut connections = JoinSet::new();
    let mut buf = vec![0u8; 65536];
    loop {
        let (n, from) = tokio::select! {
            got = socket.recv_from(&mut buf) => match got {
                Ok(got) => got,
                // ICMP port unreachable comes back as an error on some systems.
                Err(_) => continue,
            },
            Some(_) = connections.join_next() => continue,
        };
        let packet = buf[..n].to_vec();
        if let Some(tx) = sources.get(&from) {
            match tx.try_send(packet) {
                Ok(()) | Err(mpsc::error::TrySendError::Full(_)) => continue,
                Err(mpsc::error::TrySendError::Closed(p)) => {
                    // The connection ended: a new one for this datagram.
                    sources.remove(&from);
                    start_connection(&mut sources, &mut connections, &socket, &relay, &tls, from, p);
                }
            }
        } else {
            sources.retain(|_, tx| !tx.is_closed());
            if sources.len() >= MAX_SOURCES {
                continue;
            }
            start_connection(&mut sources, &mut connections, &socket, &relay, &tls, from, packet);
        }
    }
}

fn start_connection(
    sources: &mut HashMap<SocketAddr, mpsc::Sender<Vec<u8>>>,
    connections: &mut JoinSet<()>,
    socket: &Arc<UdpSocket>,
    relay: &Arc<StreamUrl>,
    tls: &Option<tokio_rustls::TlsConnector>,
    from: SocketAddr,
    first: Vec<u8>,
) {
    let (tx, rx) = mpsc::channel(OUTBOX);
    let _ = tx.try_send(first);
    sources.insert(from, tx);
    connections.spawn(carry(socket.clone(), relay.clone(), tls.clone(), from, rx));
}

/// One UDP source's connection to the relay, both ways, until either ends.
async fn carry(
    socket: Arc<UdpSocket>,
    relay: Arc<StreamUrl>,
    tls: Option<tokio_rustls::TlsConnector>,
    source: SocketAddr,
    mut rx: mpsc::Receiver<Vec<u8>>,
) {
    let stream = match tokio::time::timeout(CONNECT_WAIT, connect(&relay, tls.as_ref())).await {
        Ok(Ok(stream)) => stream,
        Ok(Err(e)) => {
            tracing::warn!("TURN relay {}:{}: {e}", relay.host, relay.port);
            return;
        }
        Err(_) => {
            tracing::warn!("TURN relay {}:{}: no connection in {CONNECT_WAIT:?}", relay.host, relay.port);
            return;
        }
    };
    tracing::debug!("TURN relay {}:{} connected for {source}", relay.host, relay.port);
    let (mut reader, mut writer) = tokio::io::split(stream);
    let to_relay = async {
        let mut out = Vec::with_capacity(4096);
        while let Ok(Some(packet)) = tokio::time::timeout(IDLE, rx.recv()).await {
            out.clear();
            put_on_stream(&packet, &mut out);
            // Whatever else is waiting goes in the same write.
            while out.len() < 64 * 1024 {
                match rx.try_recv() {
                    Ok(more) => put_on_stream(&more, &mut out),
                    Err(_) => break,
                }
            }
            if writer.write_all(&out).await.is_err() || writer.flush().await.is_err() {
                break;
            }
        }
    };
    let from_relay = async {
        let mut buf: Vec<u8> = Vec::with_capacity(8192);
        let mut chunk = vec![0u8; 16384];
        loop {
            loop {
                match frame_len(&buf) {
                    Ok(Some(len)) => {
                        let _ = socket.send_to(unpadded(&buf[..len]), source).await;
                        buf.drain(..len);
                    }
                    Ok(None) => break,
                    Err(why) => {
                        tracing::warn!("TURN relay {}:{} sent bytes that are {why}", relay.host, relay.port);
                        return;
                    }
                }
            }
            match reader.read(&mut chunk).await {
                Ok(0) | Err(_) => return,
                Ok(n) => buf.extend_from_slice(&chunk[..n]),
            }
        }
    };
    tokio::select! {
        _ = to_relay => {}
        _ = from_relay => {}
    }
    tracing::debug!("TURN relay {}:{} connection for {source} closed", relay.host, relay.port);
}

#[cfg(test)]
mod tests;
