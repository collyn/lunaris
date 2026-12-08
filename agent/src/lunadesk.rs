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
        io.write_all(&sent).await.unwrap();
        io.flush().await.unwrap();
        let mut back = vec![0u8; 1000];
        io.read_exact(&mut back).await.unwrap();
        assert_eq!(back, sent[..1000]);
        assert_eq!(server.await.unwrap(), sent);
    }
}
