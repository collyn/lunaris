//! Lunadesk (Server page, "Access from the internet"): a public address for
//! this server from the hosted service, with nothing to install and no port
//! opened on the router. Off until an administrator links the server.
//!
//! Linking is a device flow, like signing a device in (device_login.rs): the
//! server asks the service for a short code, the administrator approves it
//! on the service's page in a browser, and the server, which keeps asking,
//! receives its workspace key once. No password of the service is typed here.
//!
//! With a key the server dials the service's hub and keeps one WebSocket open
//! (the tunnel). yamux runs on it: for every request to the public address
//! the hub opens a stream, writes one byte that says what it is, and then
//! speaks plain HTTP/1.1, which is copied to this server's own HTTP port on
//! 127.0.0.1. So requests arrive like those of a reverse proxy on this
//! machine, with the visitor's address in `X-Forwarded-For`
//! (security::client_ip), exactly as with the Cloudflare Tunnel
//! (public_tunnel.rs).
//!
//! Only the web page, the API and the WebSocket signaling go through the
//! tunnel: the picture goes straight between the two computers (WebRTC).

use std::future::{poll_fn, Future};
use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::extract::State;
use axum::http::{header, Method, Request, StatusCode};
use axum::response::IntoResponse;
use axum::Json;
use bytes::{Buf, Bytes};
use futures_util::io::{AsyncRead as FAsyncRead, AsyncWrite as FAsyncWrite};
use futures_util::{AsyncReadExt as _, SinkExt, StreamExt};
use hyper_util::rt::TokioIo;
use once_cell::sync::Lazy;
use serde_json::{json, Value};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::watch;
use tokio_rustls::rustls;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::WebSocketStream;
use tokio_util::compat::FuturesAsyncReadCompatExt;
use tracing::{debug, info, warn};

use crate::signaling::SignalingState;

/// Where the service is (another address for a test installation).
pub const URL_ENV: &str = "LUNARIS_LUNADESK_URL";
const DEFAULT_URL: &str = "https://app.lunadesk.net";

const KEY_KEY: &str = "lunadesk_key";
const KEY_WORKSPACE: &str = "lunadesk_workspace";
const KEY_NAME: &str = "lunadesk_name";
const KEY_URL: &str = "lunadesk_url";
const KEY_TUNNEL: &str = "lunadesk_tunnel_url";
/// "0": a password alone signs in at the public address too. Anything else,
/// or nothing saved: an account there needs two-step sign-in.
const KEY_REQUIRE_MFA: &str = "lunadesk_require_mfa";

/// How long relay credentials handed to a peer open new allocations.
const RELAY_CREDENTIAL_LIFETIME: Duration = Duration::from_secs(2 * 3600);

/// How often a connected server reads the service's relays again.
const RELAY_REFRESH_EVERY: Duration = Duration::from_secs(600);

/// The service's relays for this workspace (the ones nearest to this server):
/// their addresses and the workspace's
/// relay key, from which this server makes credentials for each hand-out.
#[derive(Clone, Debug, PartialEq)]
struct Relay {
    urls: Vec<String>,
    user: String,
    key: String,
}

/// Known while the server is linked; read each time the tunnel comes up and
/// every ten minutes while it is.
static RELAY: Lazy<Mutex<Option<Relay>>> = Lazy::new(|| Mutex::new(None));

fn set_relay(relay: Option<Relay>) {
    *RELAY.lock().unwrap_or_else(|e| e.into_inner()) = relay;
}

/// Addresses kept from the service: up to three relays, each over UDP, TCP
/// and TLS (the UDP ones come first).
const MAX_RELAY_URLS: usize = 9;

/// The `relay` object of the service's answers; None when there is no relay
/// or the answer is not what a relay looks like.
fn relay_from(value: &Value) -> Option<Relay> {
    let urls: Vec<String> = value["urls"]
        .as_array()?
        .iter()
        .filter_map(|u| u.as_str())
        .filter(|u| (u.starts_with("turn:") || u.starts_with("turns:")) && u.len() <= 200 && !u.contains(char::is_whitespace))
        .map(str::to_string)
        .take(MAX_RELAY_URLS)
        .collect();
    let plain = |field: &str| value[field].as_str().filter(|v| !v.is_empty() && v.len() <= 128 && v.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))).map(str::to_string);
    let (user, key) = (plain("user")?, plain("key")?);
    (!urls.is_empty()).then_some(Relay { urls, user, key })
}

/// Credentials for one hand-out: username "<unix expiry>:<user>:<label>",
/// password base64(HMAC-SHA1(key, username)).
fn relay_entry(relay: &Relay, now: u64, label: &str) -> common::RtcIceServer {
    use common::base64::Engine;
    let username = format!("{}:{}:{}", now + RELAY_CREDENTIAL_LIFETIME.as_secs(), relay.user, label);
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, relay.key.as_bytes());
    let credential = common::base64::engine::general_purpose::STANDARD.encode(ring::hmac::sign(&key, username.as_bytes()).as_ref());
    common::RtcIceServer { urls: relay.urls.clone(), username: Some(username), credential: Some(credential) }
}

/// The service's relay with new credentials, for one peer of one session;
/// None when the server is not linked or the service has no relay.
pub fn relay_ice_server() -> Option<common::RtcIceServer> {
    let relay = RELAY.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    Some(relay_entry(&relay, now, &crate::security::random_hex(8)))
}

/// Asks the service for the workspace's relay (the tunnel just came up).
async fn refresh_relay(key: String) {
    match call(Method::GET, &format!("{}/v1/workspace/config", service_url()), Some(&key), None).await {
        Ok((200, body)) => {
            set_relay(relay_from(&body["relay"]));
            note_address(&body).await;
        }
        Ok((status, _)) => debug!("Lunadesk: the workspace's settings: the service answered {status}"),
        Err(e) => debug!("Lunadesk: the workspace's settings: {e}"),
    }
}

/// The service can rename a workspace: the name and address shown on the
/// Server page follow what it reports.
async fn note_address(body: &Value) {
    let Some(db) = SHARED.db.get() else { return };
    let (Some(name), Some(url)) = (body["name"].as_str().filter(|n| !n.is_empty() && n.len() <= 64), body["url"].as_str().and_then(safe_link)) else { return };
    let saved = saved(db).await;
    if saved.key.is_none() || (saved.name.as_deref() == Some(name) && saved.url.as_deref() == Some(url.as_str())) {
        return;
    }
    info!("Lunadesk: this server's address is now {url}");
    for (k, v) in [(KEY_NAME, name), (KEY_URL, url.as_str())] {
        if let Err(e) = crate::db::set_setting(db, k, v).await {
            warn!("Lunadesk: saving the new address: {e}");
        }
    }
}

/// The first byte of a stream the hub opens: plain HTTP for this server's HTTP port.
const KIND_HTTP: u8 = 1;
/// Raw bytes for this server's HTTPS listener (TLS inside the tunnel).
const KIND_RAW: u8 = 2;
/// How often a server whose workspace is suspended asks whether it still is.
const SUSPENDED_RETRY: Duration = Duration::from_secs(60);
const PING_EVERY: Duration = Duration::from_secs(20);
const IDLE_LIMIT: Duration = Duration::from_secs(60);

fn service_url() -> String {
    std::env::var(URL_ENV).ok().map(|v| v.trim().trim_end_matches('/').to_string()).filter(|v| !v.is_empty()).unwrap_or_else(|| DEFAULT_URL.to_string())
}

// ---- Addresses and connections ------------------------------------------------

/// A parsed `http(s)://` or `ws(s)://` address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub tls: bool,
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl Target {
    pub fn parse(url: &str) -> Option<Target> {
        let (scheme, rest) = url.split_once("://")?;
        let tls = match scheme {
            "https" | "wss" => true,
            "http" | "ws" => false,
            _ => return None,
        };
        let (authority, path) = match rest.find('/') {
            Some(i) => (&rest[..i], &rest[i..]),
            None => (rest, "/"),
        };
        if authority.is_empty() || authority.contains('@') || authority.starts_with('[') {
            return None;
        }
        let (host, port) = match authority.rsplit_once(':') {
            Some((h, p)) => (h, p.parse().ok()?),
            None => (authority, if tls { 443 } else { 80 }),
        };
        let ok = !host.is_empty() && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.');
        ok.then(|| Target { tls, host: host.to_string(), port, path: path.to_string() })
    }

    /// The `Host` header: the port only when it is not the scheme's own.
    fn authority(&self) -> String {
        if self.port == if self.tls { 443 } else { 80 } {
            self.host.clone()
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }
}

trait Io: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Io for T {}

/// A TCP connection to the target, with TLS (the system's CA certificates) when it asks for it.
async fn connect(target: &Target) -> Result<Box<dyn Io>, String> {
    let tcp = tokio::time::timeout(Duration::from_secs(10), tokio::net::TcpStream::connect((target.host.as_str(), target.port)))
        .await
        .map_err(|_| "timed out".to_string())?
        .map_err(|e| e.to_string())?;
    let _ = tcp.set_nodelay(true);
    if !target.tls {
        return Ok(Box::new(tcp));
    }
    let mut roots = rustls::RootCertStore::empty();
    for cert in rustls_native_certs::load_native_certs().certs {
        let _ = roots.add(cert);
    }
    if roots.is_empty() {
        return Err("no CA certificates on this system".into());
    }
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = rustls::pki_types::ServerName::try_from(target.host.clone()).map_err(|e| e.to_string())?;
    let tls = tokio_rustls::TlsConnector::from(Arc::new(config)).connect(name, tcp).await.map_err(|e| e.to_string())?;
    Ok(Box::new(tls))
}

/// One JSON request to the service: the status and the JSON it answered.
async fn call(method: Method, url: &str, bearer: Option<&str>, body: Option<Value>) -> Result<(u16, Value), String> {
    let target = Target::parse(url).ok_or("not an http(s) address")?;
    let work = async {
        let io = connect(&target).await?;
        let (mut sender, conn) = hyper::client::conn::http1::handshake::<_, Body>(TokioIo::new(io)).await.map_err(|e| e.to_string())?;
        tokio::spawn(conn);
        let mut req = Request::builder()
            .method(method)
            .uri(&target.path)
            .header(header::HOST, target.authority())
            .header(header::USER_AGENT, concat!("lunaris-server/", env!("CARGO_PKG_VERSION")))
            .header(header::ACCEPT, "application/json")
            .header(header::CONNECTION, "close");
        if let Some(token) = bearer {
            req = req.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        let req = match body {
            Some(body) => req.header(header::CONTENT_TYPE, "application/json").body(Body::from(body.to_string())),
            None => req.body(Body::empty()),
        }
        .map_err(|e| e.to_string())?;
        let res = sender.send_request(req).await.map_err(|e| e.to_string())?;
        let status = res.status().as_u16();
        let bytes = axum::body::to_bytes(Body::new(res.into_body()), 1 << 20).await.map_err(|e| e.to_string())?;
        Ok::<_, String>((status, serde_json::from_slice(&bytes).unwrap_or(Value::Null)))
    };
    tokio::time::timeout(Duration::from_secs(20), work).await.map_err(|_| "timed out".to_string())?
}

// ---- The tunnel: yamux over one WebSocket -------------------------------------

/// The WebSocket as a byte stream for yamux: each write is one binary
/// message. Sends a ping when nothing else keeps the connection alive, and
/// gives up when the hub has been silent for `IDLE_LIMIT`.
struct WsIo {
    ws: WebSocketStream<Box<dyn Io>>,
    pending: Bytes,
    ping: tokio::time::Interval,
    ping_due: bool,
    deadline: Pin<Box<tokio::time::Sleep>>,
}

impl WsIo {
    fn new(ws: WebSocketStream<Box<dyn Io>>) -> Self {
        WsIo {
            ws,
            pending: Bytes::new(),
            ping: tokio::time::interval_at(tokio::time::Instant::now() + PING_EVERY, PING_EVERY),
            ping_due: false,
            deadline: Box::pin(tokio::time::sleep(IDLE_LIMIT)),
        }
    }
}

impl FAsyncRead for WsIo {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut [u8]) -> Poll<io::Result<usize>> {
        while self.ping.poll_tick(cx).is_ready() {
            self.ping_due = true;
        }
        if self.ping_due {
            if let Poll::Ready(Ok(())) = self.ws.poll_ready_unpin(cx) {
                self.ping_due = false;
                let _ = self.ws.start_send_unpin(Message::Ping(Bytes::new()));
                let _ = self.ws.poll_flush_unpin(cx);
            }
        }
        loop {
            if !self.pending.is_empty() {
                let n = self.pending.len().min(buf.len());
                buf[..n].copy_from_slice(&self.pending[..n]);
                self.pending.advance(n);
                return Poll::Ready(Ok(n));
            }
            match self.ws.poll_next_unpin(cx) {
                Poll::Ready(Some(Ok(message))) => {
                    self.deadline.as_mut().reset(tokio::time::Instant::now() + IDLE_LIMIT);
                    match message {
                        Message::Binary(bytes) => self.pending = bytes,
                        Message::Close(_) => return Poll::Ready(Ok(0)),
                        _ => {}
                    }
                }
                Poll::Ready(Some(Err(e))) => return Poll::Ready(Err(io::Error::other(e))),
                Poll::Ready(None) => return Poll::Ready(Ok(0)),
                Poll::Pending => {
                    if self.deadline.as_mut().poll(cx).is_ready() {
                        return Poll::Ready(Err(io::Error::new(io::ErrorKind::TimedOut, "the hub went quiet")));
                    }
                    return Poll::Pending;
                }
            }
        }
    }
}

impl FAsyncWrite for WsIo {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        match self.ws.poll_ready_unpin(cx) {
            Poll::Ready(Ok(())) => {}
            Poll::Ready(Err(e)) => return Poll::Ready(Err(io::Error::other(e))),
            Poll::Pending => return Poll::Pending,
        }
        self.ws.start_send_unpin(Message::Binary(Bytes::copy_from_slice(buf))).map_err(io::Error::other)?;
        Poll::Ready(Ok(buf.len()))
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.ws.poll_flush_unpin(cx).map_err(io::Error::other)
    }

    fn poll_close(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.ws.poll_close_unpin(cx).map_err(io::Error::other)
    }
}

/// One stream of the tunnel: what the hub sends goes to this server's HTTP port.
async fn serve_stream(mut stream: yamux::Stream) {
    let mut kind = [0u8; 1];
    match tokio::time::timeout(Duration::from_secs(10), stream.read_exact(&mut kind)).await {
        Ok(Ok(())) if kind[0] == KIND_HTTP => {}
        Ok(Ok(())) if kind[0] == KIND_RAW => return serve_raw(stream).await,
        _ => return,
    }
    let port = crate::ports::current().http;
    let Ok(socket) = tokio::net::TcpSocket::new_v4() else { return };
    if socket.bind((std::net::Ipv4Addr::LOCALHOST, 0).into()).is_err() {
        return;
    }
    let Ok(local_port) = socket.local_addr().map(|a| a.port()) else { return };
    // Before connecting: the listener may accept at once.
    HTTP_PEERS.lock().unwrap_or_else(|e| e.into_inner()).insert(local_port);
    if let Ok(mut local) = socket.connect((std::net::Ipv4Addr::LOCALHOST, port).into()).await {
        let _ = local.set_nodelay(true);
        let _ = tokio::io::copy_bidirectional(&mut stream.compat(), &mut local).await;
    } else {
        debug!("Lunadesk: cannot reach this server's own port {port}");
    }
    HTTP_PEERS.lock().unwrap_or_else(|e| e.into_inner()).remove(&local_port);
}

/// The local ports of this server's own connections to its HTTP port that
/// carry requests to the public address.
static HTTP_PEERS: Lazy<Mutex<std::collections::HashSet<u16>>> = Lazy::new(|| Mutex::new(std::collections::HashSet::new()));

/// Put on a request that came in on a raw stream (tls.rs): its connection
/// no longer looks like loopback.
#[derive(Clone, Copy, Debug)]
pub struct ViaLunadesk;

/// Whether a request came in through the service: on one of this server's
/// own connections for an HTTP stream, or marked by the HTTPS listener as a
/// raw stream. Not by its Host header, which the visitor chooses.
pub fn came_through(remote: std::net::SocketAddr, marked: bool) -> bool {
    marked
        || (crate::security::canonical_ip(remote.ip()).is_loopback()
            && HTTP_PEERS.lock().unwrap_or_else(|e| e.into_inner()).contains(&remote.port()))
}

/// Whether sign-ins at the public address must end with a second factor
/// (on unless an administrator turned it off).
pub async fn requires_mfa(db: &sqlx::SqlitePool) -> bool {
    !matches!(crate::db::setting(db, KEY_REQUIRE_MFA).await, Ok(Some(v)) if v == "0")
}

/// `lunadesk://<host>`: the address agents reach this server at through the
/// service, with TLS inside the tunnel (agent/src/lunadesk.rs). None while
/// the tunnel is not up.
pub async fn agent_address() -> Option<String> {
    if !matches!(*SHARED.tunnel.lock().unwrap_or_else(|e| e.into_inner()), Tunnel::Connected) {
        return None;
    }
    agent_address_of(saved(SHARED.db.get()?).await.url.as_deref()?)
}

/// Whether `host` (a request's Host header) is this server's address at the
/// service, while the tunnel is up.
pub async fn is_own_address(host: &str) -> bool {
    agent_address().await.is_some_and(|a| a.strip_prefix("lunadesk://").is_some_and(|own| own.eq_ignore_ascii_case(host.trim())))
}

fn agent_address_of(url: &str) -> Option<String> {
    let authority = url.split_once("://")?.1.split(['/', '?', '#']).next()?;
    let ok = !authority.is_empty() && authority.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | ':'));
    ok.then(|| format!("lunadesk://{}", authority.to_ascii_lowercase()))
}

/// The visitors of raw streams, by the local port of this server's own
/// connection to its HTTPS listener: the listener sees that connection come
/// from loopback, and asks here who is really behind it.
static RAW_PEERS: Lazy<Mutex<std::collections::HashMap<u16, std::net::IpAddr>>> = Lazy::new(|| Mutex::new(std::collections::HashMap::new()));

/// The visitor behind a connection the HTTPS listener accepted from loopback
/// port `port`, when it is one of ours.
pub fn raw_peer(port: u16) -> Option<std::net::IpAddr> {
    RAW_PEERS.lock().unwrap_or_else(|e| e.into_inner()).get(&port).copied()
}

/// A raw stream: an agent or an app runs TLS inside it, pinned to this
/// server's certificate, so that neither the service nor anything else on
/// the way reads or changes what they say. The bytes go to this server's own
/// HTTPS listener, where that TLS ends exactly as for a direct connection.
/// The stream starts with the visitor's address as the hub saw it (one
/// length byte, then the text).
async fn serve_raw(mut stream: yamux::Stream) {
    let head = async {
        let mut len = [0u8; 1];
        stream.read_exact(&mut len).await.ok()?;
        let mut text = vec![0u8; len[0] as usize];
        stream.read_exact(&mut text).await.ok()?;
        std::str::from_utf8(&text).ok()?.parse::<std::net::IpAddr>().ok()
    };
    let Ok(Some(visitor)) = tokio::time::timeout(Duration::from_secs(10), head).await else { return };
    let Some(port) = crate::tls::https_port() else {
        debug!("Lunadesk: a raw stream, but this server has no HTTPS listener");
        return;
    };
    let Ok(socket) = tokio::net::TcpSocket::new_v4() else { return };
    if socket.bind((std::net::Ipv4Addr::LOCALHOST, 0).into()).is_err() {
        return;
    }
    let Ok(local_port) = socket.local_addr().map(|a| a.port()) else { return };
    // Before connecting: the listener may accept at once.
    RAW_PEERS.lock().unwrap_or_else(|e| e.into_inner()).insert(local_port, visitor);
    if let Ok(mut local) = socket.connect((std::net::Ipv4Addr::LOCALHOST, port).into()).await {
        let _ = local.set_nodelay(true);
        let _ = tokio::io::copy_bidirectional(&mut stream.compat(), &mut local).await;
    } else {
        debug!("Lunadesk: cannot reach this server's own HTTPS port {port}");
    }
    RAW_PEERS.lock().unwrap_or_else(|e| e.into_inner()).remove(&local_port);
}

// ---- State ----------------------------------------------------------------------

/// What the supervisor should keep running.
#[derive(Clone, PartialEq, Eq)]
struct Run {
    key: String,
    tunnel_url: String,
}

#[derive(Clone)]
enum Tunnel {
    Off,
    Connecting,
    Connected,
    /// It ended or could not be opened; tried again after a pause.
    Reconnecting(String),
    /// The service refused the key (rotated, unlinked there, or another
    /// server took the workspace): nothing is tried until it is linked again.
    Revoked,
    /// The service has suspended the workspace: asked again now and then.
    Suspended,
}

#[derive(Clone)]
enum Link {
    None,
    Pending { code: String, verify_url: String, expires: Instant },
    Expired,
    Denied,
    Failed(String),
}

struct Shared {
    wish: watch::Sender<Option<Run>>,
    tunnel: Mutex<Tunnel>,
    link: Mutex<Link>,
    supervisor: Mutex<Option<tokio::task::JoinHandle<()>>>,
    poller: Mutex<Option<tokio::task::JoinHandle<()>>>,
    /// Where the link is saved, for the name and address the service reports later.
    db: std::sync::OnceLock<sqlx::SqlitePool>,
    /// The server's state, for the numbers it tells the service (`report_stats`).
    state: std::sync::OnceLock<Arc<SignalingState>>,
}

static SHARED: Lazy<Shared> = Lazy::new(|| Shared {
    wish: watch::channel(None).0,
    tunnel: Mutex::new(Tunnel::Off),
    link: Mutex::new(Link::None),
    supervisor: Mutex::new(None),
    poller: Mutex::new(None),
    db: std::sync::OnceLock::new(),
    state: std::sync::OnceLock::new(),
});

fn set_tunnel(t: Tunnel) {
    *SHARED.tunnel.lock().unwrap_or_else(|e| e.into_inner()) = t;
}
fn set_link(l: Link) {
    *SHARED.link.lock().unwrap_or_else(|e| e.into_inner()) = l;
}

struct Saved {
    key: Option<String>,
    workspace: Option<String>,
    name: Option<String>,
    url: Option<String>,
    tunnel_url: Option<String>,
}

async fn saved(db: &sqlx::SqlitePool) -> Saved {
    let get = |key: &'static str| async move { crate::db::setting(db, key).await.ok().flatten().filter(|v| !v.is_empty()) };
    Saved { key: get(KEY_KEY).await, workspace: get(KEY_WORKSPACE).await, name: get(KEY_NAME).await, url: get(KEY_URL).await, tunnel_url: get(KEY_TUNNEL).await }
}

fn want(saved: &Saved) -> Option<Run> {
    Some(Run { key: saved.key.clone()?, tunnel_url: saved.tunnel_url.clone()? })
}

/// Starts the supervisor with what is saved.
/// How often the numbers are looked at, and how often they are said again
/// when none changed (the service forgets them after 15 minutes).
const STATS_LOOK_EVERY: Duration = Duration::from_secs(15);
const STATS_REPEAT_EVERY: Duration = Duration::from_secs(300);

/// The server whose numbers are reported while the tunnel is up.
pub fn watch(state: &Arc<SignalingState>) {
    let _ = SHARED.state.set(state.clone());
}

/// How many computers this server has, how many of them are online, and how
/// many sessions run now. Numbers only: the service gets no names.
async fn stats() -> Option<(u64, u64, u64)> {
    let state = SHARED.state.get()?;
    let computers: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM hosts").fetch_one(&state.db).await.ok()?;
    let computers = computers.max(0) as u64;
    let online = (state.agents.read().unwrap_or_else(|e| e.into_inner()).len() as u64).min(computers);
    let sessions = state.client_to_agent.read().unwrap_or_else(|e| e.into_inner()).len() as u64;
    Some((computers, online, sessions))
}

/// Tells the service those numbers while the tunnel is up: when one changed,
/// and now and then so that they stay shown. Its owner sees them on the
/// workspace's page at Lunadesk.
async fn report_stats(key: String) {
    let mut said: Option<((u64, u64, u64), std::time::Instant)> = None;
    loop {
        if let Some(now) = stats().await {
            let due = said.is_none_or(|(last, at)| last != now || at.elapsed() >= STATS_REPEAT_EVERY);
            if due {
                let body = json!({ "computers": now.0, "online": now.1, "sessions": now.2 });
                match call(Method::POST, &format!("{}/v1/workspace/stats", service_url()), Some(&key), Some(body)).await {
                    Ok((200, _)) => said = Some((now, std::time::Instant::now())),
                    // An older service has no such call: asked again much later.
                    Ok((404, _)) => tokio::time::sleep(RELAY_REFRESH_EVERY).await,
                    Ok((status, _)) => debug!("Lunadesk: the numbers were not taken ({status})"),
                    Err(e) => debug!("Lunadesk: the numbers were not sent: {e}"),
                }
            }
        }
        tokio::time::sleep(STATS_LOOK_EVERY).await;
    }
}

pub async fn start(db: &sqlx::SqlitePool) {
    let _ = SHARED.db.set(db.clone());
    let saved = saved(db).await;
    let run = want(&saved);
    if run.is_some() {
        info!("Lunadesk: this server is linked ({})", saved.url.as_deref().unwrap_or("no address saved"));
    }
    SHARED.wish.send_replace(run);
    let task = tokio::spawn(supervise());
    *SHARED.supervisor.lock().unwrap_or_else(|e| e.into_inner()) = Some(task);
}

/// Closes the tunnel (server shutdown).
pub fn shutdown() {
    SHARED.wish.send_replace(None);
    for slot in [&SHARED.supervisor, &SHARED.poller] {
        if let Some(task) = slot.lock().unwrap_or_else(|e| e.into_inner()).take() {
            task.abort();
        }
    }
}

// ---- Supervisor -------------------------------------------------------------------

enum Ended {
    Changed,
    Gone,
    Revoked,
    /// The key is good, but the service has suspended the workspace (or blocked
    /// its owner's account): it comes back by itself when that ends.
    Suspended,
    Failed(String),
}

async fn supervise() {
    let mut rx = SHARED.wish.subscribe();
    let mut pause = Duration::from_secs(2);
    loop {
        let run = rx.borrow_and_update().clone();
        let Some(run) = run else {
            set_tunnel(Tunnel::Off);
            if rx.changed().await.is_err() {
                return;
            }
            continue;
        };
        if !matches!(*SHARED.tunnel.lock().unwrap_or_else(|e| e.into_inner()), Tunnel::Reconnecting(_) | Tunnel::Suspended) {
            set_tunnel(Tunnel::Connecting);
        }
        let started = Instant::now();
        match run_once(&run, &mut rx).await {
            Ended::Changed => pause = Duration::from_secs(2),
            Ended::Gone => return,
            Ended::Revoked => {
                warn!("Lunadesk: the service refused this server's key; link it again on the Server page");
                set_tunnel(Tunnel::Revoked);
                set_relay(None);
                if rx.changed().await.is_err() {
                    return;
                }
            }
            Ended::Suspended => {
                if !matches!(*SHARED.tunnel.lock().unwrap_or_else(|e| e.into_inner()), Tunnel::Suspended) {
                    warn!("Lunadesk: the service has suspended this workspace; the address is off until it is resumed there");
                }
                set_tunnel(Tunnel::Suspended);
                set_relay(None);
                tokio::select! {
                    r = rx.changed() => if r.is_err() { return },
                    _ = tokio::time::sleep(SUSPENDED_RETRY) => {}
                }
            }
            Ended::Failed(why) => {
                // A tunnel that held a while is opened again soon; one that
                // keeps failing waits longer each time (at most a minute).
                let was_up = matches!(*SHARED.tunnel.lock().unwrap_or_else(|e| e.into_inner()), Tunnel::Connected);
                pause = if was_up && started.elapsed() > Duration::from_secs(60) { Duration::from_secs(2) } else { (pause * 2).min(Duration::from_secs(60)) };
                info!("Lunadesk: the tunnel is down ({why}); opening it again in {pause:?}");
                set_tunnel(Tunnel::Reconnecting(why.chars().take(300).collect()));
                tokio::select! {
                    r = rx.changed() => if r.is_err() { return },
                    _ = tokio::time::sleep(pause) => {}
                }
            }
        }
    }
}

async fn run_once(run: &Run, rx: &mut watch::Receiver<Option<Run>>) -> Ended {
    let Some(target) = Target::parse(&run.tunnel_url) else { return Ended::Failed("the tunnel address is not valid".into()) };
    let open = async {
        let io = connect(&target).await.map_err(Ended::Failed)?;
        let mut request = run.tunnel_url.as_str().into_client_request().map_err(|e| Ended::Failed(e.to_string()))?;
        let headers = request.headers_mut();
        headers.insert(header::AUTHORIZATION, format!("Bearer {}", run.key).parse().map_err(|_| Ended::Failed("the key is not valid".into()))?);
        headers.insert("x-lunaris-version", env!("CARGO_PKG_VERSION").parse().expect("a version is a header value"));
        match tokio_tungstenite::client_async(request, io).await {
            Ok((ws, _)) => Ok(ws),
            Err(tokio_tungstenite::tungstenite::Error::Http(response)) if response.status() == StatusCode::UNAUTHORIZED => Err(Ended::Revoked),
            Err(tokio_tungstenite::tungstenite::Error::Http(response)) if response.status() == StatusCode::FORBIDDEN => Err(Ended::Suspended),
            Err(tokio_tungstenite::tungstenite::Error::Http(response)) => Err(Ended::Failed(format!("the hub answered {}", response.status()))),
            Err(e) => Err(Ended::Failed(e.to_string())),
        }
    };
    let ws = tokio::select! {
        r = rx.changed() => return if r.is_err() { Ended::Gone } else { Ended::Changed },
        opened = tokio::time::timeout(Duration::from_secs(20), open) => match opened {
            Ok(Ok(ws)) => ws,
            Ok(Err(ended)) => return ended,
            Err(_) => return Ended::Failed("timed out".into()),
        },
    };
    info!("Lunadesk: the tunnel is up");
    set_tunnel(Tunnel::Connected);
    // The service's relays change (one is added, one goes away): read again now and then.
    struct StopWithTunnel(tokio::task::JoinHandle<()>);
    impl Drop for StopWithTunnel {
        fn drop(&mut self) {
            self.0.abort();
        }
    }
    let key = run.key.clone();
    let _relay_refresh = StopWithTunnel(tokio::spawn(async move {
        loop {
            refresh_relay(key.clone()).await;
            tokio::time::sleep(RELAY_REFRESH_EVERY).await;
        }
    }));
    let _stats = StopWithTunnel(tokio::spawn(report_stats(run.key.clone())));

    let mut config = yamux::Config::default();
    config.set_max_num_streams(256);
    let mut conn = yamux::Connection::new(WsIo::new(ws), config, yamux::Mode::Client);
    let drive = poll_fn(|cx| loop {
        match conn.poll_next_inbound(cx) {
            Poll::Ready(Some(Ok(stream))) => {
                tokio::spawn(serve_stream(stream));
            }
            Poll::Ready(Some(Err(e))) => return Poll::Ready(e.to_string()),
            Poll::Ready(None) => return Poll::Ready("closed by the hub".to_string()),
            Poll::Pending => return Poll::Pending,
        }
    });
    tokio::select! {
        r = rx.changed() => if r.is_err() { Ended::Gone } else { Ended::Changed },
        why = drive => Ended::Failed(why),
    }
}

// ---- Linking ------------------------------------------------------------------------

/// A link the service shows in the browser: only ever an http(s) address.
fn safe_link(url: &str) -> Option<String> {
    (url.starts_with("https://") || url.starts_with("http://")).then(|| url.chars().take(300).collect())
}

/// Keeps asking the service until the code is approved, denied or too old.
async fn poll_link(state: Arc<SignalingState>, admin: (String, String), poll_token: String, every: Duration, expires: Instant) {
    let url = format!("{}/v1/link/poll", service_url());
    loop {
        tokio::time::sleep(every).await;
        if Instant::now() >= expires {
            set_link(Link::Expired);
            return;
        }
        let body = match call(Method::POST, &url, None, Some(json!({ "poll_token": poll_token }))).await {
            Ok((200, body)) => body,
            Ok((status, _)) => {
                debug!("Lunadesk: link poll answered {status}");
                continue;
            }
            Err(e) => {
                debug!("Lunadesk: link poll: {e}");
                continue;
            }
        };
        match body["status"].as_str() {
            Some("pending") => continue,
            Some("denied") => return set_link(Link::Denied),
            Some("approved") => {}
            _ => return set_link(Link::Expired),
        }
        let text = |field: &str| body[field].as_str().map(str::to_string).filter(|v| !v.is_empty());
        let (Some(key), Some(workspace), Some(name), Some(tunnel_url)) = (text("key"), text("workspace_id"), text("name"), text("tunnel_url")) else {
            return set_link(Link::Failed("the service's answer was not understood".into()));
        };
        if Target::parse(&tunnel_url).is_none() {
            return set_link(Link::Failed("the service's answer was not understood".into()));
        }
        let address = text("url").and_then(|u| safe_link(&u)).or_else(|| text("hostname").map(|h| format!("https://{h}"))).unwrap_or_default();
        for (k, v) in [(KEY_KEY, &key), (KEY_WORKSPACE, &workspace), (KEY_NAME, &name), (KEY_URL, &address), (KEY_TUNNEL, &tunnel_url)] {
            if let Err(e) = crate::db::set_setting(&state.db, k, v).await {
                warn!("Lunadesk: saving the link: {e}");
                return set_link(Link::Failed("the link could not be saved".into()));
            }
        }
        info!("Lunadesk: linked by {} as {}", admin.1, address);
        state.audit.action(&admin.0, &admin.1, crate::audit::kind::SERVER_SETTINGS, None, json!({ "lunadesk": "linked", "address": address }));
        set_relay(relay_from(&body["relay"]));
        set_link(Link::None);
        SHARED.wish.send_replace(Some(Run { key, tunnel_url }));
        return;
    }
}

fn stop_poller() {
    if let Some(task) = SHARED.poller.lock().unwrap_or_else(|e| e.into_inner()).take() {
        task.abort();
    }
}

async fn status_json(db: &sqlx::SqlitePool) -> Value {
    let saved = saved(db).await;
    let linked = saved.key.is_some();
    let link = SHARED.link.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let tunnel = SHARED.tunnel.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let mut out = json!({
        "service": service_url(),
        "linked": linked,
        "name": saved.name,
        "url": saved.url,
        "workspace": saved.workspace,
        "require_mfa": requires_mfa(db).await,
    });
    // The address as a QR code, for opening it on a phone.
    if let Some(url) = saved.url.as_deref().filter(|_| linked) {
        out["url_qr"] = json!(crate::mfa::qr_data_url(url));
    }
    let (phase, error) = match (&link, linked) {
        (Link::Pending { code, verify_url, expires }, _) => {
            out["code"] = json!(code);
            out["verify_url"] = json!(verify_url);
            out["qr"] = json!(crate::mfa::qr_data_url(verify_url));
            out["expires_in"] = json!(expires.saturating_duration_since(Instant::now()).as_secs());
            ("pending", None)
        }
        (Link::Expired, _) => ("expired", None),
        (Link::Denied, _) => ("denied", None),
        (Link::Failed(why), _) => ("failed", Some(why.clone())),
        (Link::None, false) => ("unlinked", None),
        (Link::None, true) => match tunnel {
            Tunnel::Connected => ("connected", None),
            Tunnel::Reconnecting(why) => ("reconnecting", Some(why)),
            Tunnel::Revoked => ("revoked", None),
            Tunnel::Suspended => ("suspended", None),
            Tunnel::Off | Tunnel::Connecting => ("connecting", None),
        },
    };
    out["phase"] = json!(phase);
    out["error"] = json!(error);
    out
}

// GET /api/admin/server/lunadesk
pub async fn get_status(_admin: crate::auth::AdminUser, State(state): State<Arc<SignalingState>>) -> impl IntoResponse {
    Json(status_json(&state.db).await)
}

// POST /api/admin/server/lunadesk/link: asks the service for a code.
pub async fn start_link(admin: crate::auth::AdminUser, State(state): State<Arc<SignalingState>>) -> impl IntoResponse {
    stop_poller();
    let host = hostname::get().ok().and_then(|h| h.into_string().ok()).unwrap_or_default();
    let asked = call(
        Method::POST,
        &format!("{}/v1/link/start", service_url()),
        None,
        Some(json!({ "hostname": host.chars().take(100).collect::<String>(), "version": env!("CARGO_PKG_VERSION") })),
    )
    .await;
    let body = match asked {
        Ok((200, body)) => body,
        Ok((429, _)) => {
            set_link(Link::Failed("Too many tries; wait a few minutes".into()));
            return Json(status_json(&state.db).await).into_response();
        }
        Ok((status, _)) => {
            set_link(Link::Failed(format!("Lunadesk answered {status}")));
            return Json(status_json(&state.db).await).into_response();
        }
        Err(e) => {
            warn!("Lunadesk: cannot reach {}: {e}", service_url());
            set_link(Link::Failed("Cannot reach Lunadesk from this server".into()));
            return Json(status_json(&state.db).await).into_response();
        }
    };
    let code = body["code"].as_str().unwrap_or_default();
    let verify_url = body["verify_url"].as_str().and_then(safe_link);
    let poll_token = body["poll_token"].as_str().unwrap_or_default();
    let code_ok = (4..=16).contains(&code.len()) && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    let (Some(verify_url), true, false) = (verify_url, code_ok, poll_token.is_empty()) else {
        set_link(Link::Failed("the service's answer was not understood".into()));
        return Json(status_json(&state.db).await).into_response();
    };
    let lifetime = Duration::from_secs(body["expires_in"].as_u64().unwrap_or(300).clamp(30, 900));
    let every = Duration::from_secs(body["interval"].as_u64().unwrap_or(3).clamp(2, 30));
    let expires = Instant::now() + lifetime;
    set_link(Link::Pending { code: code.to_string(), verify_url, expires });
    let task = tokio::spawn(poll_link(state.clone(), (admin.user_id.clone(), admin.username.clone()), poll_token.to_string(), every, expires));
    *SHARED.poller.lock().unwrap_or_else(|e| e.into_inner()) = Some(task);
    Json(status_json(&state.db).await).into_response()
}

// POST /api/admin/server/lunadesk/cancel: forgets a code that is waiting (or its outcome).
pub async fn cancel_link(_admin: crate::auth::AdminUser, State(state): State<Arc<SignalingState>>) -> impl IntoResponse {
    stop_poller();
    set_link(Link::None);
    Json(status_json(&state.db).await)
}

#[derive(serde::Deserialize)]
pub struct RequireMfa {
    on: bool,
}

// POST /api/admin/server/lunadesk/require-mfa: whether sign-ins at the public
// address need two-step sign-in. Sign-ins on this network are not affected.
pub async fn set_require_mfa(admin: crate::auth::AdminUser, State(state): State<Arc<SignalingState>>, Json(body): Json<RequireMfa>) -> impl IntoResponse {
    let before = requires_mfa(&state.db).await;
    if let Err(e) = crate::db::set_setting(&state.db, KEY_REQUIRE_MFA, if body.on { "1" } else { "0" }).await {
        warn!("Lunadesk: require-mfa: {e}");
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "Internal Database Error" }))).into_response();
    }
    if before != body.on {
        info!("Lunadesk: two-step sign-in at the public address turned {} by {}", if body.on { "on" } else { "off" }, admin.username);
        state.audit.action(&admin.user_id, &admin.username, crate::audit::kind::SERVER_SETTINGS, None, json!({ "lunadesk_require_mfa": body.on }));
    }
    Json(status_json(&state.db).await).into_response()
}

// POST /api/admin/server/lunadesk/unlink: the public address turns off at once.
pub async fn unlink(admin: crate::auth::AdminUser, State(state): State<Arc<SignalingState>>) -> impl IntoResponse {
    stop_poller();
    set_link(Link::None);
    set_relay(None);
    SHARED.wish.send_replace(None);
    let before = saved(&state.db).await;
    for key in [KEY_KEY, KEY_WORKSPACE, KEY_NAME, KEY_URL, KEY_TUNNEL] {
        if let Err(e) = crate::db::set_setting(&state.db, key, "").await {
            warn!("Lunadesk: unlink: {e}");
            return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "Internal Database Error" }))).into_response();
        }
    }
    // The service is told so that the key dies there too; without it (no
    // network) the key is still gone from this server.
    if let Some(key) = before.key {
        if let Err(e) = call(Method::POST, &format!("{}/v1/workspace/unlink", service_url()), Some(&key), Some(json!({}))).await {
            warn!("Lunadesk: the service was not told about the unlink: {e}");
        }
    }
    info!("Lunadesk: unlinked by {}", admin.username);
    state.audit.action(&admin.user_id, &admin.username, crate::audit::kind::SERVER_SETTINGS, None, json!({ "lunadesk": "unlinked" }));
    Json(status_json(&state.db).await).into_response()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_address_agents_use_through_the_service() {
        assert_eq!(agent_address_of("https://calm-lake-1234.lunadesk.link").as_deref(), Some("lunadesk://calm-lake-1234.lunadesk.link"));
        assert_eq!(agent_address_of("http://a.localhost:8788/").as_deref(), Some("lunadesk://a.localhost:8788"));
        assert_eq!(agent_address_of("https://a b/"), None);
        assert_eq!(agent_address_of("nothing"), None);
    }

    use super::*;

    #[test]
    fn relay_credentials_are_made_from_the_workspace_key() {
        let relay = relay_from(&json!({ "urls": ["turn:relay.lunadesk.net:3478?transport=udp", "http://not-a-relay", 7], "user": "ws-1.2", "key": "abc_DEF-123" })).unwrap();
        assert_eq!(relay.urls, vec!["turn:relay.lunadesk.net:3478?transport=udp".to_string()]);
        let entry = relay_entry(&relay, 1_800_000_000, "a1b2");
        assert_eq!(entry.username.as_deref(), Some("1800007200:ws-1.2:a1b2"));
        // base64 of a SHA-1 tag.
        assert_eq!(entry.credential.as_ref().unwrap().len(), 28);
        assert_ne!(entry.credential, relay_entry(&relay, 1_800_000_000, "other").credential);

        // Over TCP and TLS too, for viewers whose network lets no UDP out.
        let streams = relay_from(&json!({ "urls": ["turn:a:3478?transport=udp", "turn:b:3478?transport=udp", "turn:c:3478?transport=udp",
            "turn:a:3478?transport=tcp", "turns:a:443?transport=tcp", "turns:b:443?transport=tcp", "turns:c:443?transport=tcp",
            "turn:b:3478?transport=tcp", "turn:c:3478?transport=tcp", "turn:d:3478"], "user": "ws.1", "key": "k" })).unwrap();
        assert_eq!(streams.urls.len(), 9);
        assert!(streams.urls.contains(&"turns:a:443?transport=tcp".to_string()));
        assert!(relay_from(&Value::Null).is_none());
        assert!(relay_from(&json!({ "urls": [], "user": "ws.1", "key": "k" })).is_none());
        assert!(relay_from(&json!({ "urls": ["turn:r:3478"], "user": "ws 1", "key": "k" })).is_none());
        assert!(relay_from(&json!({ "urls": ["turn:r:3478"], "user": "ws.1" })).is_none());
    }

    #[test]
    fn addresses_are_parsed() {
        let t = Target::parse("wss://tunnel.lunadesk.net/v1/tunnel").unwrap();
        assert_eq!((t.tls, t.host.as_str(), t.port, t.path.as_str()), (true, "tunnel.lunadesk.net", 443, "/v1/tunnel"));
        assert_eq!(t.authority(), "tunnel.lunadesk.net");
        let t = Target::parse("http://127.0.0.1:8787").unwrap();
        assert_eq!((t.tls, t.port, t.path.as_str()), (false, 8787, "/"));
        assert_eq!(t.authority(), "127.0.0.1:8787");
        assert_eq!(Target::parse("ws://localhost:8788/v1/tunnel").unwrap().port, 8788);
        for bad in ["ftp://x", "https://", "https://user@host/", "https://host:notaport/", "host/path", "https://ho st/"] {
            assert!(Target::parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn only_web_links_are_shown() {
        assert_eq!(safe_link("https://app.lunadesk.net/link?code=BCDF-GHJK").as_deref(), Some("https://app.lunadesk.net/link?code=BCDF-GHJK"));
        assert!(safe_link("javascript:alert(1)").is_none());
        assert!(safe_link("data:text/html,x").is_none());
    }

    #[test]
    fn requests_through_the_tunnel_are_known_by_their_connection() {
        let port = 47_123;
        let at = |ip: &str| format!("{ip}:{port}").parse::<std::net::SocketAddr>().unwrap();
        assert!(!came_through(at("127.0.0.1"), false));
        assert!(came_through(at("203.0.113.9"), true), "a raw stream, marked by the HTTPS listener");
        HTTP_PEERS.lock().unwrap().insert(port);
        assert!(came_through(at("127.0.0.1"), false));
        assert!(came_through(at("[::ffff:127.0.0.1]"), false));
        assert!(!came_through(at("192.168.1.5"), false), "the same port from another machine");
        HTTP_PEERS.lock().unwrap().remove(&port);
        assert!(!came_through(at("127.0.0.1"), false));
    }

    #[test]
    fn what_runs_needs_a_key_and_an_address() {
        let saved = |key: Option<&str>, tunnel: Option<&str>| Saved { key: key.map(Into::into), workspace: None, name: None, url: None, tunnel_url: tunnel.map(Into::into) };
        assert!(want(&saved(None, Some("wss://t/v1/tunnel"))).is_none());
        assert!(want(&saved(Some("ldk_x"), None)).is_none());
        assert!(want(&saved(Some("ldk_x"), Some("wss://t/v1/tunnel"))).is_some());
    }
}
