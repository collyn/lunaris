import { test } from 'node:test';
import assert from 'node:assert/strict';
import { clampMouseSpeed } from '../src/mouseSpeed.ts';
import { rumbleStep } from '../src/gamepad.ts';

test('mouse speed stays in range', () => {
  assert.equal(clampMouseSpeed(150), 150);
  assert.equal(clampMouseSpeed('250'), 250);
  assert.equal(clampMouseSpeed(1000), 300);
  assert.equal(clampMouseSpeed(1), 10);
  assert.equal(clampMouseSpeed(0), 100);
  assert.equal(clampMouseSpeed('x'), 100);
  assert.equal(clampMouseSpeed(undefined), 100);
});

test('rumble: played on change, replayed before it runs out, stopped', () => {
  assert.equal(rumbleStep(undefined, 100, 50, 0), 'play');
  const playing = { strong: 100, weak: 50, playedAt: 0 };
  assert.equal(rumbleStep(playing, 100, 50, 500), 'keep');
  assert.equal(rumbleStep(playing, 100, 50, 1000), 'play');
  assert.equal(rumbleStep(playing, 200, 50, 600), 'play');
  assert.equal(rumbleStep(playing, 0, 0, 700), 'stop');
  assert.equal(rumbleStep(undefined, 0, 0, 700), 'keep');
});
