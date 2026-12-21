import { test } from 'node:test';
import assert from 'node:assert/strict';
import { LockedPointer, seqAtOrBefore } from '../src/lockedPointer.ts';

test('sequence numbers compare across the u32 wrap', () => {
  assert.equal(seqAtOrBefore(5, 5), true);
  assert.equal(seqAtOrBefore(4, 5), true);
  assert.equal(seqAtOrBefore(6, 5), false);
  assert.equal(seqAtOrBefore(0xffffffff, 1), true);
  assert.equal(seqAtOrBefore(1, 0xffffffff), false);
});

test('nothing is drawn before the host says where its pointer is', () => {
  const p = new LockedPointer();
  p.sent(1, 10, 0, 0);
  assert.equal(p.position(1920, 1080, 0), null);
});

test('steps sent are drawn at once, and not twice once the host applied them', () => {
  const p = new LockedPointer();
  p.host(100, 100, 0, 0);
  p.sent(1, 10, 5, 1);
  p.sent(2, 10, 5, 5);
  assert.deepEqual(p.position(1920, 1080, 6), { x: 120, y: 110 });
  // The host applied step 1: its pointer moved by it (and by its pointer speed).
  p.host(112, 106, 1, 40);
  assert.deepEqual(p.position(1920, 1080, 41), { x: 122, y: 111 });
  p.host(124, 112, 2, 44);
  assert.deepEqual(p.position(1920, 1080, 45), { x: 124, y: 112 });
});

test('where the host held its pointer wins over the steps it applied', () => {
  const p = new LockedPointer();
  p.host(1910, 500, 0, 0);
  p.sent(1, 50, 0, 1);
  assert.deepEqual(p.position(1920, 1080, 2), { x: 1919, y: 500 });
  p.host(1919, 500, 1, 30);
  assert.deepEqual(p.position(1920, 1080, 31), { x: 1919, y: 500 });
});

test('older news of the host does not bring applied steps back', () => {
  const p = new LockedPointer();
  p.host(0, 0, 0, 0);
  p.sent(1, 10, 0, 1);
  p.sent(2, 10, 0, 2);
  p.host(20, 0, 2, 30);
  p.host(10, 0, 1, 31);
  assert.deepEqual(p.position(1920, 1080, 32), { x: 10, y: 0 });
});

test('a host that numbers no step is drawn where it says', () => {
  const p = new LockedPointer();
  p.host(300, 300, undefined, 0);
  p.sent(1, 40, 0, 1);
  assert.deepEqual(p.position(1920, 1080, 2), { x: 300, y: 300 });
});

test('steps the host never applies are left out after a few round trips', () => {
  const p = new LockedPointer();
  p.host(300, 300, 0, 0);
  p.sent(1, 40, 0, 10);
  assert.deepEqual(p.position(1920, 1080, 20), { x: 340, y: 300 });
  assert.deepEqual(p.position(1920, 1080, 10 + p.waitLimit() + 1), { x: 300, y: 300 });
});

test('the wait follows how long the host takes to answer', () => {
  const p = new LockedPointer();
  p.host(0, 0, 0, 0);
  for (let i = 1; i <= 40; i++) {
    p.sent(i, 1, 0, i * 10);
    p.host(i, 0, i, i * 10 + 200);
  }
  assert.ok(p.waitLimit() > 500, `wait ${p.waitLimit()}`);
});
