//! "Add computer" as one link, for people who never open a terminal
//! (2026-12-08): `/a/<code>` is a page that says what to do on the computer
//! being added, and on Windows gives the agent's installer with the join code
//! written at its end, so that running it is all there is to do.
//!
//! The code stands for an install token: it is derived from the token
//! (never stored), so a link works exactly as long as its token does (not
//! revoked, not expired, not used up). Like the install command, a link lets
//! whoever has it add computers to this server.
//!
//! The installer is this server's version from the GitHub release, checked
//! against the release's signed SHA256SUMS (see sums.rs) and kept in the data
//! folder; `LUNARIS_AGENT_INSTALLER_WINDOWS` names a file to give instead (a
//! server without internet access, tests). The installer finds the code
//! after its own data (`--join @<installer>`, agent/src/lib.rs).

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use sha2::{Digest, Sha256};
use tracing::{info, warn};

use crate::signaling::SignalingState;

/// The installer's release file.
const WINDOWS_INSTALLER: &str = "lunaris-agent-installer-windows.exe";
/// The installer is about 26 MB.
const INSTALLER_CAP: usize = 128 << 20;
/// What precedes the join code at the end of an installer.
pub const TRAILER_MARK: &str = "#LUNARIS-JOIN ";
/// Letters of a code: Crockford's base32 (no I, L, O, U).
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// Ten letters: 50 bits.
const CODE_LEN: usize = 10;

/// The link code of an install token: `ABCDE-FGHJK`.
pub fn code_of(token: &str) -> String {
    let digest = Sha256::new().chain_update(b"lunaris add link\0").chain_update(token.as_bytes()).finalize();
    let mut bits: u64 = 0;
    for b in &digest[..8] {
        bits = (bits << 8) | u64::from(*b);
    }
    let mut out = String::with_capacity(CODE_LEN + 1);
    for i in 0..CODE_LEN {
        if i == CODE_LEN / 2 {
            out.push('-');
        }
        out.push(ALPHABET[((bits >> (59 - 5 * i)) & 31) as usize] as char);
    }
    out
}

/// A code as typed or linked: case, dashes and the letters people mix up
/// (O for 0, I and L for 1) do not matter. None when it can't be one.
fn normalize(code: &str) -> Option<String> {
    let letters: String = code
        .chars()
        .filter(|c| *c != '-' && !c.is_whitespace())
        .map(|c| match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        })
        .collect();
    if letters.len() != CODE_LEN || !letters.bytes().all(|b| ALPHABET.contains(&b)) {
        return None;
    }
    Some(format!("{}-{}", &letters[..CODE_LEN / 2], &letters[CODE_LEN / 2..]))
}

/// The install token a code stands for, while it can add a computer.
async fn token_of(db: &sqlx::SqlitePool, code: &str) -> Result<Option<String>, sqlx::Error> {
    let Some(code) = normalize(code) else { return Ok(None) };
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT token_text FROM install_tokens
         WHERE token_text IS NOT NULL AND revoked = 0 AND expires_at > datetime('now')
           AND (max_uses IS NULL OR uses < max_uses)",
    )
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(|(t,)| t).find(|t| crate::security::ct_eq(&code_of(t), &code)))
}

/// The join code (`LJ1.`, see the agent's JoinCode) for a computer that
/// reached this server the way this request did.
async fn join_code(token: &str, headers: &HeaderMap, extensions: &axum::http::Extensions, authority: Option<&str>) -> Option<String> {
    let (via_tls, peer) = super::request_origin(extensions);
    let own = super::own_tls_pins();
    let https_port = crate::tls::https_port();
    let install = super::with_other_origins(super::install_fetch(headers, authority, peer, via_tls, https_port, own.as_ref()), https_port, own.as_ref()).await;
    let first = match install["script_origin"].as_str() {
        Some(origin) => origin.to_string(),
        None => {
            let (host, how) = super::reached(headers, authority, peer, via_tls).ok()?;
            let https = matches!(how, super::Reached::Proxy { https: true } | super::Reached::OwnTls);
            format!("{}://{host}", if https { "https" } else { "http" })
        }
    };
    let mut servers = vec![first];
    if let Some(others) = install["others"]["origins"].as_array() {
        servers.extend(others.iter().filter_map(|o| o.as_str().map(str::to_owned)));
    }
    // Through Lunadesk (web/src/installCommand.ts, withLunadesk): its
    // address last, in place of the workspace's https address, with the
    // certificate pinned inside the tunnel.
    if let Some(address) = install["lunadesk"]["address"].as_str() {
        let authority = address.trim_start_matches("lunadesk://");
        servers.retain(|s| s != &format!("https://{authority}") && s != &format!("http://{authority}"));
        servers.push(address.to_string());
    }
    let cert = install["cert_sha256"]
        .as_str()
        .or(install["others"]["cert_sha256"].as_str())
        .or(install["lunadesk"]["cert_sha256"].as_str());
    let mut json = serde_json::json!({ "s": servers, "t": token });
    if let Some(cert) = cert {
        json["c"] = cert.into();
    }
    let b64 = super::sums::base64(json.to_string().as_bytes()).replace('+', "-").replace('/', "_");
    Some(format!("LJ1.{}", b64.trim_end_matches('=')))
}

// ---- The installer ----------------------------------------------------------

static INSTALLER: tokio::sync::Mutex<Option<Arc<Vec<u8>>>> = tokio::sync::Mutex::const_new(None);

/// This version's Windows installer: the file named by
/// `LUNARIS_AGENT_INSTALLER_WINDOWS`, else the release's, checked and kept.
async fn windows_installer() -> Result<Arc<Vec<u8>>, String> {
    if let Some(path) = std::env::var_os("LUNARIS_AGENT_INSTALLER_WINDOWS").filter(|p| !p.is_empty()) {
        return tokio::fs::read(&path).await.map(Arc::new).map_err(|e| format!("cannot read {}: {e}", std::path::Path::new(&path).display()));
    }
    let mut cached = INSTALLER.lock().await;
    if let Some(bytes) = cached.as_ref() {
        return Ok(bytes.clone());
    }
    let version = env!("CARGO_PKG_VERSION");
    let sums = super::sums::verified_sums(version).await.ok_or(format!("the signed checksums of release {version} could not be had: it is not on GitHub (yet), or this server cannot reach GitHub"))?;
    let want = super::sums::sha256_of(&sums, WINDOWS_INSTALLER).ok_or("the release lists no Windows installer")?;
    let file = crate::paths::data_dir().map(|d| d.join("cache").join(format!("{version}-{WINDOWS_INSTALLER}")));
    if let Some(file) = &file {
        if let Ok(bytes) = tokio::fs::read(file).await {
            if hex::encode(Sha256::digest(&bytes)) == want {
                let bytes = Arc::new(bytes);
                *cached = Some(bytes.clone());
                return Ok(bytes);
            }
        }
    }
    let url = format!("{}v{version}/{WINDOWS_INSTALLER}", updater::DOWNLOAD_PREFIX);
    let bytes = tokio::time::timeout(std::time::Duration::from_secs(300), super::sums::get(&url, INSTALLER_CAP))
        .await
        .map_err(|_| "downloading the installer took too long".to_string())??;
    if hex::encode(Sha256::digest(&bytes)) != want {
        return Err("the downloaded installer does not match the release's checksums".into());
    }
    info!("Add computer links: the Windows installer of {version} was downloaded and checked");
    if let Some(file) = &file {
        let tmp = file.with_extension("part");
        let saved = async {
            tokio::fs::create_dir_all(file.parent().unwrap_or(std::path::Path::new("."))).await?;
            tokio::fs::write(&tmp, &bytes).await?;
            tokio::fs::rename(&tmp, file).await
        };
        if let Err(e) = saved.await {
            warn!("Add computer links: could not keep the installer in {}: {e}", file.display());
        }
    }
    let bytes = Arc::new(bytes);
    *cached = Some(bytes.clone());
    Ok(bytes)
}

/// The installer with the join code after its own data (an NSIS installer
/// reads only its own length; what follows is left alone).
pub fn with_trailer(installer: &[u8], join_code: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(installer.len() + join_code.len() + 32);
    out.extend_from_slice(installer);
    out.extend_from_slice(format!("\r\n{TRAILER_MARK}{join_code}\r\n").as_bytes());
    out
}

// ---- The page ---------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Os {
    Windows,
    Mac,
    Linux,
    Other,
}

fn os_of(headers: &HeaderMap) -> Os {
    let ua = headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).unwrap_or("");
    if ua.contains("Windows") {
        Os::Windows
    } else if ua.contains("iPhone") || ua.contains("iPad") || ua.contains("Android") {
        Os::Other
    } else if ua.contains("Macintosh") || ua.contains("Mac OS X") {
        Os::Mac
    } else if ua.contains("Linux") || ua.contains("X11") {
        Os::Linux
    } else {
        Os::Other
    }
}

fn vietnamese(headers: &HeaderMap) -> bool {
    headers
        .get(header::ACCEPT_LANGUAGE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .is_some_and(|first| first.trim().to_ascii_lowercase().starts_with("vi"))
}

/// Copies the text of the element a button names (no other script runs:
/// the page's CSP allows only this, by its hash).
const COPY_SCRIPT: &str = "document.querySelectorAll('[data-copy]').forEach(function(b){b.addEventListener('click',function(){var t=document.getElementById(b.getAttribute('data-copy'));var r=document.createRange();r.selectNodeContents(t);var s=getSelection();s.removeAllRanges();s.addRange(r);try{document.execCommand('copy');b.textContent=b.getAttribute('data-done')}catch(e){}})});";

const STYLE: &str = "body{margin:0;font:16px/1.5 system-ui,-apple-system,'Segoe UI',Roboto,sans-serif;background:#0f1115;color:#e7e9ee}\
main{max-width:640px;margin:0 auto;padding:40px 22px}h1{font-size:26px;margin:0 0 6px}p.lead{color:#a9b0bd;margin:0 0 28px}\
ol{padding:0;margin:0;list-style:none;counter-reset:s}ol>li{counter-increment:s;position:relative;padding:0 0 22px 48px}\
ol>li:before{content:counter(s);position:absolute;left:0;top:0;width:32px;height:32px;border-radius:50%;background:#2563eb;color:#fff;font-weight:700;display:flex;align-items:center;justify-content:center}\
ol>li b{display:block;font-size:17px;margin-bottom:4px}.btn{display:inline-block;background:#2563eb;color:#fff;text-decoration:none;font-weight:700;font-size:18px;padding:14px 26px;border-radius:10px;margin:6px 8px 6px 0}\
.btn svg{width:20px;height:20px;fill:currentColor;vertical-align:-4px;margin-right:10px}.btn.alt svg{width:16px;height:16px;vertical-align:-3px}.btn.alt{background:#262a33;font-size:15px;padding:10px 16px}.code{display:block;background:#181b22;border:1px solid #2c313c;border-radius:8px;padding:10px 12px;font:13px ui-monospace,Consolas,monospace;word-break:break-all;margin:8px 0}\
button{background:#262a33;color:#e7e9ee;border:1px solid #3a404c;border-radius:8px;padding:8px 14px;font-size:14px;cursor:pointer}.note{color:#a9b0bd;font-size:14px}.bad{color:#fca5a5}";

/// Logos on the download buttons: Apple and Linux (Tux) from Simple Icons
/// (CC0 1.0, simpleicons.org); Windows drawn here (four panes).
const LOGO_WINDOWS: &str = "M0 3.449 9.75 2.1v9.451H0m10.949-9.602L24 0v11.4H10.949M0 12.6h9.75v9.451L0 20.699M10.949 12.6H24V24l-12.9-1.801";
const LOGO_APPLE: &str = "M12.152 6.896c-.948 0-2.415-1.078-3.96-1.04-2.04.027-3.91 1.183-4.961 3.014-2.117 3.675-.546 9.103 1.519 12.09 1.013 1.454 2.208 3.09 3.792 3.039 1.52-.065 2.09-.987 3.935-.987 1.831 0 2.35.987 3.96.948 1.637-.026 2.676-1.48 3.676-2.948 1.156-1.688 1.636-3.325 1.662-3.415-.039-.013-3.182-1.221-3.22-4.857-.026-3.04 2.48-4.494 2.597-4.559-1.429-2.09-3.623-2.324-4.39-2.376-2-.156-3.675 1.09-4.61 1.09zM15.53 3.83c.843-1.012 1.4-2.427 1.245-3.83-1.207.052-2.662.805-3.532 1.818-.78.896-1.454 2.338-1.273 3.714 1.338.104 2.715-.688 3.559-1.701";
const LOGO_LINUX: &str = "M12.504 0c-.155 0-.315.008-.48.021-4.226.333-3.105 4.807-3.17 6.298-.076 1.092-.3 1.953-1.05 3.02-.885 1.051-2.127 2.75-2.716 4.521-.278.832-.41 1.684-.287 2.489a.424.424 0 00-.11.135c-.26.268-.45.6-.663.839-.199.199-.485.267-.797.4-.313.136-.658.269-.864.68-.09.189-.136.394-.132.602 0 .199.027.4.055.536.058.399.116.728.04.97-.249.68-.28 1.145-.106 1.484.174.334.535.47.94.601.81.2 1.91.135 2.774.6.926.466 1.866.67 2.616.47.526-.116.97-.464 1.208-.946.587-.003 1.23-.269 2.26-.334.699-.058 1.574.267 2.577.2.025.134.063.198.114.333l.003.003c.391.778 1.113 1.132 1.884 1.071.771-.06 1.592-.536 2.257-1.306.631-.765 1.683-1.084 2.378-1.503.348-.199.629-.469.649-.853.023-.4-.2-.811-.714-1.376v-.097l-.003-.003c-.17-.2-.25-.535-.338-.926-.085-.401-.182-.786-.492-1.046h-.003c-.059-.054-.123-.067-.188-.135a.357.357 0 00-.19-.064c.431-1.278.264-2.55-.173-3.694-.533-1.41-1.465-2.638-2.175-3.483-.796-1.005-1.576-1.957-1.56-3.368.026-2.152.236-6.133-3.544-6.139zm.529 3.405h.013c.213 0 .396.062.584.198.19.135.33.332.438.533.105.259.158.459.166.724 0-.02.006-.04.006-.06v.105a.086.086 0 01-.004-.021l-.004-.024a1.807 1.807 0 01-.15.706.953.953 0 01-.213.335.71.71 0 00-.088-.042c-.104-.045-.198-.064-.284-.133a1.312 1.312 0 00-.22-.066c.05-.06.146-.133.183-.198.053-.128.082-.264.088-.402v-.02a1.21 1.21 0 00-.061-.4c-.045-.134-.101-.2-.183-.333-.084-.066-.167-.132-.267-.132h-.016c-.093 0-.176.03-.262.132a.8.8 0 00-.205.334 1.18 1.18 0 00-.09.4v.019c.002.089.008.179.02.267-.193-.067-.438-.135-.607-.202a1.635 1.635 0 01-.018-.2v-.02a1.772 1.772 0 01.15-.768c.082-.22.232-.406.43-.533a.985.985 0 01.594-.2zm-2.962.059h.036c.142 0 .27.048.399.135.146.129.264.288.344.465.09.199.14.4.153.667v.004c.007.134.006.2-.002.266v.08c-.03.007-.056.018-.083.024-.152.055-.274.135-.393.2.012-.09.013-.18.003-.267v-.015c-.012-.133-.04-.2-.082-.333a.613.613 0 00-.166-.267.248.248 0 00-.183-.064h-.021c-.071.006-.13.04-.186.132a.552.552 0 00-.12.27.944.944 0 00-.023.33v.015c.012.135.037.2.08.334.046.134.098.2.166.268.01.009.02.018.034.024-.07.057-.117.07-.176.136a.304.304 0 01-.131.068 2.62 2.62 0 01-.275-.402 1.772 1.772 0 01-.155-.667 1.759 1.759 0 01.08-.668 1.43 1.43 0 01.283-.535c.128-.133.26-.2.418-.2zm1.37 1.706c.332 0 .733.065 1.216.399.293.2.523.269 1.052.468h.003c.255.136.405.266.478.399v-.131a.571.571 0 01.016.47c-.123.31-.516.643-1.063.842v.002c-.268.135-.501.333-.775.465-.276.135-.588.292-1.012.267a1.139 1.139 0 01-.448-.067 3.566 3.566 0 01-.322-.198c-.195-.135-.363-.332-.612-.465v-.005h-.005c-.4-.246-.616-.512-.686-.71-.07-.268-.005-.47.193-.6.224-.135.38-.271.483-.336.104-.074.143-.102.176-.131h.002v-.003c.169-.202.436-.47.839-.601.139-.036.294-.065.466-.065zm2.8 2.142c.358 1.417 1.196 3.475 1.735 4.473.286.534.855 1.659 1.102 3.024.156-.005.33.018.513.064.646-1.671-.546-3.467-1.089-3.966-.22-.2-.232-.335-.123-.335.59.534 1.365 1.572 1.646 2.757.13.535.16 1.104.021 1.67.067.028.135.06.205.067 1.032.534 1.413.938 1.23 1.537v-.043c-.06-.003-.12 0-.18 0h-.016c.151-.467-.182-.825-1.065-1.224-.915-.4-1.646-.336-1.77.465-.008.043-.013.066-.018.135-.068.023-.139.053-.209.064-.43.268-.662.669-.793 1.187-.13.533-.17 1.156-.205 1.869v.003c-.02.334-.17.838-.319 1.35-1.5 1.072-3.58 1.538-5.348.334a2.645 2.645 0 00-.402-.533 1.45 1.45 0 00-.275-.333c.182 0 .338-.03.465-.067a.615.615 0 00.314-.334c.108-.267 0-.697-.345-1.163-.345-.467-.931-.995-1.788-1.521-.63-.4-.986-.87-1.15-1.396-.165-.534-.143-1.085-.015-1.645.245-1.07.873-2.11 1.274-2.763.107-.065.037.135-.408.974-.396.751-1.14 2.497-.122 3.854a8.123 8.123 0 01.647-2.876c.564-1.278 1.743-3.504 1.836-5.268.048.036.217.135.289.202.218.133.38.333.59.465.21.201.477.335.876.335.039.003.075.006.11.006.412 0 .73-.134.997-.268.29-.134.52-.334.74-.4h.005c.467-.135.835-.402 1.044-.7zm2.185 8.958c.037.6.343 1.245.882 1.377.588.134 1.434-.333 1.791-.765l.211-.01c.315-.007.577.01.847.268l.003.003c.208.199.305.53.391.876.085.4.154.78.409 1.066.486.527.645.906.636 1.14l.003-.007v.018l-.003-.012c-.015.262-.185.396-.498.595-.63.401-1.746.712-2.457 1.57-.618.737-1.37 1.14-2.036 1.191-.664.053-1.237-.2-1.574-.898l-.005-.003c-.21-.4-.12-1.025.056-1.69.176-.668.428-1.344.463-1.897.037-.714.076-1.335.195-1.814.12-.465.308-.797.641-.984l.045-.022zm-10.814.049h.01c.053 0 .105.005.157.014.376.055.706.333 1.023.752l.91 1.664.003.003c.243.533.754 1.064 1.189 1.637.434.598.77 1.131.729 1.57v.006c-.057.744-.48 1.148-1.125 1.294-.645.135-1.52.002-2.395-.464-.968-.536-2.118-.469-2.857-.602-.369-.066-.61-.2-.723-.4-.11-.2-.113-.602.123-1.23v-.004l.002-.003c.117-.334.03-.752-.027-1.118-.055-.401-.083-.71.043-.94.16-.334.396-.4.69-.533.294-.135.64-.202.915-.47h.002v-.002c.256-.268.445-.601.668-.838.19-.201.38-.336.663-.336zm7.159-9.074c-.435.201-.945.535-1.488.535-.542 0-.97-.267-1.28-.466-.154-.134-.28-.268-.373-.335-.164-.134-.144-.333-.074-.333.109.016.129.134.199.2.096.066.215.2.36.333.292.2.68.467 1.167.467.485 0 1.053-.267 1.398-.466.195-.135.445-.334.648-.467.156-.136.149-.267.279-.267.128.016.034.134-.147.332a8.097 8.097 0 01-.69.468zm-1.082-1.583V5.64c-.006-.02.013-.042.029-.05.074-.043.18-.027.26.004.063 0 .16.067.15.135-.006.049-.085.066-.135.066-.055 0-.092-.043-.141-.068-.052-.018-.146-.008-.163-.065zm-.551 0c-.02.058-.113.049-.166.066-.047.025-.086.068-.14.068-.05 0-.13-.02-.136-.068-.01-.066.088-.133.15-.133.08-.031.184-.047.259-.005.019.009.036.03.03.05v.02h.003z";

fn logo(path: &str) -> String {
    format!("<svg viewBox=\"0 0 24 24\" aria-hidden=\"true\"><path d=\"{path}\"/></svg>")
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn page(vi: bool, title: &str, body: &str) -> Response {
    let hash = super::sums::base64(&Sha256::digest(COPY_SCRIPT.as_bytes()));
    let csp = format!("default-src 'none'; style-src 'unsafe-inline'; script-src 'sha256-{hash}'; img-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'");
    let html = format!(
        "<!DOCTYPE html><html lang=\"{}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <meta name=\"referrer\" content=\"no-referrer\"><title>{}</title><style>{STYLE}</style></head><body><main>{body}</main><script>{COPY_SCRIPT}</script></body></html>",
        if vi { "vi" } else { "en" },
        escape(title),
    );
    let mut response = (StatusCode::OK, html).into_response();
    let h = response.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    h.insert("x-robots-tag", HeaderValue::from_static("noindex"));
    if let Ok(v) = HeaderValue::from_str(&csp) {
        h.insert(header::CONTENT_SECURITY_POLICY, v);
    }
    response
}

/// The page's texts, English and Vietnamese.
fn tr(vi: bool, en: &'static str, vn: &'static str) -> &'static str {
    if vi {
        vn
    } else {
        en
    }
}

fn expired_page(vi: bool) -> Response {
    let mut r = page(
        vi,
        tr(vi, "Link expired", "Link đã hết hạn"),
        &format!(
            "<h1>{}</h1><p class=\"lead\">{}</p>",
            tr(vi, "This link no longer works", "Link này không còn dùng được"),
            tr(vi, "It has expired, was used already or was cancelled. Ask the person who sent it for a new one.", "Link đã hết hạn, đã được dùng hoặc đã bị hủy. Hãy xin người gửi một link mới."),
        ),
    );
    *r.status_mut() = StatusCode::NOT_FOUND;
    r
}

fn copy_block(vi: bool, id: &str, text: &str) -> String {
    format!(
        "<code class=\"code\" id=\"{id}\">{}</code><button type=\"button\" data-copy=\"{id}\" data-done=\"{}\">{}</button>",
        escape(text),
        tr(vi, "Copied", "Đã sao chép"),
        tr(vi, "Copy", "Sao chép"),
    )
}

// GET /a/{code}
pub async fn page_handler(
    State(state): State<Arc<SignalingState>>,
    Path(code): Path<String>,
    uri: axum::http::Uri,
    headers: HeaderMap,
    extensions: axum::http::Extensions,
) -> Response {
    let vi = vietnamese(&headers);
    let token = match token_of(&state.db, &code).await {
        Ok(Some(t)) => t,
        Ok(None) => return expired_page(vi),
        Err(e) => {
            warn!("Add computer link: {e}");
            return (StatusCode::INTERNAL_SERVER_ERROR, "database error").into_response();
        }
    };
    let Some(code) = normalize(&code) else { return expired_page(vi) };
    let Some(join) = join_code(&token, &headers, &extensions, uri.authority().map(|a| a.as_str())).await else {
        return (StatusCode::BAD_REQUEST, "bad Host header").into_response();
    };
    let version = env!("CARGO_PKG_VERSION");
    let release = format!("{}v{version}/", updater::DOWNLOAD_PREFIX);
    let os = os_of(&headers);
    let (apple, tux) = (logo(LOGO_APPLE), logo(LOGO_LINUX));
    let paste_step = format!(
        "<li><b>{}</b>{}{}</li>",
        tr(vi, "Join this server", "Nối vào máy chủ này"),
        tr(vi, "Open <i>Lunaris Agent</i> (in the applications menu), choose <i>Join code</i>, paste this code and press <i>Join</i>:", "Mở <i>Lunaris Agent</i> (trong menu ứng dụng), chọn <i>Mã tham gia</i>, dán mã này rồi bấm <i>Tham gia</i>:"),
        copy_block(vi, "join", &join),
    );
    let steps = match os {
        Os::Windows => format!(
            "<ol><li><b>{}</b><a class=\"btn\" href=\"/a/{code}/Lunaris-Agent-Setup.exe\" download>{}{}</a></li>\
             <li><b>{}</b>{}<p class=\"note\">{}</p></li><li><b>{}</b>{}</li></ol>",
            tr(vi, "Download the installer", "Tải bộ cài"),
            logo(LOGO_WINDOWS),
            tr(vi, "Download Lunaris Agent", "Tải Lunaris Agent"),
            tr(vi, "Open the downloaded file", "Mở file vừa tải về"),
            tr(vi, "Windows asks whether to let it make changes: choose <i>Yes</i>. Then <i>Next</i> until <i>Finish</i>.", "Windows hỏi có cho phép ứng dụng thay đổi máy không: bấm <i>Có</i>. Sau đó bấm <i>Next</i> cho tới <i>Finish</i>."),
            tr(vi, "If Windows says it protected your PC: choose <i>More info</i>, then <i>Run anyway</i>.", "Nếu Windows báo \"Windows đã bảo vệ máy tính của bạn\": bấm <i>Thông tin bổ sung</i> rồi <i>Vẫn chạy</i>."),
            tr(vi, "That's all", "Xong"),
            tr(vi, "This computer shows up for the person who sent you the link. Nothing else to do.", "Máy này sẽ tự hiện ra với người đã gửi link cho bạn. Không cần làm gì thêm."),
        ),
        Os::Mac => format!(
            "<ol><li><b>{}</b><a class=\"btn\" href=\"{release}Lunaris-{version}-macos-arm64.zip\">{apple}{}</a><a class=\"btn alt\" href=\"{release}Lunaris-{version}-macos-x86_64.zip\">{apple}{}</a>\
             <p class=\"note\">{}</p></li>{paste_step}</ol>",
            tr(vi, "Download Lunaris", "Tải Lunaris"),
            tr(vi, "Mac with Apple chip (M1 and later)", "Mac chip Apple (M1 trở lên)"),
            tr(vi, "Mac with Intel", "Mac chip Intel"),
            tr(vi, "Open the downloaded file and move Lunaris to Applications.", "Mở file vừa tải và kéo Lunaris vào thư mục Ứng dụng (Applications)."),
        ),
        Os::Linux => format!(
            "<ol><li><b>{}</b><a class=\"btn\" href=\"{release}lunaris-agent_{version}_amd64.deb\">{tux}{}</a><a class=\"btn alt\" href=\"{release}lunaris-agent-linux-x86_64.AppImage\">{tux}AppImage</a>\
             <p class=\"note\">{}</p></li>{paste_step}</ol>",
            tr(vi, "Download and install Lunaris Agent", "Tải và cài Lunaris Agent"),
            tr(vi, "Ubuntu, Mint, Debian (.deb)", "Ubuntu, Mint, Debian (.deb)"),
            tr(vi, "Open the .deb file to install it with the software installer.", "Mở file .deb để cài bằng trình cài phần mềm."),
        ),
        Os::Other => format!(
            "<p class=\"lead bad\">{}</p><p>{}</p>{}",
            tr(vi, "Open this link on the computer you want to add (Windows, macOS or Linux), not on a phone.", "Hãy mở link này trên máy tính cần thêm (Windows, macOS hoặc Linux), không phải trên điện thoại."),
            tr(vi, "The link:", "Link:"),
            copy_block(vi, "link", &format!("/a/{code}")),
        ),
    };
    info!("Add computer link {code} opened ({os:?})");
    page(
        vi,
        tr(vi, "Add this computer to Lunaris", "Thêm máy này vào Lunaris"),
        &format!(
            "<h1>{}</h1><p class=\"lead\">{}</p>{steps}",
            tr(vi, "Add this computer to Lunaris", "Thêm máy này vào Lunaris"),
            tr(vi, "After these steps this computer can be reached from Lunaris. Do this only if you know who sent you the link.", "Làm xong các bước dưới đây, máy này sẽ được điều khiển từ xa qua Lunaris. Chỉ làm khi bạn biết ai đã gửi link này."),
        ),
    )
}

// GET /a/{code}/{file}
pub async fn installer_handler(
    State(state): State<Arc<SignalingState>>,
    Path((code, _file)): Path<(String, String)>,
    uri: axum::http::Uri,
    headers: HeaderMap,
    extensions: axum::http::Extensions,
) -> Response {
    let vi = vietnamese(&headers);
    let token = match token_of(&state.db, &code).await {
        Ok(Some(t)) => t,
        Ok(None) => return expired_page(vi),
        Err(e) => {
            warn!("Add computer link: {e}");
            return (StatusCode::INTERNAL_SERVER_ERROR, "database error").into_response();
        }
    };
    let Some(join) = join_code(&token, &headers, &extensions, uri.authority().map(|a| a.as_str())).await else {
        return (StatusCode::BAD_REQUEST, "bad Host header").into_response();
    };
    match windows_installer().await {
        Ok(installer) => {
            info!("Add computer link {}: the Windows installer was downloaded", normalize(&code).unwrap_or_default());
            let body = with_trailer(&installer, &join);
            let mut response = (StatusCode::OK, body).into_response();
            let h = response.headers_mut();
            h.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/vnd.microsoft.portable-executable"));
            h.insert(header::CONTENT_DISPOSITION, HeaderValue::from_static("attachment; filename=\"Lunaris-Agent-Setup.exe\""));
            h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            response
        }
        Err(e) => {
            warn!("Add computer link: no Windows installer to give: {e}");
            let mut r = page(
                vi,
                "Lunaris",
                &format!(
                    "<h1>{}</h1><p class=\"lead\">{}</p><p class=\"note\">{}</p>",
                    tr(vi, "The installer could not be prepared", "Chưa chuẩn bị được bộ cài"),
                    tr(vi, "The server could not get the installer. Try again in a moment, or ask the person who sent the link.", "Máy chủ chưa lấy được bộ cài. Hãy thử lại sau ít phút, hoặc báo người đã gửi link."),
                    escape(&e),
                ),
            );
            *r.status_mut() = StatusCode::SERVICE_UNAVAILABLE;
            r
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_short_stable_and_forgiving() {
        let code = code_of("lit_0123456789abcdef0123456789abcdef");
        assert_eq!(code.len(), CODE_LEN + 1);
        assert_eq!(code, code_of("lit_0123456789abcdef0123456789abcdef"));
        assert_ne!(code, code_of("lit_0123456789abcdef0123456789abcdee"));
        assert_eq!(normalize(&code.to_lowercase().replace('-', "")).as_deref(), Some(code.as_str()));
        assert_eq!(normalize("O1IL0-ABCDE").as_deref(), Some("01110-ABCDE"));
        for bad in ["", "ABCDE", "ABCDE-FGHJKM", "ABCDE-FGHJU", "../../etc"] {
            assert_eq!(normalize(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_join_code_follows_the_installer() {
        let out = with_trailer(b"MZ installer bytes", "LJ1.abc");
        assert!(out.starts_with(b"MZ installer bytes"));
        assert!(out.ends_with(b"\r\n#LUNARIS-JOIN LJ1.abc\r\n"));
    }

    #[test]
    fn the_page_fits_the_computer_it_is_opened_on() {
        let with = |ua: &str| {
            let mut h = HeaderMap::new();
            h.insert(header::USER_AGENT, HeaderValue::from_str(ua).unwrap());
            os_of(&h)
        };
        assert_eq!(with("Mozilla/5.0 (Windows NT 10.0; Win64; x64)"), Os::Windows);
        assert_eq!(with("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)"), Os::Mac);
        assert_eq!(with("Mozilla/5.0 (X11; Linux x86_64)"), Os::Linux);
        assert_eq!(with("Mozilla/5.0 (Linux; Android 14)"), Os::Other);
        assert_eq!(with("Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X)"), Os::Other);
    }
}
