import { test } from 'node:test';
import assert from 'node:assert/strict';
import { hostPrivacyCommand, readHostPrivacy, saveHostPrivacy } from '../src/hostPrivacy.ts';

const store = new Map<string, string>();
(globalThis as any).localStorage = {
  getItem: (k: string) => store.get(k) ?? null,
  setItem: (k: string, v: string) => { store.set(k, v); },
};

test('the remote screens stay uncovered unless asked', () => {
  assert.equal(readHostPrivacy(), false);
  saveHostPrivacy(true);
  assert.equal(readHostPrivacy(), true);
  saveHostPrivacy(false);
  assert.equal(readHostPrivacy(), false);
});

test('the agent is asked with a number, as its other general commands', () => {
  assert.deepEqual(hostPrivacyCommand(true), { type: 'privacy', value: 1 });
  assert.deepEqual(hostPrivacyCommand(false), { type: 'privacy', value: 0 });
});
