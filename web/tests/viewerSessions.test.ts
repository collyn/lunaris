import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sessionDetail, viewersFrom } from '../src/viewerSessions.ts';

const echo = (text: string, ...args: string[]) => args.reduce((s, a, i) => s.replace(`%${i + 1}`, a), text);

test('the server list is read, and anything else is no list', () => {
  const { list, canEnd } = viewersFrom({
    viewers: [
      { id: 'c1', name: 'ann', client: 'web', ip: '10.0.0.1', started_ms: 1000, you: false },
      { id: 'c2', name: 'bob', client: 'app', started_ms: 2000, you: true },
      { name: 'no id' },
    ],
    can_end: true,
  });
  assert.equal(canEnd, true);
  assert.deepEqual(list.map(v => [v.id, v.client, v.ip, v.you]), [['c1', 'web', '10.0.0.1', false], ['c2', 'app', undefined, true]]);
  assert.deepEqual(viewersFrom(null), { list: [], canEnd: false });
  assert.deepEqual(viewersFrom({ viewers: 'x', can_end: 'yes' }), { list: [], canEnd: false });
});

test('a session is told by its kind, address and age', () => {
  const now = 10 * 60_000;
  assert.equal(sessionDetail({ id: 'c1', name: 'ann', client: 'web', ip: '10.0.0.1', startedMs: now - 5 * 60_000, you: false }, echo, now), 'Web browser · 10.0.0.1 · 5 min ago');
  assert.equal(sessionDetail({ id: 'c2', name: 'bob', client: 'app', startedMs: now, you: true }, echo, now), 'Lunaris app · just now');
});
