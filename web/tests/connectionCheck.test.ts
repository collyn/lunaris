// The connection check of a computer card (src/connectionCheck.ts): what is
// measured, and what is said about it.
// Run: node --test tests/connectionCheck.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import {
  agentAnswersCheck,
  countServers,
  decodeSupport,
  describeCheck,
  pingSummary,
  type CheckResult,
} from '../src/connectionCheck.ts';

const h264 = (id: string) => ({ mimeType: 'video/H264', sdpFmtpLine: `packetization-mode=1;profile-level-id=${id}` });

const base = (over: Partial<CheckResult> = {}): CheckResult => ({
  rtts: Array.from({ length: 40 }, () => 4),
  sent: 40,
  servers: { stun: 1, turn: 1 },
  pathSetting: 'auto',
  decode: { h264: 'yes', h265: true, av1: false },
  path: { kind: 'lan' },
  setupMs: 180,
  ...over,
});

test('only agents from 0.9.8 on are offered the check', () => {
  assert.equal(agentAnswersCheck('0.9.8'), true);
  assert.equal(agentAnswersCheck('0.10.0'), true);
  assert.equal(agentAnswersCheck('0.9.7'), false);
  assert.equal(agentAnswersCheck(undefined), false);
  assert.equal(agentAnswersCheck(''), false);
});

test('what the browser decodes, a phone that lists Constrained Baseline only included', () => {
  assert.deepEqual(decodeSupport([h264('42e01f'), h264('42001f'), { mimeType: 'video/AV1' }]), { h264: 'yes', h265: false, av1: true });
  assert.deepEqual(decodeSupport([h264('42e01f'), { mimeType: 'video/H265' }]), { h264: 'constrained', h265: true, av1: false });
  assert.deepEqual(decodeSupport([h264('640c1f')]).h264, 'yes');
  assert.deepEqual(decodeSupport([{ mimeType: 'video/VP8' }]), { h264: 'no', h265: false, av1: false });
});

test('STUN and TURN servers are counted from what the server handed out', () => {
  assert.deepEqual(countServers([{ urls: 'stun:a:3478' }, { urls: ['turn:b:3478?transport=udp', 'turns:b:5349'] }, { urls: ['stun:c'] }]), { stun: 2, turn: 1 });
  assert.deepEqual(countServers(null), { stun: 0, turn: 0 });
});

test('round trip, jitter and losses', () => {
  assert.deepEqual(pingSummary([], 40), { median: null, jitter: null, lost: 1 });
  assert.deepEqual(pingSummary([10, 30, 20], 4), { median: 20, jitter: 15, lost: 0.25 });
  assert.equal(pingSummary([1, 2, 3, 4], 4).median, 2.5);
  assert.deepEqual(pingSummary([], 0), { median: null, jitter: null, lost: 0 });
});

test('a fast local connection is good', () => {
  const told = describeCheck(base());
  assert.equal(told.verdict, 'good');
  assert.deepEqual(told.advice, []);
  assert.ok(told.lines.some((l) => l.label === 'Path' && /local network/.test(l.text)));
  assert.ok(told.lines.some((l) => l.label === 'Lost' && l.text === '0 of 40 test packets'));
});

test('through a relay it works with limits, and says why', () => {
  const told = describeCheck(base({ path: { kind: 'relay', via: 'turn.example.com' } }));
  assert.equal(told.verdict, 'fair');
  assert.ok(told.lines.some((l) => /turn\.example\.com/.test(l.text)));
  assert.equal(told.advice.length, 1);
});

test('a slow or lossy connection is poor', () => {
  assert.equal(describeCheck(base({ rtts: Array.from({ length: 40 }, () => 150), path: { kind: 'internet', stun: true } })).verdict, 'poor');
  assert.equal(describeCheck(base({ rtts: Array.from({ length: 30 }, () => 5) })).verdict, 'poor');
  assert.equal(describeCheck(base({ rtts: Array.from({ length: 39 }, () => 5) })).verdict, 'fair');
});

test('a browser without H.264 cannot show the picture, however good the network', () => {
  const told = describeCheck(base({ decode: { h264: 'no', h265: false, av1: false } }));
  assert.equal(told.verdict, 'failed');
  assert.match(told.summary, /cannot show the picture/);
});

test('no way found: the advice follows what is missing', () => {
  const noTurn = describeCheck(base({ failure: 'no-route', rtts: [], sent: 0, servers: { stun: 1, turn: 0 } }));
  assert.equal(noTurn.verdict, 'failed');
  assert.match(noTurn.advice[0], /no relay \(TURN\) server/);
  const turnBroken = describeCheck(base({ failure: 'no-route', rtts: [], sent: 0 }));
  assert.match(turnBroken.advice[0], /could not be used/);
  const lanOnly = describeCheck(base({ failure: 'no-route', rtts: [], sent: 0, pathSetting: 'lan' }));
  assert.match(lanOnly.advice[0], /Automatic/);
  assert.ok(lanOnly.lines.some((l) => l.label === 'Path chosen on this device'));
});

test('an older agent, a refusal and an unreachable server are told apart', () => {
  assert.match(describeCheck(base({ failure: 'no-answer' })).summary, /older than 0\.9\.8/);
  assert.equal(describeCheck(base({ failure: 'refused', message: "You don't have access to this computer." })).summary, "You don't have access to this computer.");
  assert.match(describeCheck(base({ failure: 'server' })).summary, /cannot be reached/);
});
