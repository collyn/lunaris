//! The Lunaris server's own certificate, accepted by its fingerprint.
//!
//! A server on its own HTTPS port with the self-signed certificate it made
//! (server/src/tls.rs) is not trusted by the system. The web page was opened
//! over it (the browser was told to accept it), and the link it makes for
//! this app carries that certificate's SHA-256 (`cert_sha256`, from the
//! server's link ticket). Here the server is accepted when the system
//! trusts its certificate, or when the certificate's SHA-256 is that one;
//! never otherwise (the handshake's signatures are always checked, so the
//! server holds the key). Without it the app refused the server ("UnknownCA")
//! and said the link had expired (2026-11-25).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::WebPkiServerVerifier;
use rustls::crypto::{CryptoProvider, WebPkiSupportedAlgorithms};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, RootCertStore, SignatureScheme};

/// `cert_sha256` of a link: 64 hex digits, as lower case; anything else is
/// not a fingerprint.
pub fn parse_fingerprint(text: &str) -> Option<String> {
    let t = text.trim();
    (t.len() == 64 && t.bytes().all(|b| b.is_ascii_hexdigit())).then(|| t.to_ascii_lowercase())
}

pub fn fingerprint(der: &[u8]) -> String {
    ring::digest::digest(&ring::digest::SHA256, der).as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// The fingerprints links gave, by the server's host and port.
fn pins() -> &'static Mutex<HashMap<(String, u16), String>> {
    static PINS: OnceLock<Mutex<HashMap<(String, u16), String>>> = OnceLock::new();
    PINS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Host (lower case) and port of a server address (`wss://h:p`, `https://h:p`).
fn server_of(url: &str) -> Option<(String, u16)> {
    let u = url::Url::parse(url.trim()).ok()?;
    Some((u.host_str()?.trim_end_matches('.').to_ascii_lowercase(), u.port_or_known_default()?))
}

/// A link to `server` said its certificate's SHA-256 is `pin`: connections
/// to that host and port accept it from now on (for this run of the app).
pub fn remember(server: &str, pin: &str) {
    if let Some(key) = server_of(server) {
        pins().lock().unwrap_or_else(|e| e.into_inner()).insert(key, pin.to_string());
    }
}

/// The fingerprint a link gave for the server of `url`.
pub fn pin_for(url: &str) -> Option<String> {
    let key = server_of(url)?;
    pins().lock().unwrap_or_else(|e| e.into_inner()).get(&key).cloned()
}

/// The fingerprints a person agreed to for the app's own sign-in
/// (account.rs `trust_certificate`, kept in `account.json`), by the server's
/// host and port. A store of its own: a link is text from a web page, and
/// what it says of a server's certificate must never decide whom the
/// sign-in's token is sent to. Nothing a link does writes here, and nothing
/// here changes what a link's own session accepts (`pin_for`).
fn agreed() -> &'static Mutex<HashMap<(String, u16), String>> {
    static AGREED: OnceLock<Mutex<HashMap<(String, u16), String>>> = OnceLock::new();
    AGREED.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The person agreed to the certificate with SHA-256 `pin` for `server`:
/// what carries the app's own sign-in accepts it there from now on.
pub fn agree(server: &str, pin: &str) {
    if let Some(key) = server_of(server) {
        agreed().lock().unwrap_or_else(|e| e.into_inner()).insert(key, pin.to_string());
    }
}

/// The fingerprint a person agreed to for the server of `url`.
pub fn agreed_for(url: &str) -> Option<String> {
    let key = server_of(url)?;
    agreed().lock().unwrap_or_else(|e| e.into_inner()).get(&key).cloned()
}

/// The fingerprint a connection to the server of `url` accepts besides the
/// system's certificates: the one the person agreed to when the connection
/// carries the app's own sign-in (`own_sign_in`), else the one a link gave.
pub fn pin_of(url: &str, own_sign_in: bool) -> Option<String> {
    if own_sign_in {
        agreed_for(url)
    } else {
        pin_for(url)
    }
}

fn through_lunadesk() -> &'static Mutex<std::collections::HashSet<(String, u16)>> {
    static SET: OnceLock<Mutex<std::collections::HashSet<(String, u16)>>> = OnceLock::new();
    SET.get_or_init(Default::default)
}

/// A link said `server` is a Lunaris server's address at Lunadesk
/// (`via=lunadesk`): the service carries the connection, so the app talks to
/// the server through TLS of its own inside it (agent/src/lunadesk.rs), and
/// accepts there only the certificate the link gave. For this run of the app.
pub fn remember_lunadesk(server: &str) {
    if let Some(key) = server_of(server) {
        through_lunadesk().lock().unwrap_or_else(|e| e.into_inner()).insert(key);
    }
}

/// `host:port` at Lunadesk when the server of `url` is reached through it.
pub fn lunadesk_authority(url: &str) -> Option<String> {
    let key = server_of(url)?;
    through_lunadesk().lock().unwrap_or_else(|e| e.into_inner()).contains(&key).then(|| format!("{}:{}", key.0, key.1))
}

/// The two halves of a signaling WebSocket, whatever it runs on.
pub type WsTx = std::pin::Pin<Box<dyn futures_util::Sink<tokio_tungstenite::tungstenite::Message, Error = tokio_tungstenite::tungstenite::Error> + Send>>;
pub type WsRx = std::pin::Pin<Box<dyn futures_util::Stream<Item = Result<tokio_tungstenite::tungstenite::Message, tokio_tungstenite::tungstenite::Error>> + Send>>;

pub fn halves<S>(ws: tokio_tungstenite::WebSocketStream<S>) -> (WsTx, WsRx)
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    let (tx, rx) = futures_util::StreamExt::split(ws);
    (Box::pin(tx), Box::pin(rx))
}

fn provider() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

fn system_roots() -> Option<Arc<RootCertStore>> {
    static ROOTS: OnceLock<Option<Arc<RootCertStore>>> = OnceLock::new();
    ROOTS
        .get_or_init(|| {
            let mut store = RootCertStore::empty();
            store.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
            (!store.is_empty()).then(|| Arc::new(store))
        })
        .clone()
}

/// Trusted by the system, or this exact certificate.
#[derive(Debug)]
struct PinnedVerifier {
    roots: Option<Arc<WebPkiServerVerifier>>,
    algorithms: WebPkiSupportedAlgorithms,
    pin: String,
}

impl ServerCertVerifier for PinnedVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if fingerprint(end_entity.as_ref()) == self.pin {
            return Ok(ServerCertVerified::assertion());
        }
        match &self.roots {
            Some(roots) => roots.verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now),
            None => Err(rustls::Error::InvalidCertificate(rustls::CertificateError::UnknownIssuer)),
        }
    }

    fn verify_tls12_signature(&self, message: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.algorithms)
    }

    fn verify_tls13_signature(&self, message: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

/// A TLS config that accepts the system's trusted certificates and the one
/// with SHA-256 `pin` (lower-case hex, `parse_fingerprint`).
pub fn client_config(pin: &str) -> Result<rustls::ClientConfig, rustls::Error> {
    let provider = provider();
    let roots = system_roots().and_then(|r| WebPkiServerVerifier::builder_with_provider(r, provider.clone()).build().ok());
    let verifier = Arc::new(PinnedVerifier { roots, algorithms: provider.signature_verification_algorithms, pin: pin.to_string() });
    Ok(rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth())
}

/// Opens the signaling WebSocket `url`: through Lunadesk with TLS inside to
/// the server's pinned certificate when a link said so; over TLS that also
/// accepts the certificate a link gave for its server; otherwise as before.
pub async fn connect_ws(url: &str) -> Result<(WsTx, WsRx), tokio_tungstenite::tungstenite::Error> {
    connect_ws_as(url, None).await
}

/// `connect_ws`, saying who connects: `user_agent` is sent as the request's
/// User-Agent (None: no such header, as `connect_ws`). A connection opened
/// with the app's own sign-in needs it (`account::user_agent_for`): the
/// server ends a sign-in used without the User-Agent it was made with.
///
/// With a User-Agent the connection is the app's own sign-in's: it carries
/// the sign-in's token, so it accepts the system's certificates and the one
/// the person agreed to (`agreed_for`), never what a link said (neither its
/// certificate nor its way through Lunadesk).
pub async fn connect_ws_as(url: &str, user_agent: Option<&str>) -> Result<(WsTx, WsRx), tokio_tungstenite::tungstenite::Error> {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let other = |e: String| tokio_tungstenite::tungstenite::Error::Io(std::io::Error::other(e));
    // The request `url` stands for, with the User-Agent when one is given.
    let request_for = |url: &str| -> Result<tokio_tungstenite::tungstenite::handshake::client::Request, tokio_tungstenite::tungstenite::Error> {
        let mut request = url.into_client_request()?;
        if let Some(agent) = user_agent {
            let value = tokio_tungstenite::tungstenite::http::HeaderValue::from_str(agent).map_err(|e| other(e.to_string()))?;
            request.headers_mut().insert(tokio_tungstenite::tungstenite::http::header::USER_AGENT, value);
        }
        Ok(request)
    };
    let own_sign_in = user_agent.is_some();
    if let Some(authority) = lunadesk_authority(url).filter(|_| !own_sign_in) {
        let pin = pin_for(url).ok_or_else(|| other("no certificate is known for the server".into()))?;
        let stream = agent::lunadesk::connect_pinned(&authority, &pin).await.map_err(other)?;
        // Inside, the request names the server as wss:// whatever the link's scheme.
        let parsed = url::Url::parse(url).map_err(|e| other(e.to_string()))?;
        let inner = format!("wss://{}{}{}", authority, parsed.path(), parsed.query().map(|q| format!("?{q}")).unwrap_or_default());
        return Ok(halves(tokio_tungstenite::client_async(request_for(&inner)?, stream).await?.0));
    }
    match pin_of(url, own_sign_in) {
        Some(pin) if url.starts_with("wss://") => {
            let config = client_config(&pin).map_err(|e| tokio_tungstenite::tungstenite::Error::Io(std::io::Error::other(e)))?;
            let connector = tokio_tungstenite::Connector::Rustls(Arc::new(config));
            Ok(halves(tokio_tungstenite::connect_async_tls_with_config(request_for(url)?, None, false, Some(connector)).await?.0))
        }
        _ => Ok(halves(tokio_tungstenite::connect_async(request_for(url)?).await?.0)),
    }
}

/// POSTs `body` (JSON) to `https://host:port/path` over TLS that also accepts
/// the certificate `pin`; answers the status and the body. A small
/// HTTP/1.1 request of its own: the HTTP client the app uses elsewhere
/// cannot accept one certificate by its fingerprint.
pub async fn post_json(host: &str, port: u16, path: &str, pin: &str, body: &serde_json::Value, timeout: std::time::Duration) -> Result<(u16, serde_json::Value), String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let work = async {
        let mut tls: Box<dyn agent::lunadesk::Io> = match lunadesk_authority(&format!("https://{host}:{port}")) {
            // Through Lunadesk: TLS inside the tunnel, this certificate only.
            Some(authority) => agent::lunadesk::connect_pinned(&authority, pin).await?,
            None => {
                let config = client_config(pin).map_err(|e| e.to_string())?;
                let name_text = host.trim_start_matches('[').trim_end_matches(']').to_string();
                let server_name = ServerName::try_from(name_text).map_err(|e| e.to_string())?;
                let tcp = tokio::net::TcpStream::connect((host.trim_start_matches('[').trim_end_matches(']'), port)).await.map_err(|e| e.to_string())?;
                Box::new(tokio_rustls::TlsConnector::from(Arc::new(config)).connect(server_name, tcp).await.map_err(|e| e.to_string())?)
            }
        };
        let body = body.to_string();
        let request = format!(
            "POST {path} HTTP/1.1\r\nHost: {host}:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\nUser-Agent: lunaris-client\r\n\r\n{body}",
            body.len()
        );
        tls.write_all(request.as_bytes()).await.map_err(|e| e.to_string())?;
        let mut answer = Vec::new();
        // The server may end TLS without close_notify: what came is enough.
        let _ = tls.take(1024 * 1024).read_to_end(&mut answer).await;
        parse_response(&answer)
    };
    tokio::time::timeout(timeout, work).await.map_err(|_| "timed out".to_string())?
}

/// The status and the JSON body of an HTTP/1.1 answer (a whole body, or a
/// chunked one).
fn parse_response(answer: &[u8]) -> Result<(u16, serde_json::Value), String> {
    let split = answer.windows(4).position(|w| w == b"\r\n\r\n").ok_or("no answer")?;
    let head = std::str::from_utf8(&answer[..split]).map_err(|_| "not HTTP")?;
    let status: u16 = head.split(' ').nth(1).and_then(|s| s.parse().ok()).ok_or("not HTTP")?;
    let chunked = head.lines().any(|l| l.to_ascii_lowercase().starts_with("transfer-encoding:") && l.to_ascii_lowercase().contains("chunked"));
    let raw = &answer[split + 4..];
    let body = if chunked {
        let mut out = Vec::new();
        let mut rest = raw;
        loop {
            let line_end = rest.windows(2).position(|w| w == b"\r\n").ok_or("bad chunk")?;
            let size = usize::from_str_radix(std::str::from_utf8(&rest[..line_end]).map_err(|_| "bad chunk")?.split(';').next().unwrap_or("").trim(), 16)
                .map_err(|_| "bad chunk")?;
            rest = &rest[line_end + 2..];
            if size == 0 || rest.len() < size {
                break;
            }
            out.extend_from_slice(&rest[..size]);
            rest = &rest[(size + 2).min(rest.len())..];
        }
        out
    } else {
        raw.to_vec()
    };
    Ok((status, serde_json::from_slice(&body).unwrap_or(serde_json::Value::Null)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The head of the request `connect_ws_as` sends for a plain `ws://`
    /// server (which then hangs up: the connection itself fails).
    async fn head_sent(user_agent: Option<&str>) -> String {
        use tokio::io::AsyncReadExt;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}/ws/client?token=t&name=n", listener.local_addr().unwrap());
        let served = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut head = Vec::new();
            let mut buf = [0u8; 2048];
            while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                match socket.read(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => head.extend_from_slice(&buf[..n]),
                }
            }
            String::from_utf8_lossy(&head).to_string()
        });
        assert!(connect_ws_as(&url, user_agent).await.is_err());
        served.await.unwrap()
    }

    /// The server ends a sign-in whose token comes without the User-Agent
    /// it was made with (server/src/signaling.rs `client_ws_handler`): the
    /// app's own sign-in says who it is; a link's connection stays as it was.
    /// A link is text from a web page: the certificate it names holds for
    /// its own session only, and the one a person agreed to for the app's
    /// sign-in is not replaced by it, nor replaces it.
    #[test]
    fn a_links_certificate_and_the_one_agreed_to_are_kept_apart() {
        let (link, agreed) = ("a".repeat(64), "b".repeat(64));
        let server = "wss://apart.example:8443";
        // A link names a certificate for the server the app is signed in to.
        remember(server, &link);
        assert_eq!(pin_of("wss://apart.example:8443/ws/client?token=t", false), Some(link.clone()));
        assert_eq!(pin_of("wss://apart.example:8443/ws/client?token=t", true), None, "the sign-in's connection takes the system's certificates only");
        assert_eq!(agreed_for("https://apart.example:8443"), None);
        // The person agreed to one (now, or in a run before: account.json).
        agree("https://apart.example:8443", &agreed);
        assert_eq!(pin_of(server, true), Some(agreed.clone()));
        assert_eq!(pin_for(server), Some(link.clone()), "the link's own session keeps the link's certificate");
        // A later link changes nothing for the sign-in.
        remember(server, &"c".repeat(64));
        assert_eq!(pin_of(server, true), Some(agreed));
        // Another port is another server.
        assert_eq!(pin_of("wss://apart.example:9443", true), None);
    }

    #[tokio::test]
    async fn a_sign_ins_websocket_says_who_connects() {
        let head = head_sent(Some("Lunaris/1.2.3 (Linux)")).await;
        assert!(head.starts_with("GET /ws/client?token=t&name=n HTTP/1.1\r\n"), "{head}");
        assert!(head.to_ascii_lowercase().contains("\r\nuser-agent: lunaris/1.2.3 (linux)\r\n"), "{head}");
        assert!(head.to_ascii_lowercase().contains("\r\nupgrade: websocket\r\n"), "{head}");

        let head = head_sent(None).await;
        assert!(head.starts_with("GET /ws/client?token=t&name=n HTTP/1.1\r\n"), "{head}");
        assert!(!head.to_ascii_lowercase().contains("user-agent"), "{head}");
        assert!(head.to_ascii_lowercase().contains("\r\nupgrade: websocket\r\n"), "{head}");
    }

    /// Against a running Lunadesk and a Lunaris server linked to it:
    /// `LUNADESK_LIVE=ws://<name>.localhost:<hub port>` and
    /// `LUNADESK_LIVE_PIN=<the server certificate's SHA-256>`.
    #[tokio::test]
    #[ignore]
    async fn live_through_lunadesk() {
        let server = std::env::var("LUNADESK_LIVE").expect("LUNADESK_LIVE");
        let pin = parse_fingerprint(&std::env::var("LUNADESK_LIVE_PIN").expect("LUNADESK_LIVE_PIN")).expect("a fingerprint");
        let (host, port) = server_of(&server).unwrap();
        remember_lunadesk(&server);

        // The right certificate: the server itself answers, inside the tunnel.
        remember(&server, &pin);
        let (status, body) = post_json(&host, port, "/api/links/redeem", &pin, &serde_json::json!({ "ticket": "lt_nothing" }), std::time::Duration::from_secs(10)).await.expect("an answer from the server");
        println!("redeem: {status} {body}");
        assert!((400..500).contains(&status), "the server refuses a ticket it never made: {status}");
        match connect_ws(&format!("{server}/ws/client?token=nothing")).await {
            Err(tokio_tungstenite::tungstenite::Error::Http(answer)) => {
                println!("ws: {}", answer.status());
                assert!(answer.status().is_client_error());
            }
            Err(e) => panic!("the server should have answered: {e}"),
            Ok(_) => panic!("a made-up token was let in"),
        }

        // Another certificate: nothing is sent.
        let wrong = "ab".repeat(32);
        let refused = post_json(&host, port, "/api/links/redeem", &wrong, &serde_json::json!({ "ticket": "lt_nothing" }), std::time::Duration::from_secs(10)).await;
        println!("wrong pin: {refused:?}");
        assert!(refused.is_err_and(|e| e.contains("intercepted")));
    }

    #[test]
    fn a_server_reached_through_lunadesk_is_remembered_by_host_and_port() {
        assert_eq!(lunadesk_authority("wss://calm-lake-1.lunadesk.example/ws/client"), None);
        remember_lunadesk("wss://Calm-Lake-1.lunadesk.example");
        assert_eq!(lunadesk_authority("wss://calm-lake-1.lunadesk.example/ws/client?token=x").as_deref(), Some("calm-lake-1.lunadesk.example:443"));
        assert_eq!(lunadesk_authority("https://calm-lake-1.lunadesk.example:443/api/links/redeem").as_deref(), Some("calm-lake-1.lunadesk.example:443"));
        assert_eq!(lunadesk_authority("wss://other.lunadesk.example/ws/client"), None);
        // On one machine the page is plain http: the port tells the hub apart.
        remember_lunadesk("ws://a.localhost:8788");
        assert_eq!(lunadesk_authority("http://a.localhost:8788/api/links/redeem").as_deref(), Some("a.localhost:8788"));
    }

    #[test]
    fn a_fingerprint_is_64_hex_digits() {
        let f = "AB".repeat(32);
        assert_eq!(parse_fingerprint(&f), Some("ab".repeat(32)));
        assert_eq!(parse_fingerprint(&format!(" {} ", "0f".repeat(32))), Some("0f".repeat(32)));
        for bad in ["", "ab", &"zz".repeat(32), &"ab".repeat(33), &format!("{}:", "a".repeat(63))] {
            assert_eq!(parse_fingerprint(bad), None, "{bad}");
        }
        assert_eq!(fingerprint(b"cert").len(), 64);
    }

    #[test]
    fn a_fingerprint_holds_for_its_server_only() {
        remember("wss://Srv.Example:8443", &"ab".repeat(32));
        assert_eq!(pin_for("https://srv.example:8443/api/links/redeem"), Some("ab".repeat(32)));
        assert_eq!(pin_for("wss://srv.example:8443/ws/client?token=x"), Some("ab".repeat(32)));
        assert_eq!(pin_for("wss://srv.example:9443/ws/client"), None, "another port");
        assert_eq!(pin_for("wss://other.example:8443/ws/client"), None, "another host");
    }

    #[test]
    fn answers_are_read_whole_or_chunked() {
        let whole = b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 15\r\n\r\n{\"token\":\"abc\"}";
        assert_eq!(parse_response(whole).unwrap(), (200, serde_json::json!({ "token": "abc" })));
        let chunked = b"HTTP/1.1 401 Unauthorized\r\ntransfer-encoding: chunked\r\n\r\n7\r\n{\"error\r\n8\r\n\":\"x\"}  \r\n0\r\n\r\n";
        assert_eq!(parse_response(chunked).unwrap(), (401, serde_json::json!({ "error": "x" })));
        assert!(parse_response(b"garbage").is_err());
    }

    /// Against a server with a self-signed certificate (the test's own):
    /// refused without the pin, accepted with it, refused with another.
    #[tokio::test]
    async fn the_pinned_certificate_is_accepted_and_no_other() {
        let rcgen::CertifiedKey { cert, signing_key } = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
        let der = cert.der().to_vec();
        let key = rustls::pki_types::PrivateKeyDer::try_from(signing_key.serialize_der()).unwrap();
        let server_config = rustls::ServerConfig::builder_with_provider(provider())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![CertificateDer::from(der.clone())], key)
            .unwrap();
        let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(server_config));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            loop {
                let (tcp, _) = listener.accept().await.unwrap();
                let acceptor = acceptor.clone();
                tokio::spawn(async move {
                    let Ok(mut tls) = acceptor.accept(tcp).await else { return };
                    let mut buf = vec![0u8; 4096];
                    let _ = tls.read(&mut buf).await;
                    let body = "{\"token\":\"t1\"}";
                    let _ = tls.write_all(format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n{body}", body.len()).as_bytes()).await;
                    let _ = tls.shutdown().await;
                });
            }
        });
        let pin = fingerprint(&der);
        let body = serde_json::json!({ "ticket": "x" });
        let t = std::time::Duration::from_secs(5);
        let ok = post_json("localhost", port, "/api/links/redeem", &pin, &body, t).await.unwrap();
        assert_eq!(ok, (200, serde_json::json!({ "token": "t1" })));
        let other = fingerprint(b"another certificate");
        assert!(post_json("localhost", port, "/api/links/redeem", &other, &body, t).await.is_err());
    }
}
