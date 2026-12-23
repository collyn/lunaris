import { test } from 'node:test';
import assert from 'node:assert/strict';
import { noticeText } from '../src/streamNotices.ts';

const t = (s: string, ...a: (string | number)[]) => a.reduce<string>((r, v, i) => r.replace(`%${i + 1}`, String(v)), s);

test('nothing said, nothing shown', () => {
  assert.equal(noticeText(undefined, {}, t), null);
  assert.equal(noticeText([], { fps: 60 }, t), null);
  assert.equal(noticeText(['something_new'], {}, t), null);
});

test('a shared virtual screen says its size and rate', () => {
  const s = noticeText(['screen_shared', 'rate_shared'], { width: 1920, height: 1080, fps: 75 }, t)!;
  assert.match(s, /1920×1080 75 Hz/);
  assert.doesNotMatch(s, /FPS/);
});

test('a shared stream of a screen says its rate', () => {
  assert.match(noticeText(['rate_shared'], { fps: 75 }, t)!, /75 FPS/);
});

test('monitors off elsewhere and kept on are said', () => {
  assert.match(noticeText(['monitors_off_elsewhere'], {}, t)!, /monitors are off/);
  assert.match(noticeText(['monitors_kept_on'], {}, t)!, /stay on/);
});
