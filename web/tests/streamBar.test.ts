// The session bar's style and place (src/streamBar.ts).
// Run: node --test tests/streamBar.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { DEFAULT_BAR, menuSide, readStreamBar, saveStreamBar, spotFromDrop, spotToPixels } from '../src/streamBar.ts';

const memory = () => {
  const m = new Map<string, string>();
  return { m, store: { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => { m.set(k, v); } } };
};

test('the Simple bar at the top unless chosen otherwise', () => {
  const { store } = memory();
  assert.deepEqual(readStreamBar(store), DEFAULT_BAR);
  saveStreamBar(store, { style: 'advanced', place: 'float', spot: { x: 0.25, y: 1 } });
  assert.deepEqual(readStreamBar(store), { style: 'advanced', place: 'float', spot: { x: 0.25, y: 1 } });
});

test('odd saved values fall back', () => {
  const { m, store } = memory();
  m.set('lunaris_stream_bar', '{not json');
  assert.deepEqual(readStreamBar(store), DEFAULT_BAR);
  m.set('lunaris_stream_bar', JSON.stringify({ style: 'fancy', place: 'bottom', spot: { x: 7, y: 'a' } }));
  assert.deepEqual(readStreamBar(store), { style: 'simple', place: 'top', spot: { x: 1, y: 0 } });
  const broken = { getItem: () => { throw new Error('denied'); }, setItem: () => { throw new Error('denied'); } };
  assert.deepEqual(readStreamBar(broken), DEFAULT_BAR);
  saveStreamBar(broken, DEFAULT_BAR);
});

test('the round button stays inside the picture and where it was dropped', () => {
  const size = 44, margin = 12;
  assert.deepEqual(spotToPixels({ x: 0, y: 0 }, 1000, 600, size, margin), { left: 12, top: 12 });
  assert.deepEqual(spotToPixels({ x: 1, y: 1 }, 1000, 600, size, margin), { left: 1000 - 44 - 12, top: 600 - 44 - 12 });
  const spot = spotFromDrop(300, 200, 1000, 600, size, margin);
  const back = spotToPixels(spot, 1000, 600, size, margin);
  assert.ok(Math.abs(back.left - 300) < 1e-9 && Math.abs(back.top - 200) < 1e-9);
  // Dropped past an edge: kept at the edge.
  assert.deepEqual(spotFromDrop(-50, 5000, 1000, 600, size, margin), { x: 0, y: 1 });
  // A tiny area: no room to move.
  assert.deepEqual(spotFromDrop(10, 10, 40, 40, size, margin), { x: 0, y: 0 });
});

test('the menu opens toward the room', () => {
  assert.deepEqual(menuSide({ x: 0, y: 0 }), { right: true, down: true });
  assert.deepEqual(menuSide({ x: 0.9, y: 0.8 }), { right: false, down: false });
});
