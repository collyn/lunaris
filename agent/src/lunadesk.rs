//! Reaching a Lunaris server through Lunadesk (`lunadesk://<name>.lunadesk.link`).
//!
//! The service carries the connection, so it must not be able to read or
//! change it: the agent opens a WebSocket to the workspace's address
//! (`/_raw`) and runs a second TLS session inside it, with the server itself,
//! accepted only with the server's own certificate as pinned in the config
//! (a join code carries it). A certificate that the system's roots would
//! accept for the name is not enough here: whoever runs the name could get
//! one. With no pin, nothing is sent.

use std::io;
use std::pin::Pin;
use std::task::{ready, Context, Poll};

use bytes::{Buf, Bytes};
use futures_util::{Sink, Stream};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::WebSocketStream;

pub(crate) const SCHEME: &str = "lunadesk://";

/// The authority (`host[:port]`) of a `lunadesk://` address.
pub(crate) fn authority(url: &str) -> Option<&str> {
    let rest = url.trim().strip_prefix(SCHEME)?;
    Some(rest.split(['/', '?', '#']).next().unwrap_or_default()).filter(|a| !a.is_empty())
}

/// Whether the outer WebSocket is plain: only to a service on this computer
/// (`*.localhost`, a loopback address), which is how the service is tried
/// out. What is inside is the same pinned TLS either way.
pub(crate) fn outer_plain(host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    host == "localhost" || host.ends_with(".localhost") || host.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// The address of the WebSocket that carries the bytes.
pub(crate) fn raw_url(authority: &str) -> String {
    let host = authority.rsplit_once(':').map(|(h, _)| h).unwrap_or(authority);
    format!("{}://{}/_raw", if outer_plain(host) { "ws" } else { "wss" }, authority)
}

/// The address named in the requests made inside (the server's own
/// `/ws/agent`), for a `lunadesk://` address; None for any other.
pub(crate) fn inner_url(url: &str) -> Option<String> {
    authority(url).map(|a| format!("wss://{a}"))
}

/// The header in which the service says where a renamed workspace is now.
const MOVED_HEADER: &str = "x-lunadesk-moved";

/// The workspace at `authority` was renamed: the authority it has now, as
/// the service's answer to the WebSocket request says (`308` with
/// `x-lunadesk-moved`). Only another name in the same domain and on the same
/// port counts; and whoever is there is still accepted only with the
/// server's pinned certificate, so this cannot lead to another server.
pub(crate) fn moved_to(error: &tokio_tungstenite::tungstenite::Error, authority: &str) -> Option<String> {
    let tokio_tungstenite::tungstenite::Error::Http(answer) = error else { return None };
    if answer.status().as_u16() != 308 {
        return None;
    }
    moved_within(answer.headers().get(MOVED_HEADER)?.to_str().ok()?, authority)
}

fn moved_within(to: &str, authority: &str) -> Option<String> {
    let to = to.trim().to_ascii_lowercase();
    let authority = authority.to_ascii_lowercase();
    let (name, domain) = to.split_once('.')?;
    let (_, old_domain) = authority.split_once('.')?;
    let named = !name.is_empty() && name.len() <= 64 && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    (named && domain == old_domain && to != authority).then_some(to)
}

/// `urls` with the `lunadesk://` address of `old` (an authority) replaced by
/// that of `new`; whether any was.
pub(crate) fn renamed(urls: &mut [&mut String], old: &str, new: &str) -> bool {
    let mut any = false;
    for url in urls.iter_mut() {
        if authority(url).is_some_and(|a| a.eq_ignore_ascii_case(old)) {
            **url = format!("{SCHEME}{new}");
            any = true;
        }
    }
    any
}

/// A WebSocket as a stream of bytes: each write is one binary message, and
/// the binary messages received are read in order.
pub(crate) struct WsBytes<S> {
    ws: WebSocketStream<S>,
    pending: Bytes,
}

impl<S> WsBytes<S> {
    pub(crate) fn new(ws: WebSocketStream<S>) -> Self {
        WsBytes { ws, pending: Bytes::new() }
    }
}

fn other(e: tokio_tungstenite::tungstenite::Error) -> io::Error {
    io::Error::other(e)
}

impl<S: AsyncRead + AsyncWrite + Unpin> AsyncRead for WsBytes<S> {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        loop {
            if !self.pending.is_empty() {
                let n = self.pending.len().min(buf.remaining());
                buf.put_slice(&self.pending[..n]);
                self.pending.advance(n);
                return Poll::Ready(Ok(()));
            }
            match ready!(Pin::new(&mut self.ws).poll_next(cx)) {
                Some(Ok(Message::Binary(bytes))) => self.pending = bytes,
                // Pings are answered by the WebSocket itself; text means nothing here.
                Some(Ok(Message::Close(_))) | None => return Poll::Ready(Ok(())),
                Some(Ok(_)) => {}
                Some(Err(e)) => return Poll::Ready(Err(other(e))),
            }
        }
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> AsyncWrite for WsBytes<S> {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        ready!(Pin::new(&mut self.ws).poll_ready(cx)).map_err(other)?;
        // Well under the service's limit for one message.
        let n = buf.len().min(64 * 1024);
        Pin::new(&mut self.ws).start_send(Message::Binary(Bytes::copy_from_slice(&buf[..n]))).map_err(other)?;
        // Sent on at once, as a TCP socket does: a writer that then waits
        // for the answer without flushing would wait for ever.
        if let Poll::Ready(Err(e)) = Pin::new(&mut self.ws).poll_flush(cx) {
            return Poll::Ready(Err(other(e)));
        }
        Poll::Ready(Ok(n))
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.ws).poll_flush(cx).map_err(other)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.ws).poll_close(cx).map_err(other)
    }
}

/// Whether the certificate the server showed inside is the pinned one.
pub(crate) fn pin_matches(pinned: &str, fingerprint: &str) -> bool {
    let pinned = pinned.trim();
    !pinned.is_empty() && pinned.eq_ignore_ascii_case(fingerprint)
}

/// The stream of a connection made through Lunadesk.
pub trait Io: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Io for T {}

/// SHA-256 of a certificate, lower-case hex.
pub fn fingerprint(der: &[u8]) -> String {
    crate::pairing::to_hex(ring::digest::digest(&ring::digest::SHA256, der).as_ref())
}

/// Accepts exactly one certificate, by its SHA-256. Nothing else: not what
/// the system's roots would accept for the name.
#[derive(Debug)]
struct OnlyPinned {
    pin: String,
    algorithms: rustls::crypto::WebPkiSupportedAlgorithms,
}

impl rustls::client::danger::ServerCertVerifier for OnlyPinned {
    fn verify_server_cert(
        &self,
        end_entity: &rustls::pki_types::CertificateDer<'_>,
        _intermediates: &[rustls::pki_types::CertificateDer<'_>],
        _server_name: &rustls::pki_types::ServerName<'_>,
        _ocsp_response: &[u8],
        _now: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        if pin_matches(&self.pin, &fingerprint(end_entity.as_ref())) {
            Ok(rustls::client::danger::ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::InvalidCertificate(rustls::CertificateError::ApplicationVerificationFailure))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

/// A connection to the Lunaris server behind the workspace address
/// `authority` (`host[:port]`), for the desktop app: a WebSocket to `/_raw`
/// there, and inside it TLS with the server itself, which must show the
/// certificate with SHA-256 `pin`. What is written to the stream is read by
/// that server only.
pub async fn connect_pinned(authority: &str, pin: &str) -> Result<Box<dyn Io>, String> {
    if pin.trim().is_empty() {
        return Err("no certificate is known for the server: not connecting through Lunadesk".into());
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().map_err(|_| format!("bad address {authority}"))?),
        None => (authority, if outer_plain(authority) { 80 } else { 443 }),
    };
    let tcp = tokio::net::TcpStream::connect((host, port)).await.map_err(|e| format!("{authority}: {e}"))?;
    let _ = tcp.set_nodelay(true);
    let (ws, _) = tokio_tungstenite::client_async_tls(raw_url(authority), tcp)
        .await
        .map_err(|e| format!("Lunadesk does not carry the connection to {authority}: {e}"))?;
    let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
    let verifier = std::sync::Arc::new(OnlyPinned { pin: pin.trim().to_string(), algorithms: provider.signature_verification_algorithms });
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth();
    let name = rustls::pki_types::ServerName::try_from(host.to_string()).map_err(|e| format!("bad host name {host}: {e}"))?;
    let stream = tokio_rustls::TlsConnector::from(std::sync::Arc::new(config))
        .connect(name, WsBytes::new(ws))
        .await
        .map_err(|e| format!("the server behind {authority} did not show its own certificate ({e}): not connecting, the connection may be intercepted"))?;
    Ok(Box::new(stream))
}

/// The addresses to join with when the server says it is reached through
/// Lunadesk (`install.lunadesk`): its `lunadesk://` address last, and in
/// place of the workspace's own https address, so that the agent's
/// connection is encrypted to the server itself. With the certificate to
/// pin for it.
pub(crate) fn joined_through(servers: &mut Vec<String>, cert: &mut Option<String>, install: Option<&serde_json::Value>) {
    let Some(via) = install.and_then(|i| i.get("lunadesk")) else { return };
    let (Some(address), Some(pin)) = (via.get("address").and_then(|a| a.as_str()), via.get("cert_sha256").and_then(|c| c.as_str())) else { return };
    let Some(authority) = authority(address).filter(|a| a.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | ':'))) else { return };
    if pin.len() != 64 || !pin.chars().all(|c| c.is_ascii_hexdigit()) {
        return;
    }
    // A pin from the connection signed in on is the server's own: it stays.
    if cert.as_deref().is_some_and(|c| !c.eq_ignore_ascii_case(pin)) {
        return;
    }
    servers.retain(|s| s.trim_end_matches('/') != format!("https://{authority}") && s.trim_end_matches('/') != format!("http://{authority}"));
    servers.push(format!("{SCHEME}{authority}"));
    *cert = Some(pin.to_string());
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[test]
    fn addresses() {
        assert_eq!(authority("lunadesk://calm-lake-1234.lunadesk.link"), Some("calm-lake-1234.lunadesk.link"));
        assert_eq!(authority("lunadesk://a.localhost:8788/"), Some("a.localhost:8788"));
        assert_eq!(authority("wss://a.example"), None);
        assert_eq!(authority("lunadesk://"), None);
        assert_eq!(raw_url("calm-lake-1234.lunadesk.link"), "wss://calm-lake-1234.lunadesk.link/_raw");
        assert_eq!(raw_url("a.localhost:8788"), "ws://a.localhost:8788/_raw");
        assert_eq!(raw_url("127.0.0.1:8788"), "ws://127.0.0.1:8788/_raw");
        // A name that only looks local goes out encrypted.
        assert_eq!(raw_url("localhost.example.com"), "wss://localhost.example.com/_raw");
        assert_eq!(inner_url("lunadesk://a.lunadesk.link").as_deref(), Some("wss://a.lunadesk.link"));
        assert_eq!(inner_url("wss://a.lunadesk.link"), None);
    }

    #[test]
    fn only_the_pinned_certificate() {
        let fp = "ab".repeat(32);
        assert!(pin_matches(&fp, &fp));
        assert!(pin_matches(&fp.to_uppercase(), &fp));
        assert!(!pin_matches("", &fp), "no pin: nothing is trusted, not even on first use");
        assert!(!pin_matches(&"cd".repeat(32), &fp));
    }

    #[test]
    fn signing_in_at_the_workspace_address_joins_through_the_tunnel() {
        let pin = "ab".repeat(32);
        let install = serde_json::json!({ "lunadesk": { "address": "lunadesk://calm-lake-1234.lunadesk.link", "cert_sha256": pin } });
        // Signed in at the public address (a certificate the system trusts: none pinned).
        let (mut servers, mut cert) = (vec!["https://calm-lake-1234.lunadesk.link".to_string()], None);
        joined_through(&mut servers, &mut cert, Some(&install));
        assert_eq!(servers, ["lunadesk://calm-lake-1234.lunadesk.link"]);
        assert_eq!(cert.as_deref(), Some(pin.as_str()));
        // Signed in at the server's own address: that one first, the tunnel after it.
        let (mut servers, mut cert) = (vec!["https://192.168.1.5:8443".to_string()], Some(pin.to_uppercase()));
        joined_through(&mut servers, &mut cert, Some(&install));
        assert_eq!(servers, ["https://192.168.1.5:8443", "lunadesk://calm-lake-1234.lunadesk.link"]);
        // Another certificate was pinned on the way in: the tunnel is not added.
        let (mut servers, mut cert) = (vec!["https://192.168.1.5:8443".to_string()], Some("cd".repeat(32)));
        joined_through(&mut servers, &mut cert, Some(&install));
        assert_eq!(servers, ["https://192.168.1.5:8443"]);
        // Nothing said, or said badly: as before.
        for bad in [serde_json::json!({}), serde_json::json!({ "lunadesk": { "address": "https://x", "cert_sha256": pin } }), serde_json::json!({ "lunadesk": { "address": "lunadesk://a b", "cert_sha256": pin } }), serde_json::json!({ "lunadesk": { "address": "lunadesk://a.example", "cert_sha256": "zz" } })] {
            let (mut servers, mut cert) = (vec!["https://a.example".to_string()], None);
            joined_through(&mut servers, &mut cert, Some(&bad));
            assert_eq!((servers.len(), cert), (1, None), "{bad}");
        }
    }

    #[test]
    fn a_renamed_workspace_is_followed_within_its_domain_only() {
        assert_eq!(moved_within("shop.lunadesk.link", "calm-lake-1.lunadesk.link").as_deref(), Some("shop.lunadesk.link"));
        assert_eq!(moved_within("Shop.localhost:8788", "a.localhost:8788").as_deref(), Some("shop.localhost:8788"));
        for (to, from) in [
            ("shop.evil.example", "a.lunadesk.link"),
            ("shop.lunadesk.link:444", "a.lunadesk.link"),
            ("shop.localhost:8789", "a.localhost:8788"),
            ("a.lunadesk.link", "a.lunadesk.link"),
            ("x.y.lunadesk.link", "a.lunadesk.link"),
            ("sh_op.lunadesk.link", "a.lunadesk.link"),
            (".lunadesk.link", "a.lunadesk.link"),
            ("lunadesk.link", "a.lunadesk.link"),
            ("shop.lunadesk.link/x", "a.lunadesk.link"),
            ("", "a.lunadesk.link"),
        ] {
            assert_eq!(moved_within(to, from), None, "{to} from {from}");
        }
    }

    #[test]
    fn the_saved_addresses_follow_the_new_name() {
        let (mut first, mut second, mut third) = ("lunadesk://Old.lunadesk.link".to_string(), "wss://192.168.1.5:8443".to_string(), "wss://old.lunadesk.link".to_string());
        assert!(renamed(&mut [&mut first, &mut second, &mut third], "old.lunadesk.link", "shop.lunadesk.link"));
        assert_eq!((first.as_str(), second.as_str(), third.as_str()), ("lunadesk://shop.lunadesk.link", "wss://192.168.1.5:8443", "wss://old.lunadesk.link"));
        assert!(!renamed(&mut [&mut second], "old.lunadesk.link", "shop.lunadesk.link"));
    }

    #[tokio::test]
    async fn bytes_cross_a_websocket_in_order() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (tcp, _) = listener.accept().await.unwrap();
            let mut io = WsBytes::new(tokio_tungstenite::accept_async(tcp).await.unwrap());
            let mut got = vec![0u8; 200_000];
            io.read_exact(&mut got).await.unwrap();
            io.write_all(&got[..1000]).await.unwrap();
            io.flush().await.unwrap();
            got
        });
        let (ws, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/_raw")).await.unwrap();
        let mut io = WsBytes::new(ws);
        let sent: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        // No flush: what is written leaves by itself.
        io.write_all(&sent).await.unwrap();
        let mut back = vec![0u8; 1000];
        io.read_exact(&mut back).await.unwrap();
        assert_eq!(back, sent[..1000]);
        assert_eq!(server.await.unwrap(), sent);
    }
}
