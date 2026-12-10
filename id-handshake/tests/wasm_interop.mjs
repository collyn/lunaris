// The WASM viewer against the native agent (examples/agent_stdio.rs).
// Build first:
//   cargo build -p id-handshake --example agent_stdio
//   cargo build -p id-handshake --target wasm32-unknown-unknown --features wasm --release
//   wasm-bindgen --target nodejs --out-dir target/id-handshake-wasm target/wasm32-unknown-unknown/release/id_handshake.wasm
// Then: node id-handshake/tests/wasm_interop.mjs
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { createRequire } from 'node:module';
import { webcrypto } from 'node:crypto';
import assert from 'node:assert/strict';

const require = createRequire(import.meta.url);
const root = new URL('../../', import.meta.url).pathname;
const wasm = require(root + 'target/id-handshake-wasm/id_handshake.js');
const vectors = require(root + 'id-handshake/tests/vectors.json');

const session = '11'.repeat(16);
const id = vectors.id.id;

async function run(viewerPassword, agentPassword) {
  const agent = spawn(root + 'target/debug/examples/agent_stdio', [session, agentPassword]);
  const lines = createInterface({ input: agent.stdout })[Symbol.asyncIterator]();
  const next = async () => (await lines.next()).value;
  const send = (text) => agent.stdin.write(text + '\n');
  try {
    const seed = webcrypto.getRandomValues(new Uint8Array(64));
    const hs = new wasm.ViewerHandshake(wasm.displayId(id), viewerPassword, session, seed);
    send(hs.hello());
    send(hs.onChallenge(await next()));
    assert.equal(hs.agentKey(), vectors.id.public_key);
    let done;
    try {
      done = hs.onPakeReply(await next());
    } catch (e) {
      send('{"t":"abort"}');
      return { ok: false, viewerError: String(e.message), agentSaid: await next() };
    }
    send(done.confirm());
    const verdict = await next();
    assert.equal(verdict, '{"t":"ok"}');
    const ch = done.channel();
    send(Buffer.from(ch.seal('{"event":"Signaling"}')).toString('hex'));
    const back = ch.open(Buffer.from(await next(), 'hex'));
    return { ok: true, back };
  } finally {
    agent.stdin.end();
  }
}

assert.equal(wasm.parseId('484-727 191 271'), '484727191271');
assert.equal(wasm.parseId('123'), undefined);

const good = await run('szz3 mpcr ycpe', 'szz3mpcrycpe');
assert.deepEqual(good, { ok: true, back: 'agent got: {"event":"Signaling"}' });

const bad = await run('szz3mpcrycpf', 'szz3mpcrycpe');
assert.equal(bad.ok, false);
assert.match(bad.viewerError, /wrong password/);
assert.equal(bad.agentSaid, '{"t":"refused","code":"password"}');

console.log('wasm interop: ok');
