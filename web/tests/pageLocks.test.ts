// Pointer lock and full screen where the browser lacks them (src/pageLocks.ts).
// Run: npm run test:page-locks   (node --test, no packages needed)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { asksUnadjusted, canFullscreen, exitFullscreen, exitPointerLock, forgetUnadjustedRefusal, lockPointer, requestFullscreen } from '../src/pageLocks.ts';

// Safari on an iPhone: no Pointer Lock, no element full screen.
const iphone = () => ({ pointerLockElement: undefined, fullscreenElement: undefined, fullscreenEnabled: undefined }) as any;

test('on an iPhone nothing throws and full screen is not offered', async () => {
  assert.doesNotThrow(() => exitPointerLock(iphone()));
  assert.equal(canFullscreen(iphone()), false);
  await exitFullscreen(iphone());
  await assert.rejects(requestFullscreen({} as Element));
});

test('a locked pointer and full screen are left where the browser has them', async () => {
  const calls: string[] = [];
  const doc = {
    pointerLockElement: {},
    fullscreenElement: {},
    fullscreenEnabled: true,
    exitPointerLock: () => { calls.push('pointer'); },
    exitFullscreen: async () => { calls.push('fullscreen'); },
  } as any;
  exitPointerLock(doc);
  await exitFullscreen(doc);
  assert.equal(canFullscreen(doc), true);
  assert.deepEqual(calls, ['pointer', 'fullscreen']);
});

test('nothing is left when nothing is held', async () => {
  const calls: string[] = [];
  const doc = {
    pointerLockElement: null,
    fullscreenElement: null,
    fullscreenEnabled: true,
    exitPointerLock: () => { calls.push('pointer'); },
    exitFullscreen: async () => { calls.push('fullscreen'); },
  } as any;
  exitPointerLock(doc);
  await exitFullscreen(doc);
  assert.deepEqual(calls, []);
});

const LINUX = 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/143.0 Safari/537.36';
const WINDOWS = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/143.0 Safari/537.36';
const CROS = 'Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) AppleWebKit/537.36 Chrome/143.0 Safari/537.36';

test('a lock without acceleration is asked for where Chrome has it', () => {
  assert.equal(asksUnadjusted(WINDOWS, false), true);
  assert.equal(asksUnadjusted(CROS, false), true);
  assert.equal(asksUnadjusted(LINUX, false), false);
  assert.equal(asksUnadjusted(WINDOWS, true), false);
});

test('the pointer is locked with one request, in the click', async () => {
  forgetUnadjustedRefusal();
  const asked: unknown[] = [];
  lockPointer({ requestPointerLock: (o?: unknown) => { asked.push(o); return Promise.resolve(); } }, LINUX);
  assert.deepEqual(asked, [undefined]);
  asked.length = 0;
  lockPointer({ requestPointerLock: (o?: unknown) => { asked.push(o); return Promise.resolve(); } }, WINDOWS);
  assert.deepEqual(asked, [{ unadjustedMovement: true }]);
});

test('a refused lock without acceleration is not asked for again, nor retried without the click', async () => {
  forgetUnadjustedRefusal();
  const asked: unknown[] = [];
  const el = { requestPointerLock: (o?: unknown) => {
    asked.push(o);
    if (o) { const e = new Error('no'); e.name = 'NotSupportedError'; return Promise.reject(e); }
    return Promise.resolve();
  } };
  lockPointer(el, WINDOWS);
  await new Promise((r) => setTimeout(r, 0));
  assert.deepEqual(asked, [{ unadjustedMovement: true }]);
  lockPointer(el, WINDOWS);
  assert.deepEqual(asked, [{ unadjustedMovement: true }, undefined]);
  forgetUnadjustedRefusal();
});

test('a browser without pointer lock is left alone', () => {
  assert.doesNotThrow(() => lockPointer({}, WINDOWS));
});
