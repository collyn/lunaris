// ID access, the viewer's side (lunaris-space docs/id-protocol.md): this
// page's own key (and, signed in, a ticket) opens the hub's /v1/id/connect,
// the hub joins this page to the computer, and the v3 handshake (crate id-handshake, as WASM) turns the password into
// a channel only this page and the computer can read. The stream's signaling
// (the JSON of /ws/client) then goes in that channel's records; StreamPlayer
// sees a socket of its own (IdChannel.socket) and does not know the
// difference. The hub sees only sealed records.

/** The WASM bindings this needs (id-handshake/src/wasm.rs). */
export interface IdWasm {
  ViewerHandshake: new (id: string, password: string, session: string, seed: Uint8Array) => {
    hello(): string;
    onChallenge(text: string): string;
    /** The computer's public key (hex), once its challenge checked out. */
    agentKey(): string | undefined;
    onPakeReply(text: string): { confirm(): string; channel(): SealChannel; free?(): void };
    free?(): void;
  };
  /** This page's own key: the ID the computer knows it by. */
  ViewerKey: new (secret: Uint8Array) => {
    id(): string;
    publicKey(): string;
    /** Signs the hub's challenge for a connection to `computer`. */
    signConnect(nonce: string, computer: string): string;
    /** The first message inside the channel: who this is, proven. */
    card(session: string, computer: string, name: string): string;
    free?(): void;
  };
  parseId(input: string): string | undefined;
}

interface SealChannel {
  seal(text: string): Uint8Array<ArrayBuffer>;
  open(record: Uint8Array): string;
  free?(): void;
}

/**
 * Why a connection did not come about:
 * - from the hub: `ticket`, `signature`, `offline`, `timeout` (the computer did
 *   not answer: not allowed, or locked for a while), `busy`, `limit`,
 *   `account` (the computer lets in Lunadesk accounts only, or is too old to
 *   let in anyone else);
 * - from the computer: `password`, or another code it refused with;
 * - `key_changed`: the computer's key is not the one kept for this ID (see
 *   ConnectOptions.knownKey);
 * - `id`: not a computer ID; `network`: the hub could not be reached or
 *   closed; `protocol`: an answer that makes no sense.
 */
export class IdConnectError extends Error {
  readonly code: string;
  constructor(code: string) {
    super(`ID access: ${code}`);
    this.code = code;
  }
}

/** Every 30 s each side sends an empty record (docs/id-protocol.md §5). */
export const KEEPALIVE_MS = 30_000;
/** Each step of the handshake is answered within this, or the try ends. */
const STEP_MS = 20_000;
const OPEN = 1;
const CLOSED = 3;

/** What StreamPlayer uses of a WebSocket. */
export interface SignalingSocket {
  readonly readyState: number;
  send(text: string): void;
  close(): void;
  onopen: ((ev: Event) => void) | null;
  onmessage: ((ev: { data: string }) => void) | null;
  onerror: ((ev: Event) => void) | null;
  onclose: ((ev: Event) => void) | null;
}

type Frame = string | Uint8Array | null;

/** Frames of a WebSocket, one at a time, with a time limit for each. */
class Frames {
  private queue: Frame[] = [];
  private waiters: ((f: Frame) => void)[] = [];
  push(f: Frame) {
    const w = this.waiters.shift();
    if (w) w(f);
    else this.queue.push(f);
  }
  /** What came and was not asked for yet. */
  drain(): Frame[] {
    const all = this.queue;
    this.queue = [];
    return all;
  }
  next(ms: number): Promise<Frame> {
    if (this.queue.length) return Promise.resolve(this.queue.shift() as Frame);
    return new Promise((resolve) => {
      const timer = setTimeout(() => {
        this.waiters = this.waiters.filter((w) => w !== take);
        resolve(null);
      }, ms);
      const take = (f: Frame) => { clearTimeout(timer); resolve(f); };
      this.waiters.push(take);
    });
  }
}

const decoder = new TextDecoder();
const encoder = new TextEncoder();
const asText = (f: Frame): string | null => (f === null ? null : typeof f === 'string' ? f : decoder.decode(f));

function parse(text: string | null): Record<string, unknown> | null {
  if (text === null) return null;
  try {
    const v = JSON.parse(text);
    return v && typeof v === 'object' && !Array.isArray(v) ? v : null;
  } catch {
    return null;
  }
}

export interface ConnectOptions {
  /** The hub's /v1/id/connect address (wss://). */
  hub: string;
  /** From the app's POST /api/id/ticket, when someone is signed in. */
  ticket?: string;
  /** This page's own key (32 bytes kept by the page) and the name shown at
   *  the computer. Needed without a ticket. */
  viewer?: { secret: Uint8Array; name: string };
  /** The computer's ID as typed (spaces and dashes are fine). */
  id: string;
  password: string;
  /** The computer's key (hex) from an earlier session with this ID. An ID
   *  is only 40 bits of its key's hash, so a key made to give the same ID can
   *  be found with enough work; another key than this one ends the try with
   *  `key_changed`, before anything that depends on the password is sent. */
  knownKey?: string;
  wasm: IdWasm;
  /** For tests: makes the WebSocket. */
  openSocket?: (url: string) => WebSocket;
  /** For tests: random bytes. */
  random?: (n: number) => Uint8Array;
}

/** Connects to the computer `id` through the hub; throws IdConnectError. */
export async function connectById(opts: ConnectOptions): Promise<IdChannel> {
  const id = opts.wasm.parseId(opts.id);
  if (!id) throw new IdConnectError('id');
  const ws = (opts.openSocket ?? ((u) => new WebSocket(u)))(opts.hub);
  ws.binaryType = 'arraybuffer';
  const frames = new Frames();
  ws.onmessage = (e) => frames.push(typeof e.data === 'string' ? e.data : new Uint8Array(e.data as ArrayBuffer));
  ws.onclose = () => frames.push(null);
  ws.onerror = () => {};
  const fail = (code: string): never => {
    try { ws.close(); } catch { /* closed */ }
    throw new IdConnectError(code);
  };
  const opened = await new Promise<boolean>((resolve) => {
    const timer = setTimeout(() => resolve(false), STEP_MS);
    ws.onopen = () => { clearTimeout(timer); resolve(true); };
    ws.onclose = () => { clearTimeout(timer); resolve(false); };
  });
  ws.onclose = () => frames.push(null);
  if (!opened) fail('network');

  let key: InstanceType<IdWasm['ViewerKey']> | null = null;
  if (opts.viewer) {
    ws.send('{"t":"hello"}');
    const challenge = parse(asText(await frames.next(STEP_MS)));
    if (!challenge) fail('network');
    if (challenge!.t === 'error') fail(typeof challenge!.code === 'string' ? challenge!.code : 'protocol');
    if (challenge!.t !== 'challenge' || typeof challenge!.nonce !== 'string') fail('protocol');
    try {
      key = new opts.wasm.ViewerKey(opts.viewer.secret);
      const ticket = opts.ticket ? { ticket: opts.ticket } : {};
      ws.send(JSON.stringify({ t: 'connect', ...ticket, id, key: key.publicKey(), sig: key.signConnect(challenge!.nonce as string, id) }));
    } catch {
      fail('protocol');
    }
  } else {
    ws.send(JSON.stringify({ t: 'connect', ticket: opts.ticket, id }));
  }
  // The hub may wait up to 10 s for the computer.
  const ready = parse(asText(await frames.next(STEP_MS)));
  if (!ready) fail('network');
  if (ready!.t === 'error') fail(typeof ready!.code === 'string' ? ready!.code : 'protocol');
  if (ready!.t !== 'ready' || typeof ready!.session !== 'string') fail('protocol');

  const random = opts.random ?? ((n: number) => crypto.getRandomValues(new Uint8Array(n)));
  let hs: InstanceType<IdWasm['ViewerHandshake']> | null = null;
  try {
    hs = new opts.wasm.ViewerHandshake(id, opts.password, ready!.session as string, random(64));
  } catch {
    fail('protocol');
  }
  const send = (text: string) => ws.send(encoder.encode(text));
  /** The computer's next handshake message; its refusal ends the try. */
  const step = async (): Promise<string> => {
    const text = asText(await frames.next(STEP_MS));
    const msg = parse(text);
    if (!msg) fail('network');
    if (msg!.t === 'refused') fail(typeof msg!.code === 'string' ? msg!.code : 'refused');
    if (msg!.t === 'error') fail(typeof msg!.code === 'string' ? msg!.code : 'protocol');
    return text as string;
  };
  try {
    send(hs!.hello());
    const pake = hs!.onChallenge(await step());
    const agentKey = hs!.agentKey() ?? '';
    if (opts.knownKey && agentKey.toLowerCase() !== opts.knownKey.toLowerCase()) {
      send('{"t":"abort"}');
      fail('key_changed');
    }
    send(pake);
    const reply = await step();
    let done: ReturnType<NonNullable<typeof hs>['onPakeReply']>;
    try {
      done = hs!.onPakeReply(reply);
    } catch (e) {
      // The computer's proof did not hold: the password differs (or someone
      // in between answered).
      send('{"t":"abort"}');
      fail(/wrong password/i.test(String((e as Error)?.message)) ? 'password' : 'protocol');
    }
    send(done!.confirm());
    const verdict = parse(await step());
    if (!verdict || verdict.t !== 'ok') fail('protocol');
    const channel = done!.channel();
    done!.free?.();
    const ice = Array.isArray(ready!.ice) ? (ready!.ice as unknown[]).filter((u): u is string => typeof u === 'string') : [];
    const open = new IdChannel(ws, channel, frames, ice, agentKey.toLowerCase());
    // Before anything else: the computer waits for it.
    if (key) open.sendText(key.card(ready!.session as string, id, opts.viewer!.name));
    return open;
  } catch (e) {
    if (e instanceof IdConnectError) throw e;
    return fail('protocol');
  } finally {
    hs?.free?.();
    key?.free?.();
  }
}

/** The open, sealed channel to the computer. */
export class IdChannel {
  /** The hub's STUN servers for this session. */
  readonly ice: string[];
  /** The computer's public key (hex): kept by the page for the next time. */
  readonly agentKey: string;
  private ws: WebSocket;
  private sealer: SealChannel;
  private sockets = new Set<VirtualSocket>();
  private closeListeners = new Set<(why: string) => void>();
  private keepalive: ReturnType<typeof setInterval>;
  private closedWhy: string | null = null;
  /** The computer said the session is over (EndSession) before closing. */
  private hostEnded = false;

  constructor(ws: WebSocket, sealer: SealChannel, frames: Frames, ice: string[], agentKey: string) {
    this.ws = ws;
    this.agentKey = agentKey;
    this.sealer = sealer;
    this.ice = ice;
    ws.onmessage = (e) => this.onFrame(typeof e.data === 'string' ? e.data : new Uint8Array(e.data as ArrayBuffer));
    ws.onclose = () => this.end(this.hostEnded ? 'host' : 'closed');
    this.keepalive = setInterval(() => this.sendText(''), KEEPALIVE_MS);
    // Anything that came right after the handshake.
    for (const f of frames.drain()) {
      if (f === null) this.end('closed');
      else this.onFrame(f);
    }
    if (ws.readyState !== OPEN) this.end('closed');
  }

  get open(): boolean {
    return this.closedWhy === null;
  }

  private onFrame(f: string | Uint8Array) {
    if (this.closedWhy !== null) return;
    // After the handshake everything is a sealed record.
    if (typeof f === 'string') return this.end('protocol');
    let text: string;
    try {
      text = this.sealer.open(f);
    } catch {
      return this.end('protocol');
    }
    if (text === '') return; // keepalive
    if (text.includes('"EndSession"')) {
      try {
        if (JSON.parse(text)?.data?.type === 'EndSession') this.hostEnded = true;
      } catch { /* not for us to judge: StreamPlayer reads it */ }
    }
    for (const s of this.sockets) s.deliver(text);
  }

  /** Seals and sends one message; false once the channel is closed. */
  sendText(text: string): boolean {
    if (this.closedWhy !== null || this.ws.readyState !== OPEN) return false;
    try {
      this.ws.send(this.sealer.seal(text));
      return true;
    } catch {
      this.end('protocol');
      return false;
    }
  }

  /** A socket for StreamPlayer; closing it leaves the channel open. */
  socket(): SignalingSocket {
    const s = new VirtualSocket(this);
    if (this.closedWhy !== null) {
      setTimeout(() => s.closed(), 0);
      return s;
    }
    this.sockets.add(s);
    setTimeout(() => s.opened(), 0);
    return s;
  }

  detach(s: VirtualSocket) {
    this.sockets.delete(s);
  }

  /** Called once with why the channel ended (`closed`, `host`: the computer
   *  ended the session, `failed`: the stream failed here, `protocol`, `left`). */
  onClose(listener: (why: string) => void): () => void {
    if (this.closedWhy !== null) {
      listener(this.closedWhy);
      return () => {};
    }
    this.closeListeners.add(listener);
    return () => this.closeListeners.delete(listener);
  }

  close() {
    this.end('left');
  }

  /** Ends the channel because the stream failed here (`failed`): the
   *  computer ends its side and is free again. */
  fail() {
    this.end('failed');
  }

  private end(why: string) {
    if (this.closedWhy !== null) return;
    this.closedWhy = why;
    clearInterval(this.keepalive);
    try { this.ws.close(); } catch { /* closed */ }
    try { this.sealer.free?.(); } catch { /* freed */ }
    for (const s of [...this.sockets]) s.closed();
    this.sockets.clear();
    for (const l of [...this.closeListeners]) l(why);
    this.closeListeners.clear();
  }
}

class VirtualSocket implements SignalingSocket {
  readyState = 0;
  onopen: ((ev: Event) => void) | null = null;
  onmessage: ((ev: { data: string }) => void) | null = null;
  onerror: ((ev: Event) => void) | null = null;
  onclose: ((ev: Event) => void) | null = null;
  private channel: IdChannel;

  constructor(channel: IdChannel) {
    this.channel = channel;
  }

  opened() {
    if (this.readyState !== 0) return;
    this.readyState = OPEN;
    this.onopen?.(new Event('open'));
  }

  deliver(text: string) {
    if (this.readyState === OPEN) this.onmessage?.({ data: text });
  }

  closed() {
    if (this.readyState === CLOSED) return;
    this.readyState = CLOSED;
    this.channel.detach(this);
    this.onclose?.(new Event('close'));
  }

  send(text: string) {
    if (this.readyState === OPEN) this.channel.sendText(text);
  }

  close() {
    if (this.readyState === CLOSED) return;
    // StreamPlayer closes its socket on its own cleanup: the channel stays.
    this.readyState = CLOSED;
    this.channel.detach(this);
  }
}
