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

/// The "Network" row's text for the pair in use; `None` before there is one.
pub fn connection_label(stats: &RTCStatsReport) -> Option<String> {
    let pair = selected_pair(stats)?;
    let local = match stats.get(&pair.local_candidate_id) {
        Some(RTCStatsReportEntry::LocalCandidate(c)) => c,
        _ => return None,
    };
    let remote = match stats.get(&pair.remote_candidate_id) {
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
