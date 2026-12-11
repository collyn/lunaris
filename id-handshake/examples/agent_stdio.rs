//! The agent's side over stdin/stdout, one message a line (records as hex),
//! so the browser build can be tested against the native one:
//! `node id-handshake/tests/wasm_interop.mjs`.
//!
//! Args: <session hex> <password>. Key: 32 bytes of 0x42 (the vectors' key).

use std::io::{BufRead, Write};

use id_handshake::handshake::{refusal, Agent, Message};
use id_handshake::rng::SeededRng;
use id_handshake::{hex, id};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let session = hex::decode::<16>(&args[1]).expect("session hex");
    let password = &args[2];
    let key = id::signing_key(&[0x42; 32]);
    let mut rng = SeededRng::new(&[9u8; 32]);
    let mut lines = std::io::stdin().lock().lines();
    let mut line = move || lines.next().expect("a line").expect("stdin");
    let mut out = std::io::stdout();
    let mut say = move |text: String| {
        writeln!(out, "{text}").unwrap();
        out.flush().unwrap();
    };
    let msg = |text: String| Message::from_json(text.as_bytes()).unwrap();

    let (mut agent, challenge) = Agent::on_hello(&key, &session, rng.bytes(), &msg(line())).unwrap();
    say(challenge.to_json());
    let reply = agent.on_pake(&msg(line()), password, &mut rng).unwrap();
    say(reply.to_json());
    let mut channel = match agent.on_confirm(&msg(line())) {
        Ok(channel) => {
            say(Message::Ok.to_json());
            channel
        }
        Err(_) => {
            say(Message::Refused { code: refusal::PASSWORD.into() }.to_json());
            return;
        }
    };
    let record = hex_bytes(&line());
    let plain = channel.opener.open(&record).unwrap();
    let answer = format!("agent got: {}", String::from_utf8(plain).unwrap());
    say(hex::encode(&channel.sealer.seal(answer.as_bytes()).unwrap()));
}

fn hex_bytes(text: &str) -> Vec<u8> {
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap()).collect()
}
