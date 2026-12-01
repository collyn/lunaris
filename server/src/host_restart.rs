//! Restarting a computer (or only its agent) from the web.
//!
//! POST /api/hosts/{id}/restart `{"what": "computer"|"agent", "confirm": bool}`,
//! by administrators only (it ends everyone's sessions there and loses
//! unsaved work, like an agent update). When other people are connected to
//! it, the first
//! ask answers 409 `others` with how many, and the page asks again with
//! `confirm`. The agent answers before it restarts
//! (`AgentMessage::RestartAnswer`); the viewer's page then waits for the
//! computer to come back and connects again. The person at the computer can
//! turn this off (`lunaris-agent set server-restart deny`).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use common::ServerToAgentMessage;
use serde::Deserialize;
use serde_json::json;
use tokio::sync::oneshot;
use tracing::info;

use crate::signaling::SignalingState;

#[cfg(not(test))]
const ANSWER_TIMEOUT: Duration = Duration::from_secs(15);
#[cfg(test)]
const ANSWER_TIMEOUT: Duration = Duration::from_millis(300);

struct Answer {
    error: Option<String>,
    code: Option<String>,
}

/// Requests waiting for their agent: request id -> (the agent asked, who waits).
#[derive(Default)]
pub struct Pending(Mutex<HashMap<String, (String, oneshot::Sender<Answer>)>>);

struct Waiting<'a> {
    state: &'a SignalingState,
    request_id: String,
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        self.state.host_restarts.0.lock().unwrap().remove(&self.request_id);
    }
}

/// An agent answered. Only the agent that was asked is believed.
pub(crate) fn answered(state: &Arc<SignalingState>, agent_id: &str, request_id: &str, error: Option<String>, code: Option<String>) {
    let mut pending = state.host_restarts.0.lock().unwrap();
    if !pending.get(request_id).is_some_and(|(asked, _)| asked == agent_id) {
        return;
    }
    if let Some((_, waiting)) = pending.remove(request_id) {
        let _ = waiting.send(Answer { error, code });
    }
}

fn refused(status: StatusCode, code: &str, text: &str) -> Response {
    (status, Json(json!({ "error": text, "code": code }))).into_response()
}

const OFFLINE: &str = "That computer is offline.";
const TOO_OLD: &str = "That computer's agent is from before restarts from the web, or the computer does not allow them (lunaris-agent set server-restart allow there).";
const NO_ANSWER: &str = "That computer did not answer in time.";

#[derive(Deserialize)]
pub struct RestartBody {
    pub what: String,
    /// The person asking was told others are connected, and goes on.
    #[serde(default)]
    pub confirm: bool,
}

/// Other people's connections to `host_id` (stream or file sessions).
fn others_connected(state: &SignalingState, host_id: &str, user_id: &str) -> usize {
    let owners = state.client_connections.read().unwrap();
    let mut users: HashSet<String> = HashSet::new();
    for map in [&state.client_to_agent, &state.file_sessions] {
        for (conn, host) in map.read().unwrap().iter() {
            if host == host_id {
                if let Some(u) = owners.get(conn).filter(|u| *u != user_id) {
                    users.insert(u.clone());
                }
            }
        }
    }
    users.len()
}

/// POST /api/hosts/{id}/restart
pub async fn restart(
    admin: crate::auth::AdminUser,
    Path(host_id): Path<String>,
    State(state): State<Arc<SignalingState>>,
    Json(body): Json<RestartBody>,
) -> Response {
    let user = admin;
    let what = match body.what.as_str() {
        common::RESTART_COMPUTER => common::RESTART_COMPUTER,
        common::RESTART_AGENT => common::RESTART_AGENT,
        _ => return refused(StatusCode::BAD_REQUEST, common::RESTART_INVALID, "Restart what? (computer or agent)"),
    };
    restart_as(&state, &host_id, what, body.confirm, &user.user_id, &user.username).await
}

async fn restart_as(state: &Arc<SignalingState>, host_id: &str, what: &'static str, confirm: bool, user_id: &str, username: &str) -> Response {
    // The server's own gateway runs on the server: never restarted from here.
    if state.gateway.is_gateway(host_id) {
        return refused(StatusCode::CONFLICT, common::RESTART_NOT_ALLOWED, "This is the server gateway: it cannot be restarted from here.");
    }
    let agent = state.agents.read().unwrap().get(host_id).cloned();
    let Some(agent) = agent else {
        return refused(StatusCode::CONFLICT, "offline", OFFLINE);
    };
    let can: Option<bool> = sqlx::query_scalar("SELECT agent_remote_restart FROM hosts WHERE id = ?")
        .bind(host_id)
        .fetch_optional(&state.db)
        .await
        .ok()
        .flatten()
        .flatten();
    if can != Some(true) {
        return refused(StatusCode::CONFLICT, common::RESTART_NOT_ALLOWED, TOO_OLD);
    }
    let others = others_connected(state, host_id, user_id);
    if others > 0 && !confirm {
        return (
            StatusCode::CONFLICT,
            Json(json!({ "error": "Other people are connected to this computer.", "code": "others", "others": others })),
        )
            .into_response();
    }
    let request_id = uuid::Uuid::new_v4().to_string();
    let (answer_tx, answer_rx) = oneshot::channel();
    state.host_restarts.0.lock().unwrap().insert(request_id.clone(), (host_id.to_string(), answer_tx));
    let _waiting = Waiting { state, request_id: request_id.clone() };
    info!("Restart of the {} of {} asked for by {}", what, host_id, username);
    // Every request that got this far is in the access log, whatever came of
    // it: the agent starts the restart before it answers, so one that did not
    // answer in time may well be restarting (issue #7). `answered: false`
    // says so; the web page shows it as "no answer", not as done.
    let record = |detail: serde_json::Value| {
        state.audit.action(user_id, username, crate::audit::kind::HOST_RESTART, Some(host_id), detail);
    };
    if agent.send(ServerToAgentMessage::Restart { request_id, what: what.to_string(), requester: Some(username.to_string()) }).is_err() {
        // The agent's connection was gone: it was never asked.
        record(json!({ "what": what, "done": false, "others": others }));
        return refused(StatusCode::CONFLICT, "offline", OFFLINE);
    }
    let answer = match tokio::time::timeout(ANSWER_TIMEOUT, answer_rx).await {
        Ok(Ok(answer)) => answer,
        Ok(Err(_)) => {
            record(json!({ "what": what, "answered": false, "others": others }));
            return refused(StatusCode::CONFLICT, "offline", OFFLINE);
        }
        Err(_) => {
            record(json!({ "what": what, "answered": false, "others": others }));
            return refused(StatusCode::GATEWAY_TIMEOUT, "timeout", NO_ANSWER);
        }
    };
    let done = answer.error.is_none();
    record(json!({ "what": what, "done": done, "others": others }));
    if let Some(error) = answer.error {
        let code = answer.code.unwrap_or_else(|| common::RESTART_FAILED.to_string());
        let status = if code == common::RESTART_NOT_ALLOWED { StatusCode::FORBIDDEN } else { StatusCode::BAD_GATEWAY };
        let text: String = error.chars().take(400).collect();
        return refused(status, &code, &text);
    }
    Json(json!({ "restarting": what })).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::AgentMessage;

    async fn state() -> Arc<SignalingState> {
        let db = crate::security::tests::test_db().await;
        Arc::new(SignalingState::new(db, "t".into(), None))
    }

    async fn host(state: &Arc<SignalingState>, id: &str, can: Option<bool>) {
        sqlx::query("INSERT OR REPLACE INTO hosts (id, name, status, agent_remote_restart) VALUES (?, ?, 'Online', ?)")
            .bind(id)
            .bind(id)
            .bind(can)
            .execute(&state.db)
            .await
            .unwrap();
    }

    async fn body(response: Response) -> (StatusCode, serde_json::Value) {
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), 1 << 20).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null))
    }

    #[tokio::test]
    async fn the_agent_is_asked_and_its_answer_is_passed_on() {
        let state = state().await;
        host(&state, "h1", Some(true)).await;
        let (tx, mut rx) = crate::queue::channel::<ServerToAgentMessage>();
        state.agents.write().unwrap().insert("h1".into(), tx);
        let agent_state = state.clone();
        let agent = tokio::spawn(async move {
            loop {
                if let Some(ServerToAgentMessage::Restart { request_id, what, requester }) = rx.rx_try() {
                    assert_eq!(what, "computer");
                    assert_eq!(requester.as_deref(), Some("alice"));
                    // Another agent cannot answer for it.
                    crate::signaling::agent_message(&agent_state, "h2", AgentMessage::RestartAnswer { request_id: request_id.clone(), error: Some("x".into()), code: None }).await;
                    crate::signaling::agent_message(&agent_state, "h1", AgentMessage::RestartAnswer { request_id, error: None, code: None }).await;
                    return;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        });
        let (status, json) = body(restart_as(&state, "h1", "computer", false, "u1", "alice").await).await;
        agent.await.unwrap();
        assert_eq!(status, StatusCode::OK, "{json}");
        assert_eq!(json["restarting"], "computer");
        state.audit.flush(&state.db).await;
        let rows = crate::audit::query(&state.db, &crate::audit::Filter { kinds: Some("host_restart".into()), ..Default::default() }, 10).await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].detail["done"], true);
    }

    #[tokio::test]
    async fn refused_when_offline_too_old_or_others_are_on_it() {
        let state = state().await;
        host(&state, "h1", None).await;
        let (status, json) = body(restart_as(&state, "h1", "computer", false, "u1", "alice").await).await;
        assert_eq!((status, json["code"].as_str()), (StatusCode::CONFLICT, Some("offline")));

        let (tx, _rx) = crate::queue::channel::<ServerToAgentMessage>();
        state.agents.write().unwrap().insert("h1".into(), tx);
        let (_, json) = body(restart_as(&state, "h1", "computer", false, "u1", "alice").await).await;
        assert_eq!(json["code"], common::RESTART_NOT_ALLOWED);

        host(&state, "h1", Some(true)).await;
        state.client_connections.write().unwrap().insert("c2".into(), "u2".into());
        state.client_to_agent.write().unwrap().insert("c2".into(), "h1".into());
        state.client_connections.write().unwrap().insert("c1".into(), "u1".into());
        state.client_to_agent.write().unwrap().insert("c1".into(), "h1".into());
        let (status, json) = body(restart_as(&state, "h1", "agent", false, "u1", "alice").await).await;
        assert_eq!((status, json["code"].as_str(), json["others"].as_u64()), (StatusCode::CONFLICT, Some("others"), Some(1)));
        // Confirmed: asked, and with no answer in time, said so.
        let (status, json) = body(restart_as(&state, "h1", "agent", true, "u1", "alice").await).await;
        assert_eq!((status, json["code"].as_str()), (StatusCode::GATEWAY_TIMEOUT, Some("timeout")));
        assert!(state.host_restarts.0.lock().unwrap().is_empty());
    }

    async fn restart_rows(state: &Arc<SignalingState>) -> Vec<crate::audit::Row> {
        state.audit.flush(&state.db).await;
        crate::audit::query(&state.db, &crate::audit::Filter { kinds: Some("host_restart".into()), ..Default::default() }, 10).await.unwrap()
    }

    #[tokio::test]
    async fn a_request_the_agent_took_and_never_answered_is_logged() {
        let state = state().await;
        host(&state, "h1", Some(true)).await;
        // The agent takes the message (and may be restarting) but does not answer.
        let (tx, mut rx) = crate::queue::channel::<ServerToAgentMessage>();
        state.agents.write().unwrap().insert("h1".into(), tx);
        let (status, json) = body(restart_as(&state, "h1", "computer", false, "u1", "alice").await).await;
        assert_eq!((status, json["code"].as_str()), (StatusCode::GATEWAY_TIMEOUT, Some("timeout")));
        assert!(matches!(rx.rx_try(), Some(ServerToAgentMessage::Restart { .. })));
        let rows = restart_rows(&state).await;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].detail["what"], "computer");
        assert_eq!(rows[0].detail["answered"], false);
        assert!(rows[0].detail.get("done").is_none());
    }

    #[tokio::test]
    async fn a_request_that_could_not_be_sent_is_logged_as_not_done() {
        let state = state().await;
        host(&state, "h1", Some(true)).await;
        let (tx, rx) = crate::queue::channel::<ServerToAgentMessage>();
        drop(rx);
        state.agents.write().unwrap().insert("h1".into(), tx);
        let (status, json) = body(restart_as(&state, "h1", "agent", false, "u1", "alice").await).await;
        assert_eq!((status, json["code"].as_str()), (StatusCode::CONFLICT, Some("offline")));
        let rows = restart_rows(&state).await;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].detail["done"], false);
    }
}
