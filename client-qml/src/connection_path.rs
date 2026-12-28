//! How the stream travels, for the statistics' "Network" row: the same
//! names as the web client's (web/src/iceServers.ts `connectionPath`,
//! StreamPlayer.tsx): "Relay (<TURN host>)", "LAN", "VPN",
//! "Internet (STUN)" or "Internet (direct)".

use rtc::statistics::stats::ice_candidate_pair::{RTCIceCandidatePairStats, RTCStatsIceCandidatePairState};
use webrtc::peer_connection::{RTCIceCandidateType, RTCStatsReport, RTCStatsReportEntry};

/// The candidate pair in use: the transport's selected pair, as the web
/// takes `RTCTransportStats.selectedCandidatePairId`.
///
/// webrtc-rs marks every pair it has ever selected `nominated` and never
/// clears it: the first nominated pair found (the report is a hash map) was
/// often a pair from before, a direct one while the stream went through a
/// relay. Without a selected pair id, a nominated pair that succeeded.
pub fn selected_pair(stats: &RTCStatsReport) -> Option<&RTCIceCandidatePairStats> {
    if let Some(id) = stats.transport().map(|t| t.selected_candidate_pair_id.as_str()).filter(|id| !id.is_empty()) {
        if let Some(RTCStatsReportEntry::IceCandidatePair(pair)) = stats.get(id) {
            return Some(pair);
        }
    }
    stats.candidate_pairs().find(|pair| {
        pair.nominated && pair.state == RTCStatsIceCandidatePairState::Succeeded
    })
}

/// The candidate `id` of a pair. The pair names it by its own id, the
/// report keeps it under "RTCLocalIceCandidate_<id>" (rtc 0.21,
/// peer_connection/internal.rs), or "RTCRemoteIceCandidate_<id>".
pub fn candidate<'a>(stats: &'a RTCStatsReport, id: &str) -> Option<&'a RTCStatsReportEntry> {
    stats
        .get(id)
        .or_else(|| stats.get(&format!("RTCLocalIceCandidate_{id}")))
        .or_else(|| stats.get(&format!("RTCRemoteIceCandidate_{id}")))
}

/// The "Network" row's text for the pair in use; `None` before there is one.
pub fn connection_label(stats: &RTCStatsReport) -> Option<String> {
    let pair = selected_pair(stats)?;
    let local = match candidate(stats, &pair.local_candidate_id) {
        Some(RTCStatsReportEntry::LocalCandidate(c)) => c,
        _ => return None,
    };
    let remote = match candidate(stats, &pair.remote_candidate_id) {
        Some(RTCStatsReportEntry::RemoteCandidate(c)) => c,
        _ => return None,
    };
    Some(label(
        &PathEnd { kind: kind_name(local.candidate_type), address: local.address.as_deref().unwrap_or(""), url: &local.url },
        &PathEnd { kind: kind_name(remote.candidate_type), address: remote.address.as_deref().unwrap_or(""), url: &remote.url },
    ))
}

fn kind_name(kind: RTCIceCandidateType) -> &'static str {
    match kind {
        RTCIceCandidateType::Host => "host",
        RTCIceCandidateType::Srflx => "srflx",
        RTCIceCandidateType::Prflx => "prflx",
        RTCIceCandidateType::Relay => "relay",
        _ => "",
    }
}

/// One end of the pair: its candidate type ("host", "srflx", "prflx",
/// "relay"), address and, for this side's relay candidate, the TURN URL.
pub struct PathEnd<'a> {
    pub kind: &'a str,
    pub address: &'a str,
    pub url: &'a str,
}

/// Which way the picture may travel, chosen for a computer (the web page's
/// Stream settings, Network: web/src/iceServers.ts `ConnectionPath`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Path {
    /// The best one there is.
    #[default]
    Auto,
    /// Only addresses of the LAN or a VPN: no server is asked.
    Lan,
    /// Straight between the two computers, never through a relay.
    Direct,
    /// Only through a TURN relay.
    Relay,
}

impl Path {
    /// The STUN and TURN servers to use on this path.
    pub fn servers(self, servers: Vec<common::RtcIceServer>) -> Vec<common::RtcIceServer> {
        match self {
            Path::Auto | Path::Relay => servers,
            Path::Lan => Vec::new(),
            Path::Direct => servers
                .into_iter()
                .filter_map(|mut s| {
                    s.urls.retain(|u| {
                        let u = u.trim().to_ascii_lowercase();
                        u.starts_with("stun:") || u.starts_with("stuns:")
                    });
                    (!s.urls.is_empty()).then(|| common::RtcIceServer { urls: s.urls, username: None, credential: None })
                })
                .collect(),
        }
    }

    /// Whether the other computer's candidate ("candidate:… typ host …") may
    /// be tried on this path.
    pub fn takes(self, candidate: &str) -> bool {
        let fields: Vec<&str> = candidate.split_whitespace().collect();
        let kind = fields.iter().position(|f| *f == "typ").and_then(|i| fields.get(i + 1)).copied().unwrap_or("");
        match self {
            Path::Auto | Path::Relay => true,
            Path::Direct => kind != "relay",
            Path::Lan => kind != "relay" && address_network(fields.get(4).copied().unwrap_or("")) != Network::Internet,
        }
    }
}

/// Which network an address is on.
#[derive(Debug, PartialEq, Eq)]
pub enum Network {
    Local,
    Lan,
    Vpn,
    Internet,
}

/// LAN: private IPv4 (10/8, 172.16/12, 192.168/16), link-local, IPv6 ULA
/// and link-local, mDNS names. VPN: 100.64.0.0/10 and fd7a:115c:a1e0::/48,
/// Tailscale's ranges; other VPNs on private addresses read as LAN
/// (web/src/iceServers.ts `addressNetwork`).
pub fn address_network(address: &str) -> Network {
    let ip = address.trim().trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase();
    if let Ok(v4) = ip.parse::<std::net::Ipv4Addr>() {
        let [a, b, _, _] = v4.octets();
        return if a == 127 {
            Network::Local
        } else if a == 100 && (64..=127).contains(&b) {
            Network::Vpn
        } else if a == 10 || (a == 172 && (16..=31).contains(&b)) || (a == 192 && b == 168) || (a == 169 && b == 254) {
            Network::Lan
        } else {
            Network::Internet
        };
    }
    if ip == "::1" {
        return Network::Local;
    }
    if ip.starts_with("fd7a:115c:a1e0:") {
        return Network::Vpn;
    }
    let b = ip.as_bytes();
    let ula = b.len() > 4 && b[0] == b'f' && (b[1] == b'c' || b[1] == b'd') && b[4] == b':';
    let link_local = ip.starts_with("fe8") || ip.starts_with("fe9") || ip.starts_with("fea") || ip.starts_with("feb");
    if ula || (link_local && b.len() > 4 && b[4] == b':') || ip.ends_with(".local") {
        return Network::Lan;
    }
    Network::Internet
}

/// The row's text: through a relay (which one, when this side allocated
/// it), else over the LAN, a VPN or the internet, judged by the other
/// end's address.
pub fn label(local: &PathEnd, remote: &PathEnd) -> String {
    if local.kind == "relay" || remote.kind == "relay" {
        let via = (local.kind == "relay")
            .then(|| turn_host(local.url))
            .flatten();
        return match via {
            Some(host) => format!("Relay ({host})"),
            None => "Relay".to_string(),
        };
    }
    match address_network(remote.address) {
        Network::Local | Network::Lan => "LAN".to_string(),
        Network::Vpn => "VPN".to_string(),
        Network::Internet if local.kind == "srflx" || remote.kind == "srflx" => "Internet (STUN)".to_string(),
        Network::Internet => "Internet (direct)".to_string(),
    }
}

/// The host of a `turn:`/`turns:` URL.
fn turn_host(url: &str) -> Option<String> {
    let lower = url.to_ascii_lowercase();
    let rest = lower.strip_prefix("turns:").or_else(|| lower.strip_prefix("turn:"))?;
    let rest = &url[url.len() - rest.len()..];
    let host: String = rest.chars().take_while(|c| *c != ':' && *c != '?').collect();
    (!host.is_empty()).then_some(host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chosen_path_takes_only_its_own() {
        let server = |url: &str| common::RtcIceServer { urls: vec![url.into()], username: Some("u".into()), credential: Some("c".into()) };
        let all = || vec![server("stun:s.example:3478"), server("turn:t.example:3478"), server("turns:t.example:443?transport=tcp")];
        let count = |path: Path| path.servers(all()).len();
        assert_eq!((count(Path::Auto), count(Path::Relay), count(Path::Direct), count(Path::Lan)), (3, 3, 1, 0));
        let line = |address: &str, kind: &str| format!("candidate:1 1 udp 2130706431 {address} 50000 typ {kind}");
        assert!(Path::Lan.takes(&line("192.168.1.4", "host")) && Path::Lan.takes(&line("100.70.0.1", "host")));
        assert!(!Path::Lan.takes(&line("203.0.113.9", "srflx")) && !Path::Lan.takes(&line("192.168.1.4", "relay")));
        assert!(Path::Direct.takes(&line("203.0.113.9", "srflx")) && !Path::Direct.takes(&line("203.0.113.9", "relay")));
        assert!(Path::Auto.takes(&line("203.0.113.9", "relay")) && Path::Relay.takes(&line("203.0.113.9", "relay")));
    }

    fn end<'a>(kind: &'a str, address: &'a str, url: &'a str) -> PathEnd<'a> {
        PathEnd { kind, address, url }
    }

    #[test]
    fn a_relay_is_named_with_its_server() {
        assert_eq!(label(&end("relay", "203.0.113.5", "turn:relay.example.com:3478?transport=udp"), &end("host", "192.168.1.5", "")), "Relay (relay.example.com)");
        assert_eq!(label(&end("host", "192.168.1.5", ""), &end("relay", "203.0.113.9", "")), "Relay");
        assert_eq!(label(&end("relay", "1.2.3.4", "turns:TURN.Example.org:5349"), &end("srflx", "5.6.7.8", "")), "Relay (TURN.Example.org)");
    }

    #[test]
    fn direct_paths_are_named_by_the_other_end() {
        assert_eq!(label(&end("host", "192.168.1.2", ""), &end("host", "192.168.1.9", "")), "LAN");
        assert_eq!(label(&end("host", "100.101.1.2", ""), &end("host", "100.80.3.4", "")), "VPN");
        assert_eq!(label(&end("srflx", "198.51.100.1", ""), &end("srflx", "203.0.113.7", "")), "Internet (STUN)");
        assert_eq!(label(&end("host", "198.51.100.1", ""), &end("host", "203.0.113.7", "")), "Internet (direct)");
        assert_eq!(label(&end("host", "fe80::1", ""), &end("host", "abcd.local", "")), "LAN");
        assert_eq!(label(&end("host", "::1", ""), &end("prflx", "127.0.0.1", "")), "LAN");
    }

    #[test]
    fn networks_of_addresses() {
        assert_eq!(address_network("172.16.0.1"), Network::Lan);
        assert_eq!(address_network("172.32.0.1"), Network::Internet);
        assert_eq!(address_network("100.63.0.1"), Network::Internet);
        assert_eq!(address_network("[fd7a:115c:a1e0::1]"), Network::Vpn);
        assert_eq!(address_network("fd12:3456::1"), Network::Lan);
        assert_eq!(address_network("2001:db8::1"), Network::Internet);
    }
}
