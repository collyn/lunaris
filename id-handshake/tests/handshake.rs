//! The handshake end to end, the ways it must fail, and the test vectors
//! other implementations (the hub's ID checks) are held to.

use id_handshake::handshake::{refusal, Agent, Message, Viewer};
use id_handshake::hex::Hex;
use id_handshake::rng::SeededRng;
use id_handshake::{hex, id, password, Error};

const SESSION: [u8; 16] = [0x11; 16];

fn agent_key() -> ed25519_dalek::SigningKey {
    id::signing_key(&[0x42; 32])
}

fn agent_id() -> String {
    id::id_of(&id::public_key(&agent_key()))
}

/// Runs the handshake up to the viewer's `confirm`; returns the viewer's
/// verdict on the agent's reply.
fn run(viewer_pw: &str, agent_pw: &str) -> (Result<(Message, id_handshake::record::Channel), Error>, Agent) {
    let mut rng = SeededRng::new(&[1u8; 32]);
    let (mut viewer, hello) = Viewer::start(&id::display(&agent_id()), viewer_pw, SESSION, rng.bytes()).unwrap();
    let (mut agent, challenge) = Agent::on_hello(&agent_key(), &SESSION, rng.bytes(), &reparse(&hello)).unwrap();
    let pake = viewer.on_challenge(&reparse(&challenge), &mut rng).unwrap();
    let reply = agent.on_pake(&reparse(&pake), agent_pw, &mut rng).unwrap();
    (viewer.on_pake_reply(&reparse(&reply)), agent)
}

/// Every message goes through JSON, as on the wire.
fn reparse(msg: &Message) -> Message {
    Message::from_json(msg.to_json().as_bytes()).unwrap()
}

#[test]
fn the_right_password_opens_a_channel_both_ways() {
    let (verdict, mut agent) = run("abcd efgh ijkm", "abcdefghijkm");
    let (confirm, mut viewer_ch) = verdict.unwrap();
    let mut agent_ch = agent.on_confirm(&reparse(&confirm)).unwrap();
    let r = viewer_ch.sealer.seal(br#"{"event":"Signaling"}"#).unwrap();
    assert_eq!(agent_ch.opener.open(&r).unwrap(), br#"{"event":"Signaling"}"#);
    let r = agent_ch.sealer.seal(b"back").unwrap();
    assert_eq!(viewer_ch.opener.open(&r).unwrap(), b"back");
}

#[test]
fn a_wrong_password_is_caught_by_the_viewer_before_it_proves_anything() {
    let (verdict, mut agent) = run("abcdefghijkn", "abcdefghijkm");
    assert_eq!(verdict.err(), Some(Error::Password));
    // The viewer then sends abort; the agent counts a failure.
    assert_eq!(agent.on_confirm(&Message::Abort).err(), Some(Error::Password));
}

#[test]
fn a_forged_confirm_is_refused_by_the_agent() {
    let (verdict, mut agent) = run("abcdefghijkm", "abcdefghijkm");
    assert!(verdict.is_ok());
    assert_eq!(agent.on_confirm(&Message::Confirm { confirm: Hex([0; 32]) }).err(), Some(Error::Password));
}

#[test]
fn another_computers_key_or_a_changed_challenge_is_refused() {
    let mut rng = SeededRng::new(&[2u8; 32]);
    let (mut viewer, hello) = Viewer::start(&agent_id(), "pw", SESSION, rng.bytes()).unwrap();
    // A different computer answers (the hub routed elsewhere).
    let other = id::signing_key(&[0x43; 32]);
    let (_, challenge) = Agent::on_hello(&other, &SESSION, rng.bytes(), &hello).unwrap();
    assert_eq!(viewer.on_challenge(&challenge, &mut rng).err(), Some(Error::IdMismatch));

    // The right computer, but its nonce changed on the way.
    let (mut viewer, hello) = Viewer::start(&agent_id(), "pw", SESSION, rng.bytes()).unwrap();
    let (_, challenge) = Agent::on_hello(&agent_key(), &SESSION, rng.bytes(), &hello).unwrap();
    let Message::Challenge { v, mut nonce, key, sig } = challenge else { panic!() };
    nonce.0[0] ^= 1;
    let changed = Message::Challenge { v, nonce, key, sig };
    assert_eq!(viewer.on_challenge(&changed, &mut rng).err(), Some(Error::Signature));
}

#[test]
fn a_challenge_for_another_session_does_not_verify() {
    let mut rng = SeededRng::new(&[3u8; 32]);
    let (mut viewer, hello) = Viewer::start(&agent_id(), "pw", SESSION, rng.bytes()).unwrap();
    let (_, challenge) = Agent::on_hello(&agent_key(), &[0x22; 16], rng.bytes(), &hello).unwrap();
    assert_eq!(viewer.on_challenge(&challenge, &mut rng).err(), Some(Error::Signature));
}

#[test]
fn refusals_and_versions_surface() {
    let mut rng = SeededRng::new(&[4u8; 32]);
    let (mut viewer, _) = Viewer::start(&agent_id(), "pw", SESSION, rng.bytes()).unwrap();
    let refused = Message::Refused { code: refusal::NOT_ALLOWED.into() };
    assert_eq!(viewer.on_challenge(&refused, &mut rng).err(), Some(Error::Refused("not_allowed".into())));
    let old = Message::Hello { v: vec![2], nonce: Hex([0; 32]) };
    assert_eq!(Agent::on_hello(&agent_key(), &SESSION, [0; 32], &old).err(), Some(Error::Version));
}

#[test]
fn messages_out_of_order_are_protocol_errors() {
    let mut rng = SeededRng::new(&[5u8; 32]);
    let (mut viewer, hello) = Viewer::start(&agent_id(), "pw", SESSION, rng.bytes()).unwrap();
    assert_eq!(viewer.on_pake_reply(&Message::Ok).err(), Some(Error::Protocol));
    let (mut agent, _) = Agent::on_hello(&agent_key(), &SESSION, rng.bytes(), &hello).unwrap();
    assert_eq!(agent.on_confirm(&Message::Confirm { confirm: Hex([0; 32]) }).err(), Some(Error::Protocol));
    assert!(Message::from_json(br#"{"t":"pake","x":"zz"}"#).is_err());
    assert!(Message::from_json(br#"{"t":"nope"}"#).is_err());
}

#[test]
fn a_bad_id_is_refused_before_anything_is_sent() {
    assert!(Viewer::start("12345", "pw", SESSION, [0; 32]).is_err());
}

/// Fixed inputs and what they must give. `UPDATE_VECTORS=1` rewrites the
/// file (only when the protocol changes on purpose).
#[test]
fn test_vectors() {
    let key = agent_key();
    let pk = id::public_key(&key);
    let nonce = [0x33u8; 32];
    let session = SESSION;
    let ctx = id_handshake::handshake::context(&id::id_of(&pk), &pk, &[0x44; 32], &[0x55; 32], &session);
    let vectors = serde_json::json!({
        "id": {
            "secret_key": hex::encode(&[0x42; 32]),
            "public_key": hex::encode(&pk),
            "id": id::id_of(&pk),
            "register_nonce": hex::encode(&nonce),
            "register_sig": hex::encode(&id::sign_register(&key, &nonce)),
            "answer_session": hex::encode(&session),
            "answer_sig": hex::encode(&id::sign_answer(&key, &session)),
            "connect_computer": "123456789012",
            "connect_sig": hex::encode(&id::sign_connect(&key, &nonce, "123456789012")),
            "card_sig": hex::encode(&id::Card::new(&key, &session, "123456789012", "").sig.0),
        },
        "context": {
            "agent_nonce": hex::encode(&[0x44; 32]),
            "viewer_nonce": hex::encode(&[0x55; 32]),
            "session": hex::encode(&session),
            "context": hex::encode(&ctx),
        },
        "password": {
            "random": hex::encode(&[0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde, 0xf0]),
            "generated": password::generate(&[0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde, 0xf0]).as_str(),
            "normalize_in": " Tie\u{0302}\u{0301}n 12 ",
            "normalize_out": password::normalize(" Tie\u{0302}\u{0301}n 12 ").as_str(),
        },
    });
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors.json");
    let text = serde_json::to_string_pretty(&vectors).unwrap() + "\n";
    if std::env::var_os("UPDATE_VECTORS").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let stored = std::fs::read_to_string(&path).expect("tests/vectors.json (run once with UPDATE_VECTORS=1)");
    assert_eq!(stored, text, "the protocol's outputs changed");
}
