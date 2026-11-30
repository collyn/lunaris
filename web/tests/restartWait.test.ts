// Waiting for a restarted computer (src/restartWait.ts).
// Run: npm run test:restart   (node --test, no packages needed)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { RESTART_ASSUME_BACK_MS, RESTART_WAIT_MAX_MS, hostOnline, restartStep, type RestartWait } from '../src/restartWait.ts';

const w = (sawDown = false): RestartWait => ({ what: 'computer', since: 0, sawDown });

test('back after it was seen away', () => {
  let step = restartStep(w(), true, 2000);
  assert.equal(step.kind, 'wait');
  step = restartStep(w(), false, 4000);
  assert.deepEqual(step, { kind: 'wait', wait: { what: 'computer', since: 0, sawDown: true } });
  assert.equal(restartStep(w(true), null, 6000).kind, 'wait');
  assert.equal(restartStep(w(true), true, 60_000).kind, 'reconnect');
});

test('a restart missed between two looks still ends', () => {
  assert.equal(restartStep(w(), true, RESTART_ASSUME_BACK_MS - 1).kind, 'wait');
  assert.equal(restartStep(w(), true, RESTART_ASSUME_BACK_MS).kind, 'reconnect');
});

test('not forever', () => {
  assert.equal(restartStep(w(true), false, RESTART_WAIT_MAX_MS + 1).kind, 'give_up');
});

test('the host state from the list', () => {
  const hosts = [{ id: 'h1', agent_connected: true }, { id: 'h2', agent_connected: false }];
  assert.equal(hostOnline(hosts, 'h1'), true);
  assert.equal(hostOnline(hosts, 'h2'), false);
  assert.equal(hostOnline(hosts, 'h3'), null);
  assert.equal(hostOnline({ error: 'x' }, 'h1'), null);
});
