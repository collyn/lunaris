// Invite links on the page (src/invite.ts).
// Run: npm run test:invite   (node --test, no packages needed)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { guestPassFrom, guestPassToUse, inviteLink, inviteTokenFrom, timeLeft } from '../src/invite.ts';

test('the link and its token', () => {
  const token = 'lnv_' + 'ab'.repeat(32);
  assert.equal(inviteLink('https://srv.example/', `/invite#${token}`), `https://srv.example/invite#${token}`);
  assert.equal(inviteTokenFrom(`#${token}`), token);
  assert.equal(inviteTokenFrom('#lnv_short'), null);
  assert.equal(inviteTokenFrom('#lnv_' + 'zz'.repeat(20)), null);
  assert.equal(inviteTokenFrom(''), null);
});

test('time left', () => {
  assert.deepEqual(timeLeft(1000 + 3900, 1000 * 1000), { h: 1, m: 5 });
  assert.equal(timeLeft(1000, 1000 * 1000), null);
});

test('a guest pass is kept only while it holds', () => {
  const now = 1_000_000_000_000;
  const pass = { token: 't', host_id: 'h1', host_name: 'PC', view_only: true, expires_at: now / 1000 + 60, name: 'Ann' };
  assert.deepEqual(guestPassFrom(pass, now), pass);
  assert.equal(guestPassFrom({ ...pass, expires_at: now / 1000 - 1 }, now), null);
  assert.equal(guestPassFrom({ token: 't' }, now), null);
  assert.equal(guestPassFrom(null, now), null);
  // Watch only unless it says otherwise.
  assert.equal(guestPassFrom({ ...pass, view_only: undefined }, now)?.view_only, true);
});

test('a new invite link wins over the pass kept from an earlier one', () => {
  const now = 1_000_000;
  const kept = { token: 'g1', host_id: 'h1', host_name: 'First', view_only: true, expires_at: now / 1000 + 600, name: 'Ann' };
  const token = 'lnv_' + 'cd'.repeat(32);
  // A second link in the same tab: asked again, the old pass forgotten.
  assert.deepEqual(guestPassToUse(token, kept, now), { pass: null, forget: true });
  assert.deepEqual(guestPassToUse(token, null, now), { pass: null, forget: false });
  // A reload (the token already out of the address bar) goes on with the pass.
  assert.equal(guestPassToUse(null, kept, now).pass?.host_id, 'h1');
  assert.equal(guestPassToUse(null, kept, now).forget, false);
  // An expired one is not used.
  assert.equal(guestPassToUse(null, { ...kept, expires_at: now / 1000 - 1 }, now).pass, null);
});
