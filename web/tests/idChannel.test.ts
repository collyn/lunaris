// ID access, the viewer's channel (src/idChannel.ts), against a fake hub and
// a fake handshake (the real one is tested in id-handshake).
// Run: npm run test:id-channel   (node --test, no packages needed)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { connectById, IdConnectError, type IdWasm } from '../src/idChannel.ts';

const enc = new TextEncoder();
const dec = new TextDecoder();

/** Seals as 0x01 + text; anything else does not open. */
const fakeChannel = () => ({
  seal: (text: string) => new Uint8Array([1, ...enc.encode(text)]),
  open: (r: Uint8Array) => {
    if (r[0] !== 1) throw new Error('record does not open');
    return dec.decode(r.subarray(1));
  },
});

const fakeWasm = (rightPassword = 'good'): IdWasm => ({
  parseId: (s: string) => {
    const d = s.replace(/[\s-]/g, '');
    return /^\d{12}$/.test(d) ? d : undefined;
  },
  ViewerKey: class {
    id() { return '482913067251'; }
    publicKey() { return 'cd'.repeat(32); }
    signConnect(nonce: string, computer: string) { return `sig(${nonce},${computer})`; }
    card(session: string, computer: string, name: string) { return `card(${session},${computer},${name})`; }
  } as unknown as IdWasm['ViewerKey'],
  ViewerHandshake: class {
    private password: string;
    constructor(_id: string, password: string) {
      this.password = password;
    }
    hello() { return '{"t":"hello"}'; }
    onChallenge() { return '{"t":"pake"}'; }
    agentKey() { return 'AB'.repeat(32); }
    onPakeReply() {
      if (this.password !== rightPassword) throw new Error('wrong password');
      return { confirm: () => '{"t":"confirm"}', channel: fakeChannel };
    }
  } as unknown as IdWasm['ViewerHandshake'],
});

/** A WebSocket the test plays the hub and the computer on. */
class FakeSocket {
  readyState = 0;
  binaryType = 'blob';
  sent: (string | Uint8Array)[] = [];
  onopen: (() => void) | null = null;
  onmessage: ((e: { data: unknown }) => void) | null = null;
  onclose: (() => void) | null = null;
  onerror: (() => void) | null = null;
  private script: (sent: string | Uint8Array, ws: FakeSocket) => void;
  constructor(script: (sent: string | Uint8Array, ws: FakeSocket) => void) {
    this.script = script;
    setTimeout(() => { this.readyState = 1; this.onopen?.(); }, 0);
  }
  send(data: string | Uint8Array) {
    this.sent.push(data);
    this.script(data, this);
  }
  /** A frame from the hub: text, or bytes. */
  say(data: string | Uint8Array) {
    setTimeout(() => this.onmessage?.({ data: typeof data === 'string' ? data : data.buffer.slice(data.byteOffset, data.byteOffset + data.byteLength) }), 0);
  }
  close() {
    if (this.readyState === 3) return;
    this.readyState = 3;
    setTimeout(() => this.onclose?.(), 0);
  }
}

const text = (d: string | Uint8Array) => (typeof d === 'string' ? d : dec.decode(d));

/** The hub says ready, the computer answers each step; `last` answers the confirm. */
function computer(last = '{"t":"ok"}', first?: string) {
  return (sent: string | Uint8Array, ws: FakeSocket) => {
    const t = (() => { try { return JSON.parse(text(sent)).t; } catch { return null; } })();
    if (t === 'connect') ws.say(first ?? JSON.stringify({ t: 'ready', session: 'ab'.repeat(16), ice: ['stun:stun.example:3478', 7] }));
    else if (t === 'hello') ws.say(enc.encode('{"t":"challenge"}'));
    else if (t === 'pake') ws.say(enc.encode('{"t":"pake_reply"}'));
    else if (t === 'confirm') ws.say(enc.encode(last));
  };
}

async function connect(script: ReturnType<typeof computer>, password = 'good', id = '123 456-789 012') {
  let socket: FakeSocket | null = null;
  const channel = await connectById({
    hub: 'wss://hub.example/v1/id/connect',
    ticket: 'tk',
    id,
    password,
    wasm: fakeWasm(),
    openSocket: () => { socket = new FakeSocket(script); return socket as unknown as WebSocket; },
    random: (n) => new Uint8Array(n),
  });
  return { channel, socket: socket! as FakeSocket };
}

const code = async (p: Promise<unknown>) => {
  try {
    await p;
  } catch (e) {
    assert.ok(e instanceof IdConnectError);
    return e.code;
  }
  assert.fail('connected');
};

test('the ticket and the ID, digits only, go to the hub; the session opens', async () => {
  const { channel, socket } = await connect(computer());
  assert.deepEqual(JSON.parse(socket.sent[0] as string), { t: 'connect', ticket: 'tk', id: '123456789012' });
  assert.deepEqual(channel.ice, ['stun:stun.example:3478']);
  assert.ok(channel.open);
  channel.close();
  assert.equal(channel.open, false);
});

/** The hub of today, then the computer: `hello` in text is the hub's. */
function guestHub(answer?: string) {
  const rest = computer('{"t":"ok"}', answer);
  return (sent: string | Uint8Array, ws: FakeSocket) => {
    if (typeof sent === 'string' && JSON.parse(sent).t === 'hello') ws.say(JSON.stringify({ t: 'challenge', nonce: '11'.repeat(32) }));
    else rest(sent, ws);
  };
}

async function asViewer(script: ReturnType<typeof computer>, ticket?: string) {
  let socket: FakeSocket | null = null;
  const channel = await connectById({
    hub: 'wss://x', ...(ticket ? { ticket } : {}), id: '123 456 789 012', password: 'good', wasm: fakeWasm(),
    viewer: { secret: new Uint8Array(32), name: 'Chrome, Windows' },
    openSocket: () => { socket = new FakeSocket(script); return socket as unknown as WebSocket; },
  });
  return { channel, socket: socket! as FakeSocket };
}

test('without an account: the page signs the hub\'s challenge, and its card is the first record', async () => {
  const { channel, socket } = await asViewer(guestHub());
  assert.deepEqual(JSON.parse(socket.sent[0] as string), { t: 'hello' });
  assert.deepEqual(JSON.parse(socket.sent[1] as string), {
    t: 'connect', id: '123456789012', key: 'cd'.repeat(32), sig: `sig(${'11'.repeat(32)},123456789012)`,
  });
  const record = socket.sent.at(-1) as Uint8Array;
  assert.equal(dec.decode(record.subarray(1)), `card(${'ab'.repeat(16)},123456789012,Chrome, Windows)`);
  channel.close();
});

test('signed in: the ticket goes beside the key', async () => {
  const { channel, socket } = await asViewer(guestHub(), 'tk');
  assert.equal(JSON.parse(socket.sent[1] as string).ticket, 'tk');
  channel.close();
});

test('a computer for accounts only, or a hub that takes no guests: said so', async () => {
  assert.equal(await code(asViewer(guestHub('{"t":"error","code":"account"}'))), 'account');
  // A hub from before this closes on `hello`.
  assert.equal(await code(asViewer((_sent, ws) => ws.close())), 'network');
});

test('not an ID: nothing is sent', async () => {
  assert.equal(await code(connect(computer(), 'good', '12345')), 'id');
});

test('the hub refuses: its code', async () => {
  for (const c of ['offline', 'timeout', 'busy', 'limit', 'ticket']) {
    assert.equal(await code(connect(computer('', JSON.stringify({ t: 'error', code: c })))), c);
  }
});

test('a wrong password: the computer\'s proof fails here, and the try is aborted', async () => {
  let socket: FakeSocket | null = null;
  const p = connectById({
    hub: 'wss://x', ticket: 'tk', id: '123456789012', password: 'bad', wasm: fakeWasm(),
    openSocket: () => { socket = new FakeSocket(computer()); return socket as unknown as WebSocket; },
  });
  assert.equal(await code(p), 'password');
  assert.equal(text(socket!.sent.at(-1)!), '{"t":"abort"}');
});

test('the key kept for the ID: the same one connects and is given back; another aborts before the PAKE', async () => {
  const kept = 'ab'.repeat(32);
  const ok = await connectById({
    hub: 'wss://x', ticket: 'tk', id: '123456789012', password: 'good', knownKey: kept, wasm: fakeWasm(),
    openSocket: () => new FakeSocket(computer()) as unknown as WebSocket,
  });
  assert.equal(ok.agentKey, kept);
  ok.close();

  let socket: FakeSocket | null = null;
  const p = connectById({
    hub: 'wss://x', ticket: 'tk', id: '123456789012', password: 'good', knownKey: 'cd'.repeat(32), wasm: fakeWasm(),
    openSocket: () => { socket = new FakeSocket(computer()); return socket as unknown as WebSocket; },
  });
  assert.equal(await code(p), 'key_changed');
  const sent = socket!.sent.map(text);
  assert.ok(!sent.includes('{"t":"pake"}'), 'nothing that depends on the password');
  assert.equal(sent.at(-1), '{"t":"abort"}');
});

test('the computer refuses (its password check, or locked)', async () => {
  assert.equal(await code(connect(computer('{"t":"refused","code":"password"}'))), 'password');
});

test('records: sealed out, opened in; keepalives are not messages; a socket closed keeps the channel', async () => {
  const { channel, socket } = await connect(computer());
  const a = channel.socket();
  const got: string[] = [];
  a.onmessage = (e) => got.push(e.data);
  await new Promise((r) => setTimeout(r, 5));
  assert.equal(a.readyState, 1);
  a.send('{"event":"Signaling"}');
  assert.deepEqual([...(socket.sent.at(-1) as Uint8Array)], [1, ...enc.encode('{"event":"Signaling"}')]);
  socket.say(new Uint8Array([1]));
  socket.say(new Uint8Array([1, ...enc.encode('{"x":1}')]));
  await new Promise((r) => setTimeout(r, 5));
  assert.deepEqual(got, ['{"x":1}']);
  a.close();
  assert.ok(channel.open);
  const b = channel.socket();
  await new Promise((r) => setTimeout(r, 5));
  assert.equal(b.readyState, 1);
  channel.close();
});

test('a record that does not open ends the channel and its sockets', async () => {
  const { channel, socket } = await connect(computer());
  const s = channel.socket();
  let closed = false;
  s.onclose = () => { closed = true; };
  const why: string[] = [];
  channel.onClose((w) => why.push(w));
  await new Promise((r) => setTimeout(r, 5));
  socket.say(new Uint8Array([9, 9, 9]));
  await new Promise((r) => setTimeout(r, 5));
  assert.deepEqual(why, ['protocol']);
  assert.ok(closed);
  assert.equal(s.readyState, 3);
  assert.equal(channel.socket().readyState, 0);
});

test('the hub closing ends the channel', async () => {
  const { channel, socket } = await connect(computer());
  const why: string[] = [];
  channel.onClose((w) => why.push(w));
  socket.close();
  await new Promise((r) => setTimeout(r, 5));
  assert.deepEqual(why, ['closed']);
});

test('the computer ending the session first: the channel ends as host', async () => {
  const { channel, socket } = await connect(computer());
  const why: string[] = [];
  channel.onClose((w) => why.push(w));
  socket.say(new Uint8Array([1, ...enc.encode('{"event":"Signaling","data":{"type":"EndSession","payload":{"target_id":"x"}}}')]));
  socket.close();
  await new Promise((r) => setTimeout(r, 5));
  assert.deepEqual(why, ['host']);
});

test('the stream failing here ends the channel as failed, and the hub is told', async () => {
  const { channel, socket } = await connect(computer());
  const why: string[] = [];
  channel.onClose((w) => why.push(w));
  channel.fail();
  await new Promise((r) => setTimeout(r, 5));
  assert.deepEqual(why, ['failed']);
  assert.equal(socket.readyState, 3);
});

