import { test } from 'node:test';
import assert from 'node:assert/strict';
import { base64Bytes, fitWithin } from '../src/coverImage.ts';
import { settingsChanges, type ComputerSettings } from '../src/computerSettings.ts';

test('a cover picture is made no larger than a screen needs', () => {
  assert.deepEqual(fitWithin(5120, 2880, { width: 2560, height: 1440 }), { width: 2560, height: 1440 });
  assert.deepEqual(fitWithin(4000, 1000, { width: 2560, height: 1440 }), { width: 2560, height: 640 });
  assert.deepEqual(fitWithin(800, 600, { width: 2560, height: 1440 }), { width: 800, height: 600 });
});

test('base64 is counted in bytes', () => {
  assert.equal(base64Bytes('AAAA'), 3);
  assert.equal(base64Bytes('AAA='), 2);
  assert.equal(base64Bytes('AA=='), 1);
});

test('the words on covered screens are sent when they change', () => {
  const loaded = { cover_text: '' } as ComputerSettings;
  assert.deepEqual(settingsChanges(loaded, { ...loaded, cover_text: 'In use' }), { cover_text: 'In use' });
  assert.deepEqual(settingsChanges({} as ComputerSettings, { cover_text: '' } as ComputerSettings), {});
});
