import { test } from 'node:test';
import assert from 'node:assert/strict';
import { ago, methodLabel, sortSignIns, type SignIn } from '../src/sessions.ts';

test('sign-in methods are named', () => {
  assert.equal(methodLabel('password'), 'Password');
  assert.equal(methodLabel('qr'), 'QR code or code');
  assert.equal(methodLabel('two_factor'), 'Password and two-step code');
  assert.equal(methodLabel('something'), 'something');
  assert.equal(methodLabel(''), '?');
});

test('times are told as ago', () => {
  const now = 1_800_000_000_000;
  const at = (secs: number) => Math.floor(now / 1000) - secs;
  assert.deepEqual(ago(at(10), now), ['just now', '']);
  assert.deepEqual(ago(at(300), now), ['%1 min ago', '5']);
  assert.deepEqual(ago(at(7200), now), ['%1 h ago', '2']);
  assert.deepEqual(ago(at(3 * 86_400), now), ['%1 d ago', '3']);
  assert.deepEqual(ago(at(-50), now), ['just now', '']);
});

const s = (id: string, user: string, last: number, current = false): SignIn => ({
  id, user_id: user, username: user, role: 'user', created_at: 0, last_seen_at: last, expires_at: 0,
  ip: null, browser: '?', user_agent: '', method: 'password', current, connected: false,
});

test('this sign-in first, then the most recently used; one user or all', () => {
  const list = [s('a', 'u1', 10), s('b', 'u2', 30), s('c', 'u1', 20, true)];
  assert.deepEqual(sortSignIns(list, 'all').map((x) => x.id), ['c', 'b', 'a']);
  assert.deepEqual(sortSignIns(list, 'u1').map((x) => x.id), ['c', 'a']);
});
