//! Waking a computer that is off (Wake-on-LAN).
//!
//! Agents say their network cards (`AgentMessage::Sources` `interfaces`);
//! they are kept with the host (`hosts.interfaces`) for when it is off.
//! POST /api/hosts/{id}/wake, by anyone who may use that computer, sends the
//! "magic packets" for its MACs:
//! - from this server, to 255.255.255.255 and to the broadcast address of
//!   each of the computer's networks (works when the server is on that
//!   network, or a router forwards directed broadcasts);
//! - through up to `MAX_RELAYS` other computers that are online on the same
//!   network as it (`ServerToAgentMessage::Wake`): this reaches a computer
//!   in an office whose server is elsewhere.
//!
//! The computer must allow it (Wake-on-LAN on in its firmware and network
//! card); a computer on Wi-Fi seldom wakes.

use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use common::{NetInterface, ServerToAgentMessage};
use serde_json::json;
use tracing::{info, warn};

use crate::auth::AuthenticatedUser;
use crate::signaling::SignalingState;

/// Online computers asked to send the packets, at most.
pub const MAX_RELAYS: usize = 3;
/// One wake per computer in this time (from anyone).
const MIN_INTERVAL: Duration = Duration::from_secs(5);
/// Cards kept per computer.
const MAX_CARDS: usize = 16;

static LAST_WAKE: Mutex<Option<HashMap<String, Instant>>> = Mutex::new(None);

/// The cards an agent said that are ones (a real MAC, an IPv4 address and
/// a prefix), at most `MAX_CARDS`.
pub fn checked(cards: Vec<NetInterface>) -> Vec<NetInterface> {
    let mut out: Vec<NetInterface> = Vec::new();
    for card in cards {
        let Some(mac) = common::parse_mac(&card.mac) else { continue };
        let Ok(ip) = card.ip.parse::<Ipv4Addr>() else { continue };
        if !(1..=32).contains(&card.prefix) {
            continue;
        }
        let card = NetInterface { ip: ip.to_string(), prefix: card.prefix, mac: common::format_mac(&mac) };
        if !out.contains(&card) {
            out.push(card);
        }
        if out.len() == MAX_CARDS {
            break;
        }
    }
    out
}

/// An agent said its cards: kept with its host. An agent from before this
/// says none, and what was kept stays.
pub(crate) async fn interfaces_announced(state: &Arc<SignalingState>, agent_id: &str, cards: Vec<NetInterface>) {
    let cards = checked(cards);
    if cards.is_empty() {
        return;
    }
    let Ok(text) = serde_json::to_string(&cards) else { return };
    if let Err(e) = sqlx::query("UPDATE hosts SET interfaces = ? WHERE id = ?").bind(text).bind(agent_id).execute(&state.db).await {
        warn!("The network cards of {} could not be saved: {}", agent_id, e);
    }
}

async fn cards_of(state: &SignalingState, host_id: &str) -> Result<Vec<NetInterface>, sqlx::Error> {
    let text: Option<Option<String>> =
        sqlx::query_scalar("SELECT interfaces FROM hosts WHERE id = ?").bind(host_id).fetch_optional(&state.db).await?;
    Ok(text.flatten().and_then(|t| serde_json::from_str(&t).ok()).map(checked).unwrap_or_default())
}

/// The ids of the computers whose cards are known (they can be woken).
pub(crate) async fn wakeable(state: &SignalingState) -> std::collections::HashSet<String> {
    sqlx::query_scalar::<_, String>("SELECT id FROM hosts WHERE interfaces IS NOT NULL AND interfaces <> '[]'")
        .fetch_all(&state.db)
        .await
        .unwrap_or_default()
        .into_iter()
        .collect()
}

/// The MACs of `cards`, each once.
pub fn macs_of(cards: &[NetInterface]) -> Vec<String> {
    let mut macs: Vec<String> = Vec::new();
    for card in cards {
        if !macs.contains(&card.mac) {
            macs.push(card.mac.clone());
        }
    }
    macs.truncate(ServerToAgentMessage::MAX_WAKE_MACS);
    macs
}

/// Of `online` (id, cards), those on a network of `target`, at most `MAX_RELAYS`.
pub fn relays_for(target: &[NetInterface], online: &[(String, Vec<NetInterface>)]) -> Vec<String> {
    online
        .iter()
        .filter(|(_, cards)| cards.iter().any(|c| target.iter().any(|t| t.same_network(c))))
        .map(|(id, _)| id.clone())
        .take(MAX_RELAYS)
        .collect()
}

/// Whether a card's whole network is a private (RFC 1918) or link-local
/// one: what an agent says of its cards is not trusted to name a network on
/// the internet, where this server would otherwise send packets (issue #12).
fn private_network(card: &NetInterface) -> bool {
    let Ok(ip) = card.ip.parse::<Ipv4Addr>() else { return false };
    let o = ip.octets();
    let (inside, at_least) = match o {
        [10, ..] => (true, 8),
        [172, b, ..] if (16..=31).contains(&b) => (true, 12),
        [192, 168, ..] => (true, 16),
        [169, 254, ..] => (true, 16),
        _ => (false, 32),
    };
    // A shorter prefix would reach past the range (10.0.0.1/1 is half the
    // internet).
    inside && card.prefix >= at_least && card.prefix <= 32
}

/// Where this server sends the packets: 255.255.255.255 (not routed past
/// the server's own networks) and the broadcast addresses of the target's
/// private networks.
pub fn server_targets(target: &[NetInterface]) -> Vec<Ipv4Addr> {
    let mut out = vec![Ipv4Addr::BROADCAST];
    for b in target.iter().filter(|c| private_network(c)).filter_map(NetInterface::broadcast) {
        if !out.contains(&b) {
            out.push(b);
        }
    }
    out
}

async fn send_from_server(macs: &[String], targets: &[Ipv4Addr]) -> usize {
    let Ok(socket) = tokio::net::UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await else { return 0 };
    if socket.set_broadcast(true).is_err() {
        return 0;
    }
    let mut sent = 0;
    for round in 0..3 {
        if round > 0 {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        for mac in macs.iter().filter_map(|m| common::parse_mac(m)) {
            let packet = common::magic_packet(&mac);
            for ip in targets {
                for port in [9u16, 7] {
                    if socket.send_to(&packet, SocketAddr::from((*ip, port))).await.is_ok() {
                        sent += 1;
                    }
                }
            }
        }
    }
    sent
}

fn refused(status: StatusCode, code: &str, message: &str) -> Response {
    (status, Json(json!({ "error": message, "code": code }))).into_response()
}

/// POST /api/hosts/{id}/wake
pub async fn wake(user: AuthenticatedUser, Path(host_id): Path<String>, State(state): State<Arc<SignalingState>>) -> Response {
    if !crate::security::may_use_host(&state.db, &user.user_id, &host_id).await {
        return refused(StatusCode::FORBIDDEN, "no_access", "You don't have access to this computer.");
    }
    if state.agents.read().unwrap().contains_key(&host_id) {
        return refused(StatusCode::CONFLICT, "online", "This computer is already on.");
    }
    let cards = match cards_of(&state, &host_id).await {
        Ok(cards) => cards,
        Err(e) => {
            warn!("Database error: {}", e);
            return refused(StatusCode::INTERNAL_SERVER_ERROR, "database", "Internal Database Error");
        }
    };
    let macs = macs_of(&cards);
    if macs.is_empty() {
        return refused(
            StatusCode::CONFLICT,
            "unknown",
            "This computer's network card is not known yet: its agent must be updated and connect once.",
        );
    }
    {
        let now = Instant::now();
        let mut guard = LAST_WAKE.lock().unwrap();
        let last = guard.get_or_insert_with(HashMap::new);
        last.retain(|_, t| now.duration_since(*t) < MIN_INTERVAL);
        if last.contains_key(&host_id) {
            return refused(StatusCode::TOO_MANY_REQUESTS, "too_soon", "Already sent: wait a few seconds.");
        }
        last.insert(host_id.clone(), now);
    }

    // Online computers on the same network send them too.
    let online: Vec<String> = state.agents.read().unwrap().keys().filter(|id| **id != host_id).cloned().collect();
    let mut candidates: Vec<(String, Vec<NetInterface>)> = Vec::new();
    for id in online {
        if let Ok(c) = cards_of(&state, &id).await {
            if !c.is_empty() {
                candidates.push((id, c));
            }
        }
    }
    let relays = relays_for(&cards, &candidates);
    let mut relay_names: Vec<String> = Vec::new();
    for id in &relays {
        let tx = state.agents.read().unwrap().get(id).cloned();
        if let Some(tx) = tx {
            if tx.send(ServerToAgentMessage::Wake { macs: macs.clone(), requester: Some(user.username.clone()) }).is_ok() {
                relay_names.push(crate::audit::host_name(&state.db, id).await.unwrap_or_else(|| id.clone()));
            }
        }
    }
    let sent = send_from_server(&macs, &server_targets(&cards)).await;
    info!("Wake-on-LAN for {} asked by {}: {} packet(s) from the server, through {:?}", host_id, user.username, sent, relay_names);
    state.audit.action(
        &user.user_id,
        &user.username,
        crate::audit::kind::HOST_WAKE,
        Some(&host_id),
        json!({ "relays": relay_names, "from_server": sent > 0 }),
    );
    Json(json!({ "sent": true, "from_server": sent > 0, "relays": relay_names })).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(ip: &str, prefix: u8, mac: &str) -> NetInterface {
        NetInterface { ip: ip.into(), prefix, mac: mac.into() }
    }

    #[test]
    fn only_real_cards_are_kept() {
        let kept = checked(vec![
            card("192.168.1.5", 24, "AA-BB-CC-DD-EE-F0"),
            card("192.168.1.5", 24, "aa:bb:cc:dd:ee:f0"),
            card("fe80::1", 64, "aa:bb:cc:dd:ee:f1"),
            card("192.168.1.6", 0, "aa:bb:cc:dd:ee:f2"),
            card("192.168.1.7", 24, "ff:ff:ff:ff:ff:ff"),
            card("<script>", 24, "aa:bb:cc:dd:ee:f3"),
        ]);
        assert_eq!(kept, vec![card("192.168.1.5", 24, "aa:bb:cc:dd:ee:f0")]);
        let many: Vec<NetInterface> = (0..40).map(|i| card(&format!("10.0.0.{i}"), 24, &format!("02:00:00:00:00:{i:02x}"))).collect();
        assert_eq!(checked(many).len(), MAX_CARDS);
    }

    #[test]
    fn relays_are_on_the_same_network() {
        let target = vec![card("192.168.10.45", 24, "aa:bb:cc:dd:ee:f0")];
        let online = vec![
            ("far".to_string(), vec![card("10.0.0.2", 24, "02:00:00:00:00:01")]),
            ("near".to_string(), vec![card("10.0.0.3", 24, "02:00:00:00:00:02"), card("192.168.10.7", 24, "02:00:00:00:00:03")]),
            ("near2".to_string(), vec![card("192.168.10.8", 24, "02:00:00:00:00:04")]),
            ("near3".to_string(), vec![card("192.168.10.9", 24, "02:00:00:00:00:05")]),
            ("near4".to_string(), vec![card("192.168.10.10", 24, "02:00:00:00:00:06")]),
        ];
        assert_eq!(relays_for(&target, &online), vec!["near", "near2", "near3"]);
        assert_eq!(server_targets(&target), vec![Ipv4Addr::BROADCAST, Ipv4Addr::new(192, 168, 10, 255)]);
        assert_eq!(macs_of(&[card("1.1.1.1", 24, "aa:bb:cc:dd:ee:f0"), card("1.1.1.2", 24, "aa:bb:cc:dd:ee:f0")]), vec!["aa:bb:cc:dd:ee:f0"]);
    }

    #[test]
    fn packets_go_to_private_networks_only() {
        // Issue #12: a card on a public network adds no address.
        assert_eq!(server_targets(&[card("8.8.8.1", 30, "aa:bb:cc:dd:ee:f0")]), vec![Ipv4Addr::BROADCAST]);
        // Nor a private address with a prefix that reaches past its range.
        assert_eq!(server_targets(&[card("10.0.0.1", 1, "aa:bb:cc:dd:ee:f0")]), vec![Ipv4Addr::BROADCAST]);
        assert_eq!(server_targets(&[card("172.16.0.1", 8, "aa:bb:cc:dd:ee:f0")]), vec![Ipv4Addr::BROADCAST]);
        assert_eq!(
            server_targets(&[
                card("10.1.2.3", 8, "aa:bb:cc:dd:ee:f0"),
                card("172.20.0.5", 16, "aa:bb:cc:dd:ee:f1"),
                card("169.254.3.4", 16, "aa:bb:cc:dd:ee:f2"),
                card("100.64.0.9", 10, "aa:bb:cc:dd:ee:f3"),
            ]),
            vec![
                Ipv4Addr::BROADCAST,
                Ipv4Addr::new(10, 255, 255, 255),
                Ipv4Addr::new(172, 20, 255, 255),
                Ipv4Addr::new(169, 254, 255, 255),
            ]
        );
    }

    #[tokio::test]
    async fn cards_are_kept_and_a_computer_without_them_cannot_be_woken() {
        let db = crate::security::tests::test_db().await;
        let state = Arc::new(SignalingState::new(db, "t".into(), None));
        sqlx::query("INSERT INTO hosts (id, name, status) VALUES ('h1', 'H1', 'Offline'), ('h2', 'H2', 'Offline')")
            .execute(&state.db)
            .await
            .unwrap();
        interfaces_announced(&state, "h1", vec![card("192.168.10.45", 24, "AA:BB:CC:DD:EE:F0")]).await;
        // An older agent says none: what was kept stays.
        interfaces_announced(&state, "h1", vec![]).await;
        assert_eq!(cards_of(&state, "h1").await.unwrap(), vec![card("192.168.10.45", 24, "aa:bb:cc:dd:ee:f0")]);
        let can = wakeable(&state).await;
        assert!(can.contains("h1") && !can.contains("h2"));
    }
}
