//! The app's own sign-in to a Lunaris server: the address a person types,
//! signing in with a password (and the second step) or with a code approved
//! on another device, checking and ending that sign-in, and keeping it in
//! the app's private files. No Qt here: home_bridge.rs shows it.
//!
//! The server takes the sign-in token as `Authorization: Bearer …`
//! (server/src/auth.rs) and ties a sign-in to the program that made it by
//! its User-Agent (server/src/sessions.rs `judge`): a request with the token
//! and another User-Agent ENDS the sign-in. Every request with the token
//! therefore goes through `SignedIn::request` (or sends `user_agent()`).
//!
//! A server with a certificate the system does not trust (its own
//! self-signed one, server/src/tls.rs) is accepted by the certificate's
//! SHA-256, and never otherwise. Nothing is sent to such a server before a
//! person agreed to that certificate: the error says its fingerprint,
//! `trust_certificate` accepts it, and the saved sign-in keeps it for the
//! next start. Only what a person agreed to counts here (server_cert.rs
//! `agree`): the certificate a `lunaris://` link names is for that link's
//! session, and never decides whom the sign-in's token goes to.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::WebPkiSupportedAlgorithms;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub use reqwest::Method;

/// How long one request may take.
const TIMEOUT: Duration = Duration::from_secs(15);
/// How long one address is tried while looking for the server.
const FIND_TIMEOUT: Duration = Duration::from_secs(6);
/// The longest answer read over a pinned connection.
const MAX_ANSWER: u64 = 16 * 1024 * 1024;
/// The saved sign-in, beside `client_config.json` (never that name: the
/// file of that name is an old sign-in that deeplink.rs deletes at start).
const FILE: &str = "account.json";
/// The server's ports when none was typed (server/src/tls.rs, main.rs).
const HTTPS_PORT: u16 = 8443;
const HTTP_PORT: u16 = 8090;

/// What went wrong, for code; `AccountError::message` is for the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// What was typed is not a server address.
    BadAddress,
    /// No answer: wrong address, server off, no network.
    Unreachable,
    /// The server's certificate is not trusted (`AccountError::cert_sha256`
    /// holds its fingerprint when it could be read).
    CertificateNotTrusted,
    /// Something answers there, but not a Lunaris server.
    NotLunaris,
    /// The server was found over plain HTTP only, at an address typed
    /// without `http://`: nothing is sent before the person agreed
    /// (`AccountError::server` is the server).
    NotEncrypted,
    WrongPassword,
    /// The second step's code (or recovery code) was wrong.
    WrongCode,
    /// The second step took too long: start again with the password.
    SignInExpired,
    /// The server asks for two-step sign-in at its public address and the
    /// account has none (the message is the server's own explanation).
    TwoStepRequired,
    TooManyAttempts,
    /// The saved sign-in is no longer good (ended, expired, account off).
    NotSignedIn,
    /// The server failed or answered something unexpected.
    Server,
    /// The sign-in could not be written to this computer.
    Storage,
}

/// A short English sentence for the person, and what it is for code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountError {
    pub kind: ErrorKind,
    pub message: String,
    /// `CertificateNotTrusted`: the SHA-256 of the certificate the server
    /// showed (64 hex digits), to accept with `trust_certificate`.
    pub cert_sha256: Option<String>,
    /// `CertificateNotTrusted`, `NotEncrypted`: the server it is about, as a
    /// base URL (the address typed may stand for several: `normalize_address`).
    pub server: Option<String>,
}

impl AccountError {
    fn new(kind: ErrorKind, message: &str) -> Self {
        AccountError { kind, message: message.to_string(), cert_sha256: None, server: None }
    }

    /// The server (a base URL) the error is about.
    fn at(mut self, base_url: &str) -> Self {
        self.server = Some(base_url.to_string());
        self
    }

    fn bad_address() -> Self {
        Self::new(ErrorKind::BadAddress, "This is not a server address. Type it like 192.168.1.5:8090 or https://lunaris.example.com.")
    }

    fn unreachable() -> Self {
        Self::new(ErrorKind::Unreachable, "The server cannot be reached. Check the address and the network.")
    }

    fn not_trusted(cert_sha256: Option<String>) -> Self {
        AccountError { kind: ErrorKind::CertificateNotTrusted, message: "The server's certificate is not trusted.".into(), cert_sha256, server: None }
    }

    /// The server at `base_url` answers over plain HTTP only.
    pub fn not_encrypted(base_url: &str) -> Self {
        Self::new(ErrorKind::NotEncrypted, "The connection to this server is not encrypted.").at(base_url)
    }

    fn not_lunaris() -> Self {
        Self::new(ErrorKind::NotLunaris, "No Lunaris server answers at this address.")
    }

    fn not_signed_in() -> Self {
        Self::new(ErrorKind::NotSignedIn, "You are signed out. Sign in again.")
    }

    fn unexpected() -> Self {
        Self::new(ErrorKind::Server, "The server gave an answer this app does not understand.")
    }
}

impl std::fmt::Display for AccountError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for AccountError {}

/// A sign-in: which server, who, and the token that proves it.
#[derive(Clone, PartialEq, Eq)]
pub struct SignedIn {
    /// `https://host[:port]` or `http://host[:port]`, no trailing slash.
    pub base_url: String,
    pub token: String,
    pub username: String,
    /// `admin`, `user`, …
    pub role: String,
}

/// The token stays out of logs.
impl std::fmt::Debug for SignedIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SignedIn").field("base_url", &self.base_url).field("username", &self.username).field("role", &self.role).finish_non_exhaustive()
    }
}

impl SignedIn {
    /// A request to the server as this account: `path` from the root
    /// (`/api/hosts`), `body` sent as JSON. Answers the status and the JSON
    /// body (`Null` when there is none), whatever the status; an error only
    /// when the server could not be asked.
    pub async fn request(&self, method: Method, path: &str, body: Option<&Value>) -> Result<(u16, Value), AccountError> {
        call(&self.base_url, method, path, Some(&self.token), body, TIMEOUT).await
    }

    /// As `request`, with the answer's body as text: some refusals are a
    /// plain sentence, not JSON (server/src/auth.rs).
    pub async fn request_text(&self, method: Method, path: &str, body: Option<&Value>) -> Result<(u16, String), AccountError> {
        let (status, bytes) = call_raw(&self.base_url, method, path, Some(&self.token), body, TIMEOUT).await?;
        Ok((status, String::from_utf8_lossy(&bytes).into_owned()))
    }

    /// As `request_text`, for what takes the server longer than most.
    pub async fn request_text_within(&self, method: Method, path: &str, body: Option<&Value>, within: Duration) -> Result<(u16, String), AccountError> {
        let (status, bytes) = call_raw(&self.base_url, method, path, Some(&self.token), body, within).await?;
        Ok((status, String::from_utf8_lossy(&bytes).into_owned()))
    }

    /// `GET path` as this account: the JSON of a good answer; a sign-in the
    /// server no longer takes is `NotSignedIn`.
    pub async fn get_json(&self, path: &str) -> Result<Value, AccountError> {
        let (status, text) = self.request_text(Method::GET, path, None).await?;
        let body = serde_json::from_str(&text).unwrap_or(Value::Null);
        match status {
            200..=299 => Ok(body),
            _ if says_signed_out(status, &text) => Err(AccountError::not_signed_in()),
            _ => Err(answer_error(status, &body)),
        }
    }
}

/// What this app calls itself to the server. The server shows it to the one
/// who approves a sign-in code ("Lunaris · Linux") and ends a sign-in used
/// with another one: send exactly this with every request that carries the
/// token.
pub fn user_agent() -> String {
    let os = if cfg!(target_os = "windows") {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "Macintosh; Mac OS X"
    } else {
        "Linux"
    };
    format!("Lunaris/{} ({os})", env!("CARGO_PKG_VERSION"))
}

/// The token of the sign-in this app is using now (`use_sign_in`).
static IN_USE: Mutex<Option<String>> = Mutex::new(None);

/// Notes the sign-in the app uses from now on (None: signed out), so that
/// the connections opened with its token say who they are
/// (`user_agent_for`).
pub fn use_sign_in(signed_in: Option<&SignedIn>) {
    *IN_USE.lock().unwrap_or_else(|e| e.into_inner()) = signed_in.map(|s| s.token.clone());
}

/// The User-Agent a connection opened with `token` must send: this app's,
/// when the token is the app's own sign-in (the server ends a sign-in used
/// without the User-Agent it was made with, WebSockets included:
/// server/src/signaling.rs `client_ws_handler`). None for any other token
/// (a link's, a computer's password): those connections stay as they were.
pub fn user_agent_for(token: &str) -> Option<String> {
    let in_use = IN_USE.lock().unwrap_or_else(|e| e.into_inner());
    (!token.is_empty() && in_use.as_deref() == Some(token)).then(user_agent)
}

// ---- The server's address ----

/// Scheme, host (lower case, IPv6 in brackets) and port of a base URL.
fn parts_of(base_url: &str) -> Option<(bool, String, u16)> {
    let u = url::Url::parse(base_url.trim()).ok()?;
    let secure = match u.scheme() {
        "http" | "ws" => false,
        "https" | "wss" => true,
        _ => return None,
    };
    let host = u.host_str()?.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() || !u.username().is_empty() || u.password().is_some() {
        return None;
    }
    Some((secure, host, u.port_or_known_default()?))
}

fn base_of(secure: bool, host: &str, port: u16) -> String {
    match (secure, port) {
        (true, 443) => format!("https://{host}"),
        (false, 80) => format!("http://{host}"),
        (true, _) => format!("https://{host}:{port}"),
        (false, _) => format!("http://{host}:{port}"),
    }
}

/// A base URL in its one form (`https://host[:port]`, lower case, no path),
/// or None when it is not one.
pub fn base_url_of(address: &str) -> Option<String> {
    let (secure, host, port) = parts_of(address)?;
    Some(base_of(secure, &host, port))
}

/// What a person typed as the server's address, as the base URLs to try, in
/// order (pure; `find_server` tries them).
///
/// With a scheme there is one: `https://x.example/` → `https://x.example`
/// (`ws`/`wss` count as `http`/`https`; path and query are dropped). Without
/// one HTTPS comes first and plain HTTP is only the fallback:
/// `host:port` → https then http on that port (80 is http only, 443 and
/// 8443 https only); `host` → `https://host`, `https://host:8443`,
/// `http://host:8090`, `http://host`.
pub fn normalize_address(input: &str) -> Result<Vec<String>, AccountError> {
    let typed = input.trim();
    if typed.is_empty() || typed.len() > 300 || typed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AccountError::bad_address());
    }
    if typed.contains("://") {
        return base_url_of(typed).map(|b| vec![b]).ok_or_else(AccountError::bad_address);
    }
    // The port as typed: each scheme hides its own default port.
    let (_, host, as_https) = parts_of(&format!("https://{typed}")).ok_or_else(AccountError::bad_address)?;
    let (_, _, as_http) = parts_of(&format!("http://{typed}")).ok_or_else(AccountError::bad_address)?;
    let port = match (as_https, as_http) {
        (443, 80) => None,
        (443, p) => Some(p),
        (p, _) => Some(p),
    };
    Ok(match port {
        Some(80) => vec![base_of(false, &host, 80)],
        Some(p @ (443 | HTTPS_PORT)) => vec![base_of(true, &host, p)],
        Some(p) => vec![base_of(true, &host, p), base_of(false, &host, p)],
        None => vec![base_of(true, &host, 443), base_of(true, &host, HTTPS_PORT), base_of(false, &host, HTTP_PORT), base_of(false, &host, 80)],
    })
}

/// A Lunaris server that answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundServer {
    pub base_url: String,
    /// The server has no account yet: it is set up in a browser first.
    pub setup_needed: bool,
    /// The address was typed without a scheme and only plain HTTP found the
    /// server: the person is told before anything is sent to it.
    pub unencrypted_fallback: bool,
}

/// What one of the addresses tried answered.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Probe {
    /// A Lunaris server (`GET /api/setup` as it answers it).
    Lunaris { setup_needed: bool },
    /// Something else answers there.
    Other,
    /// A TLS server whose certificate is not trusted (the error names it).
    Certificate(AccountError),
    Nothing,
}

/// The server among the addresses tried (`candidates` of
/// `normalize_address`, each with its answer; `scheme_typed` when the
/// person typed `http://` or `https://`), in this order:
///  1. a Lunaris server that answered over HTTPS;
///  2. the certificate question for the address a Lunaris server's own
///     HTTPS is expected at (the port typed, or the server's HTTPS port
///     8443): never a reason to fall back to plain HTTP;
///  3. a Lunaris server that answered over plain HTTP;
///  4. the certificate question for any other address (`https://host` of a
///     bare host name may be another device's page: it is asked about only
///     when no Lunaris server answered anywhere).
fn choose(candidates: &[String], probes: &[Probe], scheme_typed: bool) -> Result<FoundServer, AccountError> {
    let tried: Vec<(bool, u16, &String, &Probe)> =
        candidates.iter().zip(probes).filter_map(|(base, probe)| parts_of(base).map(|(secure, _, port)| (secure, port, base, probe))).collect();
    let one_port = tried.iter().all(|t| t.1 == tried[0].1);
    let lunaris = |secure: bool| {
        tried.iter().find_map(|(s, _, base, probe)| match probe {
            Probe::Lunaris { setup_needed } if *s == secure => {
                Some(FoundServer { base_url: (*base).clone(), setup_needed: *setup_needed, unencrypted_fallback: !secure && !scheme_typed })
            }
            _ => None,
        })
    };
    let certificate = |expected: bool| {
        tried.iter().find_map(|(_, port, _, probe)| match probe {
            Probe::Certificate(e) if !expected || one_port || *port == HTTPS_PORT => Some(e.clone()),
            _ => None,
        })
    };
    if let Some(found) = lunaris(true) {
        return Ok(found);
    }
    if let Some(e) = certificate(true) {
        return Err(e);
    }
    if let Some(found) = lunaris(false) {
        return Ok(found);
    }
    if let Some(e) = certificate(false) {
        return Err(e);
    }
    Err(if probes.contains(&Probe::Other) { AccountError::not_lunaris() } else { AccountError::unreachable() })
}

/// Finds the Lunaris server at what a person typed: among the addresses of
/// `normalize_address`, the one `choose` picks from their answers to
/// `GET /api/setup`. An HTTPS address whose certificate is not trusted is
/// `CertificateNotTrusted`, with its fingerprint. Nothing but that question
/// is sent.
pub async fn find_server(input: &str) -> Result<FoundServer, AccountError> {
    let candidates = normalize_address(input)?;
    let answers = futures_util::future::join_all(candidates.iter().map(|base| call(base, Method::GET, "/api/setup", None, None, FIND_TIMEOUT))).await;
    let probes: Vec<Probe> = answers
        .into_iter()
        .map(|answer| match answer {
            Ok((200..=299, body)) if body.get("needed").is_some_and(Value::is_boolean) => Probe::Lunaris { setup_needed: body["needed"] == json!(true) },
            Ok(_) => Probe::Other,
            Err(e) if e.kind == ErrorKind::CertificateNotTrusted => Probe::Certificate(e),
            Err(_) => Probe::Nothing,
        })
        .collect();
    choose(&candidates, &probes, input.contains("://"))
}

/// The person agreed to the certificate with SHA-256 `cert_sha256` (from a
/// `CertificateNotTrusted` error) for the server at `base_url`: the app's
/// own sign-in accepts it from now on in this run (server_cert.rs `agree`),
/// and in later runs once saved (`Saved::cert_sha256`). False when either
/// is not what it says.
pub fn trust_certificate(base_url: &str, cert_sha256: &str) -> bool {
    match (base_url_of(base_url), crate::server_cert::parse_fingerprint(cert_sha256)) {
        (Some(base), Some(pin)) if base.starts_with("https://") => {
            crate::server_cert::agree(&base, &pin);
            true
        }
        _ => false,
    }
}

/// The certificate a person agreed to for the server at `base_url`
/// (`trust_certificate`), to keep with the saved sign-in. Never the one a
/// link named.
pub fn trusted_certificate(base_url: &str) -> Option<String> {
    crate::server_cert::agreed_for(base_url)
}

// ---- Asking the server ----

/// One request: the status and the JSON body (`Null` when it is not JSON).
async fn call(base_url: &str, method: Method, path: &str, token: Option<&str>, body: Option<&Value>, timeout: Duration) -> Result<(u16, Value), AccountError> {
    let (status, bytes) = call_raw(base_url, method, path, token, body, timeout).await?;
    Ok((status, serde_json::from_slice(&bytes).unwrap_or(Value::Null)))
}

/// One request: the status and the body as it came.
async fn call_raw(base_url: &str, method: Method, path: &str, token: Option<&str>, body: Option<&Value>, timeout: Duration) -> Result<(u16, Vec<u8>), AccountError> {
    let (secure, host, port) = parts_of(base_url).ok_or_else(AccountError::bad_address)?;
    if !path.starts_with('/') || path.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AccountError::unexpected());
    }
    let base = base_of(secure, &host, port);
    // The certificate a person agreed to, and nothing a link said: neither
    // the certificate it names nor its way through Lunadesk (server_cert.rs).
    if let Some(pin) = crate::server_cert::agreed_for(&base).filter(|_| secure) {
        let work = pinned_call(&host, port, &pin, &method, path, token, body);
        return match tokio::time::timeout(timeout, work).await {
            Ok(answer) => answer.map_err(|e| if e.kind == ErrorKind::CertificateNotTrusted { e.at(&base) } else { e }),
            Err(_) => Err(AccountError::unreachable()),
        };
    }
    let client = reqwest::Client::builder()
        .timeout(timeout)
        .user_agent(user_agent())
        // An answer from somewhere else is not this server's.
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| AccountError::unreachable())?;
    let mut request = client.request(method, format!("{base}{path}"));
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    if let Some(body) = body {
        request = request.json(body);
    }
    match request.send().await {
        Ok(response) => {
            let status = response.status().as_u16();
            let bytes = response.bytes().await.map_err(|_| AccountError::unreachable())?;
            Ok((status, bytes.to_vec()))
        }
        Err(e) if secure && !e.is_timeout() => {
            // Refused for its certificate, or not there at all?
            match tokio::time::timeout(timeout, certificate_of(&host, port)).await {
                Ok(Certificate::Untrusted(fingerprint)) => Err(AccountError::not_trusted(Some(fingerprint)).at(&base)),
                _ => Err(AccountError::unreachable()),
            }
        }
        Err(_) => Err(AccountError::unreachable()),
    }
}

/// A request over TLS that accepts the system's certificates and the one
/// with SHA-256 `pin`. HTTP/1.1 of its own, as server_cert.rs `post_json`:
/// the HTTP client used otherwise cannot accept a certificate by its
/// fingerprint.
async fn pinned_call(host: &str, port: u16, pin: &str, method: &Method, path: &str, token: Option<&str>, body: Option<&Value>) -> Result<(u16, Vec<u8>), AccountError> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let name = host.trim_start_matches('[').trim_end_matches(']').to_string();
    let config = crate::server_cert::client_config(pin).map_err(|_| AccountError::unreachable())?;
    let server_name = ServerName::try_from(name.clone()).map_err(|_| AccountError::bad_address())?;
    let tcp = tokio::net::TcpStream::connect((name.as_str(), port)).await.map_err(|_| AccountError::unreachable())?;
    let mut tls = match tokio_rustls::TlsConnector::from(Arc::new(config)).connect(server_name, tcp).await {
        Ok(tls) => tls,
        // Another certificate than the one agreed to: nothing is sent.
        Err(_) => {
            return Err(match certificate_of(host, port).await {
                Certificate::Untrusted(fingerprint) => AccountError::not_trusted(Some(fingerprint)),
                _ => AccountError::unreachable(),
            })
        }
    };
    let body = body.map(Value::to_string).unwrap_or_default();
    let mut request = format!("{method} {path} HTTP/1.1\r\nHost: {host}:{port}\r\nUser-Agent: {}\r\nAccept: application/json\r\nConnection: close\r\n", user_agent());
    if let Some(token) = token {
        request.push_str(&format!("Authorization: Bearer {token}\r\n"));
    }
    if !body.is_empty() {
        request.push_str("Content-Type: application/json\r\n");
    }
    if !body.is_empty() || *method != Method::GET {
        request.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    request.push_str("\r\n");
    request.push_str(&body);
    tls.write_all(request.as_bytes()).await.map_err(|_| AccountError::unreachable())?;
    let mut answer = Vec::new();
    // The server may end TLS without close_notify: what came is enough.
    let _ = tls.take(MAX_ANSWER).read_to_end(&mut answer).await;
    answer_parts(&answer).ok_or_else(AccountError::unreachable)
}

/// The status and JSON body of an HTTP/1.1 answer (whole or chunked).
#[cfg(test)]
fn parse_answer(answer: &[u8]) -> Option<(u16, Value)> {
    let (status, body) = answer_parts(answer)?;
    Some((status, serde_json::from_slice(&body).unwrap_or(Value::Null)))
}

/// The status and body of an HTTP/1.1 answer (whole or chunked).
fn answer_parts(answer: &[u8]) -> Option<(u16, Vec<u8>)> {
    let split = answer.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&answer[..split]).ok()?.to_ascii_lowercase();
    let status: u16 = head.strip_prefix("http/1.")?.split(' ').nth(1)?.parse().ok()?;
    let chunked = head.lines().any(|l| l.starts_with("transfer-encoding:") && l.contains("chunked"));
    let mut rest = &answer[split + 4..];
    let mut joined = Vec::new();
    if chunked {
        loop {
            let Some(end) = rest.windows(2).position(|w| w == b"\r\n") else { break };
            let Some(size) = std::str::from_utf8(&rest[..end]).ok().and_then(|s| usize::from_str_radix(s.split(';').next().unwrap_or("").trim(), 16).ok()) else { break };
            rest = &rest[end + 2..];
            if size == 0 || rest.len() < size {
                break;
            }
            joined.extend_from_slice(&rest[..size]);
            rest = rest.get(size + 2..).unwrap_or(&[]);
        }
        rest = &joined;
    }
    Some((status, rest.to_vec()))
}

/// What a TLS server at an address shows.
enum Certificate {
    /// One the system trusts for that name.
    Trusted,
    /// One it does not: its SHA-256.
    Untrusted(String),
    /// No TLS server answered.
    None,
}

/// Notes the certificate a server shows and refuses it: the handshake never
/// completes, nothing is sent over it.
#[derive(Debug)]
struct NoteCertificate {
    seen: Mutex<Option<String>>,
    algorithms: WebPkiSupportedAlgorithms,
}

impl ServerCertVerifier for NoteCertificate {
    fn verify_server_cert(&self, end_entity: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: &ServerName<'_>, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, rustls::Error> {
        *self.seen.lock().unwrap_or_else(|e| e.into_inner()) = Some(crate::server_cert::fingerprint(end_entity.as_ref()));
        Err(rustls::Error::InvalidCertificate(rustls::CertificateError::UnknownIssuer))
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

/// Asks the TLS server at `host:port` for its certificate: two handshakes
/// (is it trusted; if not, which one is it), no request.
async fn certificate_of(host: &str, port: u16) -> Certificate {
    let name = host.trim_start_matches('[').trim_end_matches(']').to_string();
    let Ok(server_name) = ServerName::try_from(name.clone()) else { return Certificate::None };
    // The system's certificates only: no certificate has this fingerprint.
    if let Ok(config) = crate::server_cert::client_config("") {
        if let Ok(tcp) = tokio::net::TcpStream::connect((name.as_str(), port)).await {
            if tokio_rustls::TlsConnector::from(Arc::new(config)).connect(server_name.clone(), tcp).await.is_ok() {
                return Certificate::Trusted;
            }
        }
    }
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let note = Arc::new(NoteCertificate { seen: Mutex::new(None), algorithms: provider.signature_verification_algorithms });
    let Ok(builder) = rustls::ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions() else { return Certificate::None };
    let config = builder.dangerous().with_custom_certificate_verifier(note.clone()).with_no_client_auth();
    let Ok(tcp) = tokio::net::TcpStream::connect((name.as_str(), port)).await else { return Certificate::None };
    let _ = tokio_rustls::TlsConnector::from(Arc::new(config)).connect(server_name, tcp).await;
    let seen = note.seen.lock().unwrap_or_else(|e| e.into_inner()).clone();
    seen.map_or(Certificate::None, Certificate::Untrusted)
}

fn text(body: &Value, key: &str) -> Option<String> {
    body.get(key).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string)
}

/// True when an answer says the sign-in is no longer good: `401`, and the
/// Lunaris server's own (server/src/auth.rs answers a short plain sentence,
/// "Session ended. Sign in again."; a JSON `error` counts too). Nothing
/// else ends a saved sign-in: not 403 or 404 (a proxy in between, a server
/// being updated), and not a 401 that is someone else's page (a captive
/// portal, a router's sign-in), which over plain HTTP anything on the way
/// can answer.
pub fn says_signed_out(status: u16, body: &str) -> bool {
    if status != 401 {
        return false;
    }
    let text = body.trim();
    if text.is_empty() || text.len() > 300 {
        return false;
    }
    match serde_json::from_str::<Value>(text) {
        Ok(json) => json.get("error").is_some_and(Value::is_string),
        Err(_) => !text.contains(['<', '>', '{', '}']) && !text.chars().any(char::is_control),
    }
}

/// An answer that is not the good one, where the request has no meaning of
/// its own for the status.
fn answer_error(status: u16, body: &Value) -> AccountError {
    match status {
        // The server's own explanation (two-step sign-in is needed at its
        // public address): there are two wordings, both plain sentences.
        403 if body.get("code").and_then(Value::as_str) == Some("two_factor_required") => AccountError::new(
            ErrorKind::TwoStepRequired,
            &text(body, "error").unwrap_or_else(|| "This server asks for two-step sign-in, and this account does not have it yet.".into()),
        ),
        429 => AccountError::new(ErrorKind::TooManyAttempts, "Too many attempts. Try again in a few minutes."),
        500..=599 => AccountError::new(ErrorKind::Server, "The server had a problem. Try again in a moment."),
        _ => AccountError::unexpected(),
    }
}

// ---- Signing in with a password ----

/// The second step of a sign-in: the code of the authenticator app is asked.
#[derive(Clone, PartialEq, Eq)]
pub struct TwoStep {
    /// Proves the password step (kept in memory only, never saved).
    pub mfa_token: String,
    pub username: String,
    /// Seconds until the password must be typed again.
    pub expires_in: u64,
}

impl std::fmt::Debug for TwoStep {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TwoStep").field("username", &self.username).field("expires_in", &self.expires_in).finish_non_exhaustive()
    }
}

/// What the password step led to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PasswordStep {
    SignedIn(SignedIn),
    /// Right password; the account has two-step sign-in: `sign_in_two_step`.
    TwoStep(TwoStep),
}

/// The sign-in in a good answer (`{token, username, role}`).
fn signed_in_of(base_url: &str, body: &Value) -> Option<SignedIn> {
    Some(SignedIn {
        base_url: base_url_of(base_url)?,
        token: text(body, "token")?,
        username: text(body, "username").unwrap_or_default(),
        role: text(body, "role").unwrap_or_else(|| "user".into()),
    })
}

/// `POST /api/auth/login`.
pub async fn sign_in_password(base_url: &str, username: &str, password: &str) -> Result<PasswordStep, AccountError> {
    let body = json!({ "username": username, "password": password });
    let (status, answer) = call(base_url, Method::POST, "/api/auth/login", None, Some(&body), TIMEOUT).await?;
    match status {
        200..=299 => {
            if answer.get("mfa_required") == Some(&json!(true)) {
                if let Some(mfa_token) = text(&answer, "mfa_token") {
                    return Ok(PasswordStep::TwoStep(TwoStep {
                        mfa_token,
                        username: text(&answer, "username").unwrap_or_else(|| username.to_string()),
                        expires_in: answer.get("expires_in").and_then(Value::as_u64).unwrap_or(300),
                    }));
                }
            }
            signed_in_of(base_url, &answer).map(PasswordStep::SignedIn).ok_or_else(AccountError::unexpected)
        }
        401 => Err(AccountError::new(ErrorKind::WrongPassword, "Wrong username or password.")),
        _ => Err(answer_error(status, &answer)),
    }
}

/// `POST /api/auth/login/mfa`: `code` is the six digits of the authenticator
/// app, or one of the account's recovery codes (anything else that is typed).
pub async fn sign_in_two_step(base_url: &str, step: &TwoStep, code: &str) -> Result<SignedIn, AccountError> {
    let digits: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    let body = if digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_digit()) {
        json!({ "mfa_token": step.mfa_token, "code": digits })
    } else {
        json!({ "mfa_token": step.mfa_token, "recovery_code": code.trim() })
    };
    let (status, answer) = call(base_url, Method::POST, "/api/auth/login/mfa", None, Some(&body), TIMEOUT).await?;
    match status {
        200..=299 => signed_in_of(base_url, &answer).ok_or_else(AccountError::unexpected),
        // The server says which in words only.
        401 if text(&answer, "error").is_some_and(|e| e.contains("expired")) => Err(AccountError::new(ErrorKind::SignInExpired, "This sign-in took too long. Sign in again.")),
        401 => Err(AccountError::new(ErrorKind::WrongCode, "Wrong code.")),
        _ => Err(answer_error(status, &answer)),
    }
}

// ---- Signing in with a code approved on another device ----

/// A sign-in code to show: someone signed in elsewhere scans the picture or
/// opens the link, or types the code there, and approves this app.
#[derive(Clone, PartialEq, Eq)]
pub struct DeviceCode {
    /// `BCDF-GHJK`.
    pub code: String,
    /// The QR code of `link` (of the code when there is no link) as
    /// `data:image/png;base64,…`, drawn here: the server's own is an SVG,
    /// which the app's Qt may not be able to show. "" when it cannot be made.
    pub qr: String,
    /// `https://server/?login_code=…` ("" when the server gave none).
    pub link: String,
    /// Seconds the code is good for.
    pub expires_in: u64,
    /// Asks for the answer (`device_poll`); kept in memory only.
    pub poll_token: String,
    /// Seconds between two `device_poll`.
    pub interval: u64,
}

impl std::fmt::Debug for DeviceCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeviceCode").field("code", &self.code).field("link", &self.link).field("expires_in", &self.expires_in).field("interval", &self.interval).finish_non_exhaustive()
    }
}

/// One answer to "was the code approved yet?".
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DevicePoll {
    Waiting,
    /// Refused: by the person on the other device, or by the server (then
    /// `reason` is the server's own sentence).
    Denied { reason: String },
    /// The code ran out (or was used): ask for a new one.
    Expired,
    Approved(SignedIn),
}

/// `text` as a QR code: a PNG picture as a `data:` URL, black on white with
/// the quiet zone (as the server draws its own, server/src/mfa.rs), 8
/// pixels a module.
pub fn qr_png_data_url(text: &str) -> Option<String> {
    use base64::Engine;
    const SCALE: usize = 8;
    const BORDER: i32 = 4;
    let qr = qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Medium).ok()?;
    let modules = (qr.size() + 2 * BORDER) as usize;
    let side = modules * SCALE;
    let mut pixels = vec![255u8; side * side];
    for y in 0..qr.size() {
        for x in 0..qr.size() {
            if qr.get_module(x, y) {
                let (left, top) = ((x + BORDER) as usize * SCALE, (y + BORDER) as usize * SCALE);
                for row in top..top + SCALE {
                    pixels[row * side + left..row * side + left + SCALE].fill(0);
                }
            }
        }
    }
    let mut file = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut file, side as u32, side as u32);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&pixels).ok()?;
    }
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(file)))
}

/// `POST /api/auth/device/start`.
pub async fn device_start(base_url: &str) -> Result<DeviceCode, AccountError> {
    let base = base_url_of(base_url).ok_or_else(AccountError::bad_address)?;
    // The link in the QR code opens the server's page at this address.
    let (status, answer) = call(&base, Method::POST, "/api/auth/device/start", None, Some(&json!({ "base": base })), TIMEOUT).await?;
    if !(200..300).contains(&status) {
        return Err(answer_error(status, &answer));
    }
    let (Some(code), Some(poll_token)) = (text(&answer, "code"), text(&answer, "poll_token")) else {
        return Err(AccountError::unexpected());
    };
    // The app may open it in the browser (SignInView.qml): this server's own
    // page, or none.
    let link = text(&answer, "link").filter(|l| base_url_of(l).as_deref() == Some(base.as_str()));
    Ok(DeviceCode {
        qr: qr_png_data_url(link.as_deref().unwrap_or(&code)).unwrap_or_default(),
        link: link.unwrap_or_default(),
        code,
        expires_in: answer.get("expires_in").and_then(Value::as_u64).unwrap_or(300),
        poll_token,
        interval: answer.get("interval").and_then(Value::as_u64).unwrap_or(2).clamp(1, 30),
    })
}

/// `POST /api/auth/device/poll`, once. The sign-in is handed out one time:
/// keep what `Approved` holds.
pub async fn device_poll(base_url: &str, poll_token: &str) -> Result<DevicePoll, AccountError> {
    let (status, answer) = call(base_url, Method::POST, "/api/auth/device/poll", None, Some(&json!({ "poll_token": poll_token })), TIMEOUT).await?;
    if !(200..300).contains(&status) {
        return Err(answer_error(status, &answer));
    }
    Ok(match answer.get("status").and_then(Value::as_str) {
        Some("approved") => match signed_in_of(base_url, &answer) {
            Some(signed_in) if !signed_in.username.is_empty() => DevicePoll::Approved(signed_in),
            _ => DevicePoll::Expired,
        },
        Some("waiting") => DevicePoll::Waiting,
        Some("denied") => DevicePoll::Denied { reason: text(&answer, "error").unwrap_or_else(|| "The sign-in was refused on the other device.".into()) },
        _ => DevicePoll::Expired,
    })
}

// ---- A sign-in that exists ----

/// `GET /api/auth/me`: the sign-in as the server sees it now (the name and
/// role may have changed). `NotSignedIn` only when the server itself says
/// it is no longer good (`says_signed_out`); any other error (server not
/// reachable, 403, 404, a page of something else…) says nothing about the
/// sign-in, which is then kept.
pub async fn check(signed_in: &SignedIn) -> Result<SignedIn, AccountError> {
    let (status, body) = signed_in.request_text(Method::GET, "/api/auth/me", None).await?;
    let answer = serde_json::from_str(&body).unwrap_or(Value::Null);
    match status {
        200..=299 => Ok(SignedIn {
            username: text(&answer, "username").unwrap_or_else(|| signed_in.username.clone()),
            role: text(&answer, "role").unwrap_or_else(|| signed_in.role.clone()),
            ..signed_in.clone()
        }),
        _ if says_signed_out(status, &body) => Err(AccountError::not_signed_in()),
        _ => Err(answer_error(status, &answer)),
    }
}

/// Ends this sign-in at the server (this one only, not the account's
/// others): the server has no "sign out" of its own, so the sign-in is
/// found among the account's (`GET /api/auth/sessions`, the one marked
/// `current`) and ended (`DELETE /api/auth/sessions/{id}`). Ok also when it
/// was already gone. Forget the saved sign-in whatever this answers
/// (`forget_sign_in`).
pub async fn sign_out(signed_in: &SignedIn) -> Result<(), AccountError> {
    let (status, list) = signed_in.request(Method::GET, "/api/auth/sessions", None).await?;
    match status {
        200..=299 => {}
        401 | 403 => return Ok(()),
        _ => return Err(answer_error(status, &list)),
    }
    let current = list.as_array().and_then(|all| all.iter().find(|s| s.get("current") == Some(&json!(true)))).and_then(|s| text(s, "id"));
    // Only what an id looks like goes into the path.
    let Some(id) = current.filter(|id| id.len() <= 128 && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))) else {
        return Err(AccountError::unexpected());
    };
    let (status, answer) = signed_in.request(Method::DELETE, &format!("/api/auth/sessions/{id}"), None).await?;
    match status {
        200..=299 | 401 | 404 => Ok(()),
        _ => Err(answer_error(status, &answer)),
    }
}

// ---- The saved sign-in ----

/// What the app keeps between runs (`~/.lunaris/account.json`, private to
/// the user): the server last used, and the sign-in when there is one.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    /// The server last used, as a base URL ("" = none yet). Kept when
    /// signing out.
    pub server: String,
    /// The server's certificate a person agreed to (`trust_certificate`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cert_sha256: Option<String>,
    pub username: String,
    pub role: String,
    /// "" = not signed in.
    pub token: String,
}

impl std::fmt::Debug for Saved {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Saved").field("server", &self.server).field("username", &self.username).field("role", &self.role).field("signed_in", &!self.token.is_empty()).finish_non_exhaustive()
    }
}

impl Saved {
    /// What to keep for `signed_in`, with the certificate accepted for its
    /// server in this run.
    pub fn of(signed_in: &SignedIn) -> Saved {
        Saved {
            server: signed_in.base_url.clone(),
            cert_sha256: trusted_certificate(&signed_in.base_url),
            username: signed_in.username.clone(),
            role: signed_in.role.clone(),
            token: signed_in.token.clone(),
        }
    }

    /// Only the server (not signed in), with its accepted certificate.
    pub fn server_only(base_url: &str) -> Saved {
        Saved { server: base_url_of(base_url).unwrap_or_default(), cert_sha256: trusted_certificate(base_url), ..Default::default() }
    }

    /// The sign-in kept, if there is one.
    pub fn signed_in(&self) -> Option<SignedIn> {
        (!self.server.is_empty() && !self.token.is_empty()).then(|| SignedIn {
            base_url: self.server.clone(),
            token: self.token.clone(),
            username: self.username.clone(),
            role: self.role.clone(),
        })
    }
}

fn saved_path() -> PathBuf {
    crate::bridge::app_config_file(FILE)
}

/// What is kept in `path`. A missing, unreadable or damaged file is "no
/// server, not signed in"; the file is left as it is. The certificate kept
/// for the server is accepted again for this run, for the app's own
/// sign-in (a link to that server keeps the certificate the link names).
pub fn load_at(path: &Path) -> Saved {
    let mut saved: Saved = std::fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
    // An address that is not one (an edited file) is no server.
    match base_url_of(&saved.server) {
        Some(base) => saved.server = base,
        None => return Saved::default(),
    }
    saved.cert_sha256 = saved.cert_sha256.as_deref().and_then(crate::server_cert::parse_fingerprint);
    if let Some(pin) = &saved.cert_sha256 {
        trust_certificate(&saved.server, pin);
    }
    if saved.token.chars().any(|c| c.is_whitespace() || c.is_control()) {
        saved.token.clear();
    }
    saved
}

pub fn save_at(path: &Path, saved: &Saved) -> Result<(), AccountError> {
    let data = serde_json::to_vec_pretty(saved).map_err(|_| AccountError::new(ErrorKind::Storage, "The sign-in could not be saved on this computer."))?;
    crate::secure_fs::write_private(path, data).map_err(|e| {
        // The reason only: never what was to be written.
        tracing::warn!("The sign-in could not be saved: {}", e.kind());
        AccountError::new(ErrorKind::Storage, "The sign-in could not be saved on this computer.")
    })
}

/// Drops the sign-in kept in `path`; the server and its certificate stay.
pub fn forget_sign_in_at(path: &Path) -> Result<(), AccountError> {
    let saved = load_at(path);
    if saved.token.is_empty() && saved.username.is_empty() {
        return Ok(());
    }
    save_at(path, &Saved { server: saved.server, cert_sha256: saved.cert_sha256, ..Default::default() })
}

/// The saved server and sign-in (see `load_at`).
pub fn load() -> Saved {
    load_at(&saved_path())
}

pub fn save(saved: &Saved) -> Result<(), AccountError> {
    save_at(&saved_path(), saved)
}

/// Signed out on this computer (see `forget_sign_in_at`).
pub fn forget_sign_in() -> Result<(), AccountError> {
    forget_sign_in_at(&saved_path())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

    /// A request the test server got.
    #[derive(Clone, Debug)]
    struct Asked {
        method: String,
        path: String,
        authorization: Option<String>,
        agent: String,
        body: Value,
    }

    type Handler = Arc<dyn Fn(&Asked) -> (u16, Value) + Send + Sync>;

    struct TestServer {
        base: String,
        port: u16,
        asked: Arc<Mutex<Vec<Asked>>>,
        /// The certificate's SHA-256 (the TLS one).
        fingerprint: String,
    }

    impl TestServer {
        fn asked(&self) -> Vec<Asked> {
            self.asked.lock().unwrap().clone()
        }
    }

    async fn answer_one<S: AsyncRead + AsyncWrite + Unpin>(mut stream: S, handler: Handler, asked: Arc<Mutex<Vec<Asked>>>) {
        let mut data = Vec::new();
        let mut buf = [0u8; 4096];
        let (head_end, length) = loop {
            let Ok(n) = stream.read(&mut buf).await else { return };
            if n == 0 {
                return;
            }
            data.extend_from_slice(&buf[..n]);
            if let Some(end) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&data[..end]).to_ascii_lowercase();
                let length = head.lines().find_map(|l| l.strip_prefix("content-length:")).and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(0);
                break (end, length);
            }
        };
        while data.len() < head_end + 4 + length {
            let Ok(n) = stream.read(&mut buf).await else { return };
            if n == 0 {
                return;
            }
            data.extend_from_slice(&buf[..n]);
        }
        let head = String::from_utf8_lossy(&data[..head_end]).to_string();
        let mut first = head.lines().next().unwrap_or("").split(' ');
        let header = |name: &str| head.lines().skip(1).find_map(|l| l.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.trim().to_string()));
        let request = Asked {
            method: first.next().unwrap_or("").to_string(),
            path: first.next().unwrap_or("").to_string(),
            authorization: header("authorization"),
            agent: header("user-agent").unwrap_or_default(),
            body: serde_json::from_slice(&data[head_end + 4..]).unwrap_or(Value::Null),
        };
        let (status, body) = handler(&request);
        asked.lock().unwrap().push(request);
        // `Null` stands for an answer that is not JSON; a string for a plain
        // sentence, as the server's own refusals are.
        let body = match &body {
            Value::Null => "<html>hello</html>".to_string(),
            Value::String(sentence) => sentence.clone(),
            other => other.to_string(),
        };
        let _ = stream.write_all(format!("HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).as_bytes()).await;
        let _ = stream.shutdown().await;
    }

    /// A plain HTTP server on this machine answering with `handler`.
    async fn serve(handler: impl Fn(&Asked) -> (u16, Value) + Send + Sync + 'static) -> TestServer {
        let handler: Handler = Arc::new(handler);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let seen = asked.clone();
        tokio::spawn(async move {
            while let Ok((tcp, _)) = listener.accept().await {
                tokio::spawn(answer_one(tcp, handler.clone(), seen.clone()));
            }
        });
        TestServer { base: format!("http://127.0.0.1:{port}"), port, asked, fingerprint: String::new() }
    }

    /// The same over TLS with a self-signed certificate of its own.
    async fn serve_tls(handler: impl Fn(&Asked) -> (u16, Value) + Send + Sync + 'static) -> TestServer {
        let handler: Handler = Arc::new(handler);
        let rcgen::CertifiedKey { cert, signing_key } = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into()]).unwrap();
        let der = cert.der().to_vec();
        let key = rustls::pki_types::PrivateKeyDer::try_from(signing_key.serialize_der()).unwrap();
        let config = rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![CertificateDer::from(der.clone())], key)
            .unwrap();
        let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(config));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let seen = asked.clone();
        tokio::spawn(async move {
            while let Ok((tcp, _)) = listener.accept().await {
                let (acceptor, handler, seen) = (acceptor.clone(), handler.clone(), seen.clone());
                tokio::spawn(async move {
                    if let Ok(tls) = acceptor.accept(tcp).await {
                        answer_one(tls, handler, seen).await;
                    }
                });
            }
        });
        TestServer { base: format!("https://127.0.0.1:{port}"), port, asked, fingerprint: crate::server_cert::fingerprint(&der) }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lunaris-account-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn someone(base: &str) -> SignedIn {
        SignedIn { base_url: base.to_string(), token: "tok-secret-1".into(), username: "huy".into(), role: "admin".into() }
    }

    #[test]
    fn addresses_as_typed() {
        let one = |s: &str| vec![s.to_string()];
        let table: Vec<(&str, Vec<String>)> = vec![
            ("https://x.example", one("https://x.example")),
            ("https://x.example/", one("https://x.example")),
            ("  HTTPS://X.Example:443/app?a=1#b  ", one("https://x.example")),
            ("https://x.example:8443/", one("https://x.example:8443")),
            ("http://192.168.1.5:8090", one("http://192.168.1.5:8090")),
            ("http://192.168.1.5:80/", one("http://192.168.1.5")),
            ("wss://x.example/ws", one("https://x.example")),
            ("ws://x.example:8090", one("http://x.example:8090")),
            ("http://[2001:db8::1]:8090/", one("http://[2001:db8::1]:8090")),
            ("192.168.1.5:8090", vec!["https://192.168.1.5:8090".into(), "http://192.168.1.5:8090".into()]),
            ("192.168.1.5:8090/", vec!["https://192.168.1.5:8090".into(), "http://192.168.1.5:8090".into()]),
            ("Lunaris.Example.:9000", vec!["https://lunaris.example:9000".into(), "http://lunaris.example:9000".into()]),
            ("x.example:443", one("https://x.example")),
            ("x.example:8443", one("https://x.example:8443")),
            ("x.example:80", one("http://x.example")),
            ("[2001:db8::1]:8090", vec!["https://[2001:db8::1]:8090".into(), "http://[2001:db8::1]:8090".into()]),
            (
                "x.example",
                vec!["https://x.example".into(), "https://x.example:8443".into(), "http://x.example:8090".into(), "http://x.example".into()],
            ),
            (
                "192.168.1.5/",
                vec!["https://192.168.1.5".into(), "https://192.168.1.5:8443".into(), "http://192.168.1.5:8090".into(), "http://192.168.1.5".into()],
            ),
        ];
        for (typed, expected) in table {
            assert_eq!(normalize_address(typed).unwrap(), expected, "{typed:?}");
        }
        for bad in ["", "   ", "ftp://x.example", "lunaris://x.example", "my server", "http://", "https://user:pw@x.example", "user@x.example", "x.example:99999", "://x"] {
            let e = normalize_address(bad).expect_err(bad);
            assert_eq!(e.kind, ErrorKind::BadAddress, "{bad:?}");
        }
        assert_eq!(base_url_of("wss://SRV.example:8443/ws/client?x=1").as_deref(), Some("https://srv.example:8443"));
        assert_eq!(base_url_of("srv.example"), None);
    }

    #[tokio::test]
    async fn password_sign_in() {
        let server = serve(|r| match (r.method.as_str(), r.path.as_str()) {
            ("POST", "/api/auth/login") if r.body == json!({ "username": "huy", "password": "right horse" }) => (200, json!({ "token": "tok-secret-1", "username": "huy", "role": "admin" })),
            ("POST", "/api/auth/login") => (401, json!({ "error": "Invalid username or password" })),
            _ => (404, Value::Null),
        })
        .await;
        let step = sign_in_password(&server.base, "huy", "right horse").await.unwrap();
        let PasswordStep::SignedIn(signed_in) = step else { panic!("signed in at once") };
        assert_eq!(signed_in, SignedIn { base_url: server.base.clone(), token: "tok-secret-1".into(), username: "huy".into(), role: "admin".into() });
        assert!(!format!("{signed_in:?}").contains("tok-secret-1"), "the token is not printed");
        // The server names the app to the one who approves, and ties the sign-in to it.
        let asked = server.asked();
        assert!(asked[0].agent.starts_with("Lunaris/"), "{}", asked[0].agent);
        assert_eq!(asked[0].agent, user_agent());
        assert_eq!(asked[0].authorization, None);

        let wrong = sign_in_password(&server.base, "huy", "wrong").await.unwrap_err();
        assert_eq!(wrong.kind, ErrorKind::WrongPassword);
        assert_eq!(wrong.message, "Wrong username or password.");
    }

    #[tokio::test]
    async fn the_servers_refusals_of_a_password_sign_in() {
        let server = serve(|r| match r.body["username"].as_str() {
            Some("many") => (429, json!({ "error": "Too many failed sign-in attempts. Try again in a few minutes." })),
            Some("public") => (403, json!({ "error": "This server asks for two-step sign-in at its public address.", "code": "two_factor_required" })),
            Some("broken") => (500, json!({ "error": "Internal Database Error" })),
            _ => (200, json!({ "hello": 1 })),
        })
        .await;
        assert_eq!(sign_in_password(&server.base, "many", "x").await.unwrap_err().kind, ErrorKind::TooManyAttempts);
        let public = sign_in_password(&server.base, "public", "x").await.unwrap_err();
        assert_eq!(public.kind, ErrorKind::TwoStepRequired);
        assert_eq!(public.message, "This server asks for two-step sign-in at its public address.");
        let broken = sign_in_password(&server.base, "broken", "x").await.unwrap_err();
        assert_eq!(broken.kind, ErrorKind::Server);
        assert!(!broken.message.contains("Database"), "the server's insides are not shown");
        assert_eq!(sign_in_password(&server.base, "odd", "x").await.unwrap_err().kind, ErrorKind::Server);
    }

    #[tokio::test]
    async fn two_step_sign_in() {
        let server = serve(|r| match r.path.as_str() {
            "/api/auth/login" => (200, json!({ "mfa_required": true, "mfa_token": "mfa-secret-1", "username": "huy", "expires_in": 300 })),
            "/api/auth/login/mfa" if r.body["mfa_token"] != json!("mfa-secret-1") => (401, json!({ "error": "This sign-in has expired. Sign in again." })),
            "/api/auth/login/mfa" if r.body.get("code") == Some(&json!("123456")) || r.body.get("recovery_code") == Some(&json!("abcd-efgh-jklm")) => {
                (200, json!({ "token": "tok-secret-2", "username": "huy", "role": "user" }))
            }
            "/api/auth/login/mfa" if r.body.get("code").is_some() => (401, json!({ "error": "Wrong code" })),
            "/api/auth/login/mfa" => (401, json!({ "error": "Wrong recovery code" })),
            _ => (404, Value::Null),
        })
        .await;
        let PasswordStep::TwoStep(step) = sign_in_password(&server.base, "huy", "right horse").await.unwrap() else { panic!("the second step is asked") };
        assert_eq!((step.username.as_str(), step.expires_in), ("huy", 300));
        assert!(!format!("{step:?}").contains("mfa-secret-1"));

        let wrong = sign_in_two_step(&server.base, &step, "000000").await.unwrap_err();
        assert_eq!((wrong.kind, wrong.message.as_str()), (ErrorKind::WrongCode, "Wrong code."));
        // As typed from the app: with a space in the middle.
        let signed_in = sign_in_two_step(&server.base, &step, " 123 456 ").await.unwrap();
        assert_eq!((signed_in.token.as_str(), signed_in.role.as_str()), ("tok-secret-2", "user"));
        assert_eq!(server.asked().last().unwrap().body, json!({ "mfa_token": "mfa-secret-1", "code": "123456" }));
        // Anything else is a recovery code.
        assert!(sign_in_two_step(&server.base, &step, " abcd-efgh-jklm ").await.is_ok());
        assert_eq!(server.asked().last().unwrap().body, json!({ "mfa_token": "mfa-secret-1", "recovery_code": "abcd-efgh-jklm" }));
        assert_eq!(sign_in_two_step(&server.base, &step, "nope").await.unwrap_err().kind, ErrorKind::WrongCode);

        let late = TwoStep { mfa_token: "old".into(), ..step };
        assert_eq!(sign_in_two_step(&server.base, &late, "123456").await.unwrap_err().kind, ErrorKind::SignInExpired);
    }

    #[tokio::test]
    async fn device_code_sign_in() {
        let polls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count = polls.clone();
        let server = serve(move |r| match r.path.as_str() {
            "/api/auth/device/start" => (
                200,
                json!({ "code": "BCDF-GHJK", "poll_token": "ldl_secret", "expires_in": 300, "interval": 2,
                        "link": format!("{}/?login_code=BCDF-GHJK", r.body["base"].as_str().unwrap_or("")), "qr": "data:image/svg+xml;base64,PHN2Zy8+" }),
            ),
            "/api/auth/device/poll" if r.body == json!({ "poll_token": "ldl_secret" }) => {
                if count.fetch_add(1, std::sync::atomic::Ordering::SeqCst) < 2 {
                    (200, json!({ "status": "waiting" }))
                } else {
                    (200, json!({ "status": "approved", "token": "tok-secret-3", "username": "huy", "role": "admin" }))
                }
            }
            "/api/auth/device/poll" => (200, json!({ "status": "expired" })),
            _ => (404, Value::Null),
        })
        .await;
        let code = device_start(&format!("{}/", server.base)).await.unwrap();
        assert_eq!(code.code, "BCDF-GHJK");
        // Drawn here from the link, as a PNG (the server's is an SVG).
        assert!(code.qr.starts_with("data:image/png;base64,"));
        assert_eq!(Some(code.qr.clone()), qr_png_data_url(&code.link));
        assert_eq!(code.link, format!("{}/?login_code=BCDF-GHJK", server.base));
        assert_eq!((code.expires_in, code.interval), (300, 2));
        assert!(!format!("{code:?}").contains("ldl_secret"));

        assert_eq!(device_poll(&server.base, &code.poll_token).await.unwrap(), DevicePoll::Waiting);
        assert_eq!(device_poll(&server.base, &code.poll_token).await.unwrap(), DevicePoll::Waiting);
        let DevicePoll::Approved(signed_in) = device_poll(&server.base, &code.poll_token).await.unwrap() else { panic!("approved") };
        assert_eq!(signed_in, SignedIn { base_url: server.base.clone(), token: "tok-secret-3".into(), username: "huy".into(), role: "admin".into() });
        // A token the server does not know has run out.
        assert_eq!(device_poll(&server.base, "ldl_other").await.unwrap(), DevicePoll::Expired);
    }

    #[tokio::test]
    async fn device_code_link_of_another_site_is_not_used() {
        for link in ["https://other.example/?login_code=BCDF-GHJK", "file:///etc/passwd", "javascript:alert(1)", ""] {
            let server = serve(move |_| (200, json!({ "code": "BCDF-GHJK", "poll_token": "ldl_secret", "link": link }))).await;
            let code = device_start(&server.base).await.unwrap();
            assert_eq!((code.code.as_str(), code.link.as_str()), ("BCDF-GHJK", ""), "{link}");
            assert_eq!(Some(code.qr), qr_png_data_url("BCDF-GHJK"), "the code itself: {link}");
        }
    }

    #[tokio::test]
    async fn device_code_refused_or_run_out() {
        let server = serve(|r| match (r.path.as_str(), r.body["poll_token"].as_str().unwrap_or("")) {
            ("/api/auth/device/start", _) => (429, json!({ "error": "Too many sign-in codes were asked for. Try again in a few minutes." })),
            (_, "person") => (200, json!({ "status": "denied" })),
            (_, "server") => (200, json!({ "status": "denied", "error": "This device asked through the server's public address.", "code": "two_factor_required" })),
            (_, "late") => (200, json!({ "status": "expired" })),
            (_, "half") => (200, json!({ "status": "approved", "username": "huy" })),
            (_, "odd") => (200, json!({ "status": "something new" })),
            _ => (500, json!({ "error": "Failed to generate token" })),
        })
        .await;
        assert_eq!(device_poll(&server.base, "person").await.unwrap(), DevicePoll::Denied { reason: "The sign-in was refused on the other device.".into() });
        assert_eq!(device_poll(&server.base, "server").await.unwrap(), DevicePoll::Denied { reason: "This device asked through the server's public address.".into() });
        assert_eq!(device_poll(&server.base, "late").await.unwrap(), DevicePoll::Expired);
        assert_eq!(device_poll(&server.base, "half").await.unwrap(), DevicePoll::Expired, "approved without a token is no sign-in");
        assert_eq!(device_poll(&server.base, "odd").await.unwrap(), DevicePoll::Expired);
        assert_eq!(device_poll(&server.base, "fails").await.unwrap_err().kind, ErrorKind::Server);
        assert_eq!(device_start(&server.base).await.unwrap_err().kind, ErrorKind::TooManyAttempts);
    }

    #[tokio::test]
    async fn a_saved_sign_in_is_checked_and_ended() {
        let server = serve(|r| {
            let good = r.authorization.as_deref() == Some("Bearer tok-secret-1");
            match (r.method.as_str(), r.path.as_str()) {
                (_, _) if !good => (401, json!("Session ended. Sign in again.")),
                ("GET", "/api/auth/me") => (200, json!({ "id": "u1", "username": "Huy", "role": "user", "is_active": true, "groups": [] })),
                ("GET", "/api/auth/sessions") => (200, json!([{ "id": "s-other", "current": false }, { "id": "s-mine_1", "current": true }])),
                ("DELETE", "/api/auth/sessions/s-mine_1") => (200, json!({ "ok": true })),
                ("GET", "/api/hosts") => (200, json!([{ "id": "h1" }])),
                _ => (404, Value::Null),
            }
        })
        .await;
        let me = someone(&server.base);
        // The name and role are the server's of now.
        let now = check(&me).await.unwrap();
        assert_eq!((now.username.as_str(), now.role.as_str(), now.token.as_str()), ("Huy", "user", "tok-secret-1"));
        assert_eq!(me.get_json("/api/hosts").await.unwrap(), json!([{ "id": "h1" }]));
        assert!(server.asked().iter().all(|r| r.agent == user_agent()), "one name for every request with the token");

        sign_out(&me).await.unwrap();
        let last = server.asked().last().cloned().unwrap();
        assert_eq!((last.method.as_str(), last.path.as_str()), ("DELETE", "/api/auth/sessions/s-mine_1"));

        let stranger = SignedIn { token: "old".into(), ..me };
        assert_eq!(check(&stranger).await.unwrap_err().kind, ErrorKind::NotSignedIn);
        assert_eq!(stranger.get_json("/api/hosts").await.unwrap_err().kind, ErrorKind::NotSignedIn);
        // Already ended at the server: signing out is done.
        assert!(sign_out(&stranger).await.is_ok());
    }

    #[tokio::test]
    async fn the_server_is_found_at_what_was_typed() {
        let server = serve(|r| match r.path.as_str() {
            "/api/setup" => (200, json!({ "needed": false })),
            _ => (404, Value::Null),
        })
        .await;
        // No scheme typed: HTTPS is tried, plain HTTP is what answers.
        let found = find_server(&format!("127.0.0.1:{}", server.port)).await.unwrap();
        assert_eq!(found, FoundServer { base_url: server.base.clone(), setup_needed: false, unencrypted_fallback: true });
        assert!(!find_server(&server.base).await.unwrap().unencrypted_fallback, "http:// was typed");
        assert_eq!(find_server(&format!("{}/", server.base)).await.unwrap().base_url, server.base);
        // HTTPS typed: never plain HTTP instead.
        assert_eq!(find_server(&format!("https://127.0.0.1:{}", server.port)).await.unwrap_err().kind, ErrorKind::Unreachable);

        let other = serve(|_| (200, Value::Null)).await;
        assert_eq!(find_server(&other.base).await.unwrap_err().kind, ErrorKind::NotLunaris);

        // Nothing listens there.
        let free = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let nothing = find_server(&format!("127.0.0.1:{free}")).await.unwrap_err();
        assert_eq!(nothing.kind, ErrorKind::Unreachable);
        assert_eq!(sign_in_password(&format!("http://127.0.0.1:{free}"), "a", "b").await.unwrap_err().kind, ErrorKind::Unreachable);
        assert_eq!(find_server("not a server").await.unwrap_err().kind, ErrorKind::BadAddress);
    }

    #[tokio::test]
    async fn a_self_signed_server_is_used_only_after_its_certificate_is_accepted() {
        let server = serve_tls(|r| match r.path.as_str() {
            "/api/setup" => (200, json!({ "needed": true })),
            "/api/auth/login" => (200, json!({ "token": "tok-secret-4", "username": "huy", "role": "admin" })),
            "/api/auth/me" if r.authorization.as_deref() == Some("Bearer tok-secret-4") => (200, json!({ "username": "huy", "role": "admin" })),
            _ => (401, Value::Null),
        })
        .await;
        let typed = format!("127.0.0.1:{}", server.port);
        let refused = find_server(&typed).await.unwrap_err();
        assert_eq!(refused.kind, ErrorKind::CertificateNotTrusted);
        assert_eq!(refused.cert_sha256.as_deref(), Some(server.fingerprint.as_str()));
        let no = sign_in_password(&server.base, "huy", "right horse").await.unwrap_err();
        assert_eq!(no.kind, ErrorKind::CertificateNotTrusted);
        assert!(server.asked().is_empty(), "nothing was sent to a server that is not trusted");

        assert!(!trust_certificate(&server.base, "not a fingerprint"));
        assert!(!trust_certificate(&format!("http://127.0.0.1:{}", server.port), &server.fingerprint), "plain HTTP has no certificate");
        assert!(trust_certificate(&server.base, &refused.cert_sha256.unwrap()));
        assert_eq!(find_server(&typed).await.unwrap(), FoundServer { base_url: server.base.clone(), setup_needed: true, unencrypted_fallback: false });
        let PasswordStep::SignedIn(signed_in) = sign_in_password(&server.base, "huy", "right horse").await.unwrap() else { panic!("signed in") };
        assert_eq!(check(&signed_in).await.unwrap().username, "huy");
        assert!(server.asked().iter().all(|r| r.agent == user_agent()));
        assert_eq!(Saved::of(&signed_in).cert_sha256.as_deref(), Some(server.fingerprint.as_str()));

        // Another certificate at that address later (another server, or
        // someone in between): refused again, with the one it shows now.
        let wrong = "ab".repeat(32);
        assert!(trust_certificate(&server.base, &wrong));
        let again = sign_in_password(&server.base, "huy", "right horse").await.unwrap_err();
        assert_eq!(again.kind, ErrorKind::CertificateNotTrusted);
        assert_eq!(again.cert_sha256.as_deref(), Some(server.fingerprint.as_str()));
    }

    #[test]
    fn the_sign_in_is_kept_between_runs() {
        let dir = temp_dir("keep");
        let path = dir.join("account.json");
        let neighbour = dir.join("trusted_servers.json");
        std::fs::write(&neighbour, "[\"https://srv.example:443\"]").unwrap();
        assert_eq!(load_at(&path), Saved::default(), "nothing saved yet");
        assert_eq!(load_at(&path).signed_in(), None);

        let me = someone("https://keep.example:8443");
        let pin = "cd".repeat(32);
        assert!(trust_certificate(&me.base_url, &pin));
        let saved = Saved::of(&me);
        assert_eq!(saved.cert_sha256.as_deref(), Some(pin.as_str()));
        assert!(!format!("{saved:?}").contains("tok-secret-1"));
        save_at(&path, &saved).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        }
        let loaded = load_at(&path);
        assert_eq!(loaded, saved);
        assert_eq!(loaded.signed_in(), Some(me.clone()));

        // Signed out: the server and its certificate stay.
        forget_sign_in_at(&path).unwrap();
        let after = load_at(&path);
        assert_eq!(after.signed_in(), None);
        assert_eq!((after.server.as_str(), after.cert_sha256.as_deref(), after.token.as_str(), after.username.as_str()), ("https://keep.example:8443", Some(pin.as_str()), "", ""));
        assert!(!std::fs::read_to_string(&path).unwrap().contains("tok-secret-1"));
        forget_sign_in_at(&path).unwrap();
        assert_eq!(std::fs::read_to_string(&neighbour).unwrap(), "[\"https://srv.example:443\"]");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2, "no other file appears");

        // Only a server, as the address was just typed.
        let only = Saved::server_only("http://192.168.1.5:8090/");
        assert_eq!((only.server.as_str(), only.signed_in()), ("http://192.168.1.5:8090", None));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_saved_certificate_is_accepted_again_at_the_next_start() {
        let dir = temp_dir("pin");
        let path = dir.join("account.json");
        let pin = "ef".repeat(32);
        std::fs::write(&path, format!(r#"{{"server":"https://Later.Example:8443/","cert_sha256":"{}","username":"huy","role":"user","token":"t"}}"#, pin.to_uppercase())).unwrap();
        assert_eq!(trusted_certificate("https://later.example:8443"), None);
        let loaded = load_at(&path);
        assert_eq!(loaded.server, "https://later.example:8443");
        assert_eq!(trusted_certificate("https://later.example:8443").as_deref(), Some(pin.as_str()));
        assert_eq!(loaded.signed_in().unwrap().base_url, "https://later.example:8443");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_broken_saved_file_is_not_signed_in() {
        let dir = temp_dir("broken");
        let path = dir.join("account.json");
        let neighbour = dir.join("stream_memory.json");
        std::fs::write(&neighbour, "{}").unwrap();
        for broken in [
            "",
            "{",
            "not json",
            "[1,2]",
            "\"text\"",
            r#"{"server":5,"token":"t"}"#,
            r#"{"server":"ftp://x.example","token":"t","username":"u"}"#,
            r#"{"server":"","token":"t","username":"u"}"#,
            r#"{"token":"t"}"#,
        ] {
            std::fs::write(&path, broken).unwrap();
            let loaded = load_at(&path);
            assert_eq!(loaded.signed_in(), None, "{broken:?}");
            assert_eq!(loaded, Saved::default(), "{broken:?}");
            assert_eq!(std::fs::read_to_string(&path).unwrap(), broken, "the file is left as it is");
        }
        // Parts that are fine are kept; the rest falls back.
        std::fs::write(&path, r#"{"server":"http://192.168.1.5:8090/","token":"two\nlines","cert_sha256":"zz","more":1}"#).unwrap();
        let loaded = load_at(&path);
        assert_eq!((loaded.server.as_str(), loaded.cert_sha256.as_deref(), loaded.signed_in()), ("http://192.168.1.5:8090", None, None));
        // A folder where the file should be.
        let odd = dir.join("folder");
        std::fs::create_dir_all(&odd).unwrap();
        assert_eq!(load_at(&odd), Saved::default());
        assert_eq!(save_at(&odd, &Saved::default()).unwrap_err().kind, ErrorKind::Storage);
        assert!(odd.is_dir());
        assert_eq!(std::fs::read_to_string(&neighbour).unwrap(), "{}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A `lunaris://` link is text from any web page. The certificate it
    /// names for the server the app is signed in to must not decide whom
    /// the sign-in's token is sent to.
    #[tokio::test]
    async fn a_links_certificate_does_not_change_what_the_sign_in_accepts() {
        // Someone in between, with a certificate of their own.
        let between = serve_tls(|_| (200, json!({ "username": "huy", "role": "admin" }))).await;
        let me = someone(&between.base);
        // A page opened lunaris://connect?server=wss://<that server>&cert_sha256=<theirs>
        // (deeplink.rs remembers a link's certificate when it reads the link),
        // by way of Lunadesk or not.
        crate::server_cert::remember(&format!("wss://127.0.0.1:{}", between.port), &between.fingerprint);
        assert_eq!(crate::server_cert::pin_for(&between.base).as_deref(), Some(between.fingerprint.as_str()));
        let refused = check(&me).await.unwrap_err();
        assert_eq!(refused.kind, ErrorKind::CertificateNotTrusted);
        assert_eq!(sign_in_password(&between.base, "huy", "right horse").await.unwrap_err().kind, ErrorKind::CertificateNotTrusted);
        assert_eq!(me.request_text(Method::GET, "/api/hosts", None).await.unwrap_err().kind, ErrorKind::CertificateNotTrusted);
        assert!(between.asked().is_empty(), "the token and the password went nowhere");
        // Nor is it kept with the sign-in for the next start.
        assert_eq!(trusted_certificate(&between.base), None);
        assert_eq!(Saved::of(&me).cert_sha256, None);
        assert_eq!(Saved::server_only(&between.base).cert_sha256, None);
    }

    /// The other way round: the certificate kept with the sign-in does not
    /// replace the one a link (or `--cert-sha256`) names for its own
    /// session to the same server (a server that made itself a new one).
    #[test]
    fn a_saved_certificate_does_not_replace_a_links() {
        let dir = temp_dir("apart");
        let path = dir.join("account.json");
        let (old, new) = ("12".repeat(32), "34".repeat(32));
        std::fs::write(&path, format!(r#"{{"server":"https://renewed.example:8443","cert_sha256":"{old}","username":"huy","role":"user","token":"tok"}}"#)).unwrap();
        crate::server_cert::remember("wss://renewed.example:8443", &new);
        let loaded = load_at(&path);
        assert_eq!(loaded.cert_sha256.as_deref(), Some(old.as_str()));
        assert_eq!(crate::server_cert::pin_for("wss://renewed.example:8443/ws/client").as_deref(), Some(new.as_str()), "the link's session");
        assert_eq!(crate::server_cert::pin_of("wss://renewed.example:8443/ws/client", false).as_deref(), Some(new.as_str()));
        assert_eq!(crate::server_cert::pin_of("wss://renewed.example:8443/ws/client", true).as_deref(), Some(old.as_str()), "the sign-in's");
        assert_eq!(trusted_certificate("https://renewed.example:8443").as_deref(), Some(old.as_str()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Saved data is the person's: an answer that is not the server's own
    /// "no longer signed in" never ends the saved sign-in.
    #[tokio::test]
    async fn only_the_servers_own_refusal_ends_a_sign_in() {
        let server = serve(|r| match r.authorization.as_deref() {
            Some("Bearer forbidden") => (403, json!("Forbidden")),
            Some("Bearer missing") => (404, Value::Null),
            Some("Bearer portal") => (401, Value::Null),
            Some("Bearer empty") => (401, json!("")),
            Some("Bearer updating") => (503, Value::Null),
            Some("Bearer ended") => (401, json!("Session ended. Sign in again.")),
            Some("Bearer ended-json") => (401, json!({ "error": "Session ended. Sign in again." })),
            _ => (200, json!({ "username": "huy", "role": "admin" })),
        })
        .await;
        let with = |token: &str| SignedIn { token: token.into(), ..someone(&server.base) };
        for kept in ["forbidden", "missing", "portal", "empty", "updating"] {
            let answer = check(&with(kept)).await.unwrap_err();
            assert_ne!(answer.kind, ErrorKind::NotSignedIn, "{kept}");
            assert_ne!(with(kept).get_json("/api/hosts").await.unwrap_err().kind, ErrorKind::NotSignedIn, "{kept}");
        }
        for ended in ["ended", "ended-json"] {
            assert_eq!(check(&with(ended)).await.unwrap_err().kind, ErrorKind::NotSignedIn, "{ended}");
        }
        assert!(says_signed_out(401, "Invalid Token"));
        assert!(says_signed_out(401, " Account is disabled\n"));
        assert!(!says_signed_out(401, "<!DOCTYPE html><html><body>Login</body></html>"));
        assert!(!says_signed_out(401, r#"{"message":"unauthorized"}"#));
        assert!(!says_signed_out(401, &"x".repeat(301)));
        assert!(!says_signed_out(403, "Session ended. Sign in again."));
        assert!(!says_signed_out(404, "Not Found"));
    }

    #[test]
    fn the_server_among_the_addresses_tried() {
        let cert = |base: &str| Probe::Certificate(AccountError::not_trusted(Some("ab".repeat(32))).at(base));
        let lunaris = Probe::Lunaris { setup_needed: false };
        let bare = normalize_address("nas.lan").unwrap();
        assert_eq!(bare, ["https://nas.lan", "https://nas.lan:8443", "http://nas.lan:8090", "http://nas.lan"]);
        let found = |base: &str, unencrypted_fallback: bool| Ok(FoundServer { base_url: base.into(), setup_needed: false, unencrypted_fallback });

        // :443 is another device's page with a certificate of its own; the
        // Lunaris server answers elsewhere: no question about that device.
        assert_eq!(choose(&bare, &[cert(&bare[0]), lunaris.clone(), Probe::Nothing, Probe::Nothing], false), found("https://nas.lan:8443", false));
        assert_eq!(choose(&bare, &[cert(&bare[0]), Probe::Nothing, lunaris.clone(), Probe::Other], false), found("http://nas.lan:8090", true));
        // HTTPS first when both answer.
        assert_eq!(choose(&bare, &[Probe::Other, lunaris.clone(), lunaris.clone(), Probe::Nothing], false), found("https://nas.lan:8443", false));
        // The server's own HTTPS port with its own certificate: asked about,
        // never passed over for its plain port.
        let asked = choose(&bare, &[Probe::Nothing, cert(&bare[1]), lunaris.clone(), Probe::Nothing], false).unwrap_err();
        assert_eq!((asked.kind, asked.server.as_deref()), (ErrorKind::CertificateNotTrusted, Some("https://nas.lan:8443")));
        // ...and before the other device's page.
        let asked = choose(&bare, &[cert(&bare[0]), cert(&bare[1]), Probe::Nothing, Probe::Nothing], false).unwrap_err();
        assert_eq!(asked.server.as_deref(), Some("https://nas.lan:8443"));
        // Only that page answered: it is the one to ask about; once agreed
        // to and found to be something else, the next question is another's.
        let asked = choose(&bare, &[cert(&bare[0]), Probe::Nothing, Probe::Nothing, Probe::Nothing], false).unwrap_err();
        assert_eq!(asked.server.as_deref(), Some("https://nas.lan"));
        assert_eq!(choose(&bare, &[Probe::Other, Probe::Nothing, Probe::Nothing, Probe::Nothing], false).unwrap_err().kind, ErrorKind::NotLunaris);
        assert_eq!(choose(&bare, &[Probe::Nothing, Probe::Nothing, Probe::Nothing, Probe::Nothing], false).unwrap_err().kind, ErrorKind::Unreachable);

        // A port was typed: its certificate is asked about, not its plain side.
        let port = normalize_address("nas.lan:9000").unwrap();
        assert_eq!(port, ["https://nas.lan:9000", "http://nas.lan:9000"]);
        assert_eq!(choose(&port, &[cert(&port[0]), lunaris.clone()], false).unwrap_err().kind, ErrorKind::CertificateNotTrusted);
        assert_eq!(choose(&port, &[Probe::Nothing, lunaris.clone()], false), found("http://nas.lan:9000", true));
        // http:// typed by the person is their choice: nothing to warn about.
        let typed = normalize_address("http://nas.lan:9000").unwrap();
        assert_eq!(choose(&typed, &[lunaris.clone()], true), found("http://nas.lan:9000", false));
    }

    #[test]
    fn the_sign_in_code_as_a_picture() {
        let url = qr_png_data_url("https://srv.example:8443/?login_code=BCDFGHJK").unwrap();
        let data = url.strip_prefix("data:image/png;base64,").expect("a PNG, which Qt shows without a plugin");
        let file = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, data).unwrap();
        let mut reader = png::Decoder::new(std::io::Cursor::new(file)).read_info().unwrap();
        let (width, height) = (reader.info().width as usize, reader.info().height as usize);
        let mut pixels = vec![0u8; width * height];
        reader.next_frame(&mut pixels).unwrap();
        assert_eq!(width, height);
        assert_eq!(width % 8, 0);
        let modules = width / 8;
        assert!((21 + 8..=177 + 8).contains(&modules), "{modules}");
        // The quiet zone is white; the finder pattern's corner is black.
        assert!(pixels[..4 * 8 * width].iter().all(|p| *p == 255));
        assert_eq!(pixels[4 * 8 * width + 4 * 8], 0);
        assert!(pixels.iter().all(|p| *p == 0 || *p == 255));
        // The same picture a scanner reads back: the module grid of the code.
        let qr = qrcodegen::QrCode::encode_text("https://srv.example:8443/?login_code=BCDFGHJK", qrcodegen::QrCodeEcc::Medium).unwrap();
        assert_eq!(modules as i32, qr.size() + 8);
        for y in 0..qr.size() {
            for x in 0..qr.size() {
                let pixel = pixels[((y + 4) as usize * 8 + 3) * width + (x + 4) as usize * 8 + 3];
                assert_eq!(pixel == 0, qr.get_module(x, y), "{x},{y}");
            }
        }
    }

    #[test]
    fn answers_over_a_pinned_connection_are_read() {
        let whole = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 15\r\n\r\n{\"token\":\"abc\"}";
        assert_eq!(parse_answer(whole), Some((200, json!({ "token": "abc" }))));
        let chunked = b"HTTP/1.1 401 Unauthorized\r\nTransfer-Encoding: chunked\r\n\r\n7\r\n{\"error\r\n8\r\n\":\"x\"}  \r\n0\r\n\r\n";
        assert_eq!(parse_answer(chunked), Some((401, json!({ "error": "x" }))));
        assert_eq!(parse_answer(b"HTTP/1.1 401 Unauthorized\r\ncontent-length: 13\r\n\r\nInvalid Token"), Some((401, Value::Null)));
        assert_eq!(parse_answer(b"garbage"), None);
        assert_eq!(parse_answer(b"SSH-2.0-OpenSSH\r\n\r\n"), None);
    }
}
