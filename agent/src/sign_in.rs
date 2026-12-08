//! `lunaris-agent --connect URL --user NAME`: joins a server by signing in
//! to it, as its web page does, for a person who has an account there and no
//! join code at hand. The agent signs in (with the code of two-step sign-in
//! when the account has it), has the server make an install token for one
//! computer, signs out, and joins with the token as `--join` does. Adding a
//! computer is an administrator's right on the server: another account is
//! told so.
//!
//! The password is read from standard input (or a file), never taken from
//! the command line, and is sent only over the connection whose certificate
//! becomes the one pinned for this server: a server with its own
//! (self-signed) certificate is trusted at this first use, as an agent's
//! first connection does, and every later connection must show the same
//! certificate.

use std::time::Duration;

/// What `--connect` needs to finish as `--enroll` does.
#[derive(Debug, PartialEq, Eq)]
pub struct Joined {
    /// The server's addresses, the one given first.
    pub servers: Vec<String>,
    /// The certificate to pin (hex SHA-256), when it is the server's own.
    pub cert_sha256: Option<String>,
    pub token: String,
}

/// Why signing in did not join; `code_needed`: the account has two-step
/// sign-in and no code was given (the tray's window then asks for it).
#[derive(Debug, PartialEq, Eq)]
pub struct Refused {
    pub message: String,
    pub code_needed: bool,
}

impl From<String> for Refused {
    fn from(message: String) -> Self {
        Self { message, code_needed: false }
    }
}

/// The server's web address from what a person types: `host`, `host:port`,
/// or an `http(s)://` address; no path. HTTPS unless `http://` is written.
pub fn origin_of(given: &str) -> Result<String, String> {
    let given = given.trim();
    let (scheme, rest) = [("https://", "https://"), ("http://", "http://"), ("wss://", "https://"), ("ws://", "http://")]
        .iter()
        .find_map(|(written, scheme)| given.strip_prefix(written).map(|rest| (*scheme, rest)))
        .unwrap_or(("https://", given));
    let rest = rest.trim_end_matches('/');
    if rest.is_empty() {
        return Err("no server address".into());
    }
    let with_scheme = format!("{scheme}{rest}");
    let url = reqwest::Url::parse(&with_scheme).map_err(|e| format!("not a server address: {given} ({e})"))?;
    if url.host_str().is_none_or(str::is_empty) {
        return Err(format!("no host in the server address {given}"));
    }
    if (url.path() != "/" && !url.path().is_empty()) || url.query().is_some() || !url.username().is_empty() {
        return Err(format!("the server address has more than a host and a port: {given}"));
    }
    Ok(with_scheme)
}

fn client(accept_own_certificate: bool) -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .user_agent(concat!("lunaris-agent/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::none())
        .tls_info(true)
        .tls_danger_accept_invalid_certs(accept_own_certificate)
        .build()
        .map_err(|e| e.to_string())
}

/// The fingerprint of the certificate a response came with.
fn certificate_of(response: &reqwest::blocking::Response) -> Option<String> {
    response
        .extensions()
        .get::<reqwest::tls::TlsInfo>()
        .and_then(|info| info.peer_certificate())
        .map(crate::server_tls::fingerprint)
}

fn error_of(status: reqwest::StatusCode, body: &serde_json::Value) -> String {
    match body.get("error").and_then(|e| e.as_str()).filter(|e| !e.is_empty()) {
        Some(error) => error.to_string(),
        None => format!("the server answered HTTP {}", status.as_u16()),
    }
}

/// Signs in to `origin` and has it make an install token for this computer.
/// Blocking: not to be called on an async runtime's thread.
pub fn sign_in(origin: &str, username: &str, password: &str, code: Option<&str>, computer: &str) -> Result<Joined, Refused> {
    let origin = origin_of(origin)?;
    let tls = origin.starts_with("https://");
    let login = serde_json::json!({ "username": username, "password": password });
    let url = |path: &str| format!("{origin}{path}");

    // A certificate the system trusts first; the server's own one otherwise,
    // pinned from this connection on.
    let mut http = client(false)?;
    let mut pinned: Option<String> = None;
    let first = match http.post(url("/api/auth/login")).json(&login).send() {
        Ok(response) => response,
        Err(e) if tls && e.is_connect() => {
            http = client(true)?;
            let response = http
                .post(url("/api/auth/login"))
                .json(&login)
                .send()
                .map_err(|e| format!("cannot reach the server at {origin}: {}", root_cause(&e)))?;
            pinned = Some(certificate_of(&response).ok_or_else(|| "the server showed no certificate".to_string())?);
            response
        }
        Err(e) => return Err(format!("cannot reach the server at {origin}: {}", root_cause(&e)).into()),
    };
    // Every later answer must come with the same certificate.
    let same_server = |response: &reqwest::blocking::Response| -> Result<(), String> {
        match &pinned {
            Some(pin) if certificate_of(response).as_deref() != Some(pin.as_str()) => {
                Err("the server's certificate changed while signing in".to_string())
            }
            _ => Ok(()),
        }
    };

    let status = first.status();
    let body: serde_json::Value = first.json().unwrap_or_default();
    if !status.is_success() {
        return Err(error_of(status, &body).into());
    }
    let session = if body.get("mfa_required").and_then(|m| m.as_bool()) == Some(true) {
        let Some(code) = code.map(str::trim).filter(|c| !c.is_empty()) else {
            return Err(Refused { message: "this account has two-step sign-in: its code is needed".into(), code_needed: true });
        };
        let step = serde_json::json!({ "mfa_token": body.get("mfa_token"), "code": code });
        let response = http.post(url("/api/auth/login/mfa")).json(&step).send().map_err(|e| root_cause(&e))?;
        same_server(&response)?;
        let status = response.status();
        let body: serde_json::Value = response.json().unwrap_or_default();
        if !status.is_success() {
            return Err(Refused { message: error_of(status, &body), code_needed: true });
        }
        body
    } else {
        body
    };
    let Some(bearer) = session.get("token").and_then(|t| t.as_str()).filter(|t| !t.is_empty()).map(str::to_owned) else {
        return Err("the server's answer has no session (is this a Lunaris server?)".to_string().into());
    };

    // One token, for this computer, used at once.
    let made = http
        .post(url("/api/admin/install-tokens"))
        .bearer_auth(&bearer)
        .json(&serde_json::json!({ "label": format!("Signed in at {computer}"), "valid_hours": 1, "max_uses": 1 }))
        .send()
        .map_err(|e| root_cause(&e))
        .and_then(|response| same_server(&response).map(|()| response));
    // The session was only for this: ended whatever came of it.
    let sign_out = || {
        let Ok(list) = http.get(url("/api/auth/sessions")).bearer_auth(&bearer).send() else { return };
        let list: serde_json::Value = list.json().unwrap_or_default();
        let current = list.as_array().into_iter().flatten().find(|s| s.get("current").and_then(|c| c.as_bool()) == Some(true));
        if let Some(id) = current.and_then(|s| s.get("id")).and_then(|i| i.as_str()) {
            let _ = http.delete(url(&format!("/api/auth/sessions/{}", urlencoding::encode(id)))).bearer_auth(&bearer).send();
        }
    };
    let response = match made {
        Ok(response) => response,
        Err(e) => {
            sign_out();
            return Err(e.into());
        }
    };
    let status = response.status();
    let body: serde_json::Value = response.json().unwrap_or_default();
    sign_out();
    if status == reqwest::StatusCode::FORBIDDEN {
        return Err("only an administrator of the server may add computers: sign in as one, or ask one for a join code".to_string().into());
    }
    if !status.is_success() {
        return Err(error_of(status, &body).into());
    }
    let Some(token) = body.get("token").and_then(|t| t.as_str()).filter(|t| !t.is_empty()) else {
        return Err("the server made no install token (it is older than 0.9)".to_string().into());
    };
    Ok(joined_from(&origin, pinned, token, body.get("install")))
}

/// The addresses and the certificate to join with: the address signed in
/// at first, then the server's own listener on its other networks (what
/// the server says of itself, `install.others`).
fn joined_from(origin: &str, pinned: Option<String>, token: &str, install: Option<&serde_json::Value>) -> Joined {
    let mut servers = vec![origin.to_string()];
    let others = install.and_then(|i| i.get("others"));
    let mut cert = pinned;
    if let Some(others) = others {
        let listed = others.get("origins").and_then(|o| o.as_array()).into_iter().flatten().filter_map(|o| o.as_str());
        for other in listed.take(8) {
            if other.starts_with("https://") && !other.contains(',') && !servers.iter().any(|s| s == other) {
                servers.push(other.to_string());
            }
        }
        if cert.is_none() && servers.len() > 1 {
            // Signed in through a trusted certificate (a proxy, a tunnel):
            // the other addresses show the server's own one.
            cert = others.get("cert_sha256").and_then(|c| c.as_str()).filter(|c| !c.is_empty()).map(str::to_owned);
        }
    }
    crate::lunadesk::joined_through(&mut servers, &mut cert, install);
    Joined { servers, cert_sha256: cert, token: token.to_string() }
}

/// The innermost error (reqwest's own text says only "error sending request").
fn root_cause(e: &reqwest::Error) -> String {
    let mut cause: &dyn std::error::Error = e;
    while let Some(next) = cause.source() {
        cause = next;
    }
    cause.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_a_person_types() {
        assert_eq!(origin_of("192.168.1.5:8443").unwrap(), "https://192.168.1.5:8443");
        assert_eq!(origin_of(" https://lunaris.example.com/ ").unwrap(), "https://lunaris.example.com");
        assert_eq!(origin_of("http://srv.lan:8090").unwrap(), "http://srv.lan:8090");
        assert_eq!(origin_of("wss://a:1").unwrap(), "https://a:1");
        for bad in ["", "https://", "https://a/b", "https://a/?x=1", "https://u:p@a"] {
            assert!(origin_of(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_addresses_and_the_certificate_to_join_with() {
        let install = serde_json::json!({
            "script_origin": "https://192.168.1.5:8443",
            "others": { "origins": ["https://10.66.66.1:8443", "https://192.168.1.5:8443", "http://x", "https://a,b"], "cert_sha256": "CC" }
        });
        // The server's own certificate, seen while signing in: pinned.
        let own = joined_from("https://192.168.1.5:8443", Some("AB".into()), "lit_x", Some(&install));
        assert_eq!(own.servers, ["https://192.168.1.5:8443", "https://10.66.66.1:8443"]);
        assert_eq!((own.cert_sha256.as_deref(), own.token.as_str()), (Some("AB"), "lit_x"));
        // A trusted certificate in front (a proxy): the other addresses are the server's own.
        let proxied = joined_from("https://lunaris.example.com", None, "lit_x", Some(&install));
        assert_eq!(proxied.cert_sha256.as_deref(), Some("CC"));
        // A server that says nothing more.
        let plain = joined_from("http://srv.lan:8090", None, "lit_x", None);
        assert_eq!((plain.servers.len(), plain.cert_sha256), (1, None));
    }
}
