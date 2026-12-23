import { test } from 'node:test';
import assert from 'node:assert/strict';
import { isVirtualScreen, listedScreenId, otherMonitors, virtualScreenId, screenLabel, namedScreens } from '../src/virtualScreen.ts';

const t = (s: string) => (s === 'Virtual screen' ? 'Màn hình ảo' : s);

test('the virtual screen is asked for by its id, with or without the monitors', () => {
  assert.equal(isVirtualScreen('virtual'), true);
  assert.equal(isVirtualScreen('virtual:alone'), true);
  assert.equal(isVirtualScreen('0'), false);
  assert.equal(isVirtualScreen('default'), false);
  assert.equal(isVirtualScreen('virtual:cover'), true);
  assert.equal(virtualScreenId('off'), 'virtual:alone');
  assert.equal(virtualScreenId('keep'), 'virtual');
  assert.equal(otherMonitors('virtual:alone'), 'off');
  // "Covered", offered once: off (the computer's screens are covered apart).
  assert.equal(otherMonitors('virtual:cover'), 'off');
  assert.equal(otherMonitors('virtual'), 'keep');
  assert.equal(listedScreenId('virtual:cover'), 'virtual');
});

test('both ways of asking pick the one entry of the list', () => {
  assert.equal(listedScreenId('virtual:alone'), 'virtual');
  assert.equal(listedScreenId('virtual'), 'virtual');
  assert.equal(listedScreenId('1'), '1');
});

test('the virtual screen has no size of its own in the list', () => {
  const v = { id: 'virtual', name: 'Virtual screen', width: 0, height: 0, refresh_rate: 0, is_primary: false };
  assert.equal(screenLabel(v, t), "Màn hình ảo (the stream's size)");
  const real = { id: '0', name: '\\\\.\\DISPLAY1', width: 1920, height: 1080, refresh_rate: 59.94, is_primary: true };
  assert.equal(screenLabel(real, t), '\\\\.\\DISPLAY1 (1920x1080 @ 60Hz) ★');
  assert.equal(namedScreens([v, real], t)[0].name, 'Màn hình ảo');
  assert.equal(namedScreens([v, real], t)[1].name, real.name);
});
