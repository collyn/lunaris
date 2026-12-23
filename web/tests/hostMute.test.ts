import { test } from 'node:test';
import assert from 'node:assert/strict';
import { hostMuteCommand, readHostMute, saveHostMute } from '../src/hostMute.ts';

const store = new Map<string, string>();
(globalThis as any).localStorage = {
  getItem: (k: string) => store.get(k) ?? null,
  setItem: (k: string, v: string) => { store.set(k, v); },
};

test('the remote computer keeps its sound unless asked', () => {
  assert.equal(readHostMute(), false);
  saveHostMute(true);
  assert.equal(readHostMute(), true);
  saveHostMute(false);
  assert.equal(readHostMute(), false);
});

test('the agent is asked with a number, as its other general commands', () => {
  assert.deepEqual(hostMuteCommand(true), { type: 'host_mute', value: 1 });
  assert.deepEqual(hostMuteCommand(false), { type: 'host_mute', value: 0 });
});
