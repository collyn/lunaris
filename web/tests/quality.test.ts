// Simple mode: the quality presets (src/quality.ts) and the mode switch (src/uiMode.ts).
// Run: npm run test:quality   (node --test, no packages needed)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { presetOf, qualitySettings, qualityUntouched, type QualityInputs } from '../src/quality.ts';
import { readUiMode, saveUiMode } from '../src/uiMode.ts';
import { BITRATES, RESOLUTIONS } from '../src/streamOptions.ts';

const screens = (hostWidth: number, hostHeight: number, clientWidth: number, clientHeight: number, clientHz: number | null = 60): QualityInputs =>
  ({ hostWidth, hostHeight, clientWidth, clientHeight, clientHz });

test('auto and sharp send the remote screen at its own size, whatever this screen is', () => {
  assert.deepEqual(qualitySettings('auto', screens(1920, 1080, 2560, 1440)), { resolution: 'native', fps: 60, bitrate: 20000 });
  // This screen does not limit it: a phone held upright (1080 x 2340) got 540p.
  assert.equal(qualitySettings('auto', screens(1920, 1080, 1080, 2340)).resolution, 'native');
  assert.equal(qualitySettings('auto', screens(3840, 2160, 1366, 768)).resolution, 'native');
  assert.equal(qualitySettings('sharp', screens(3840, 2160, 1080, 2340)).resolution, 'native');
  // A fast screen here: more frames.
  assert.equal(qualitySettings('auto', screens(1920, 1080, 1920, 1080, 144)).fps, 120);
  // The bitrate follows the remote screen's size.
  assert.ok(qualitySettings('auto', screens(3840, 2160, 1080, 2340)).bitrate > qualitySettings('auto', screens(1920, 1080, 1080, 2340)).bitrate);
  // Nothing known yet: native, priced as 1080p at 60.
  assert.deepEqual(qualitySettings('auto', screens(0, 0, 0, 0, null)), { resolution: 'native', fps: 60, bitrate: 20000 });
});

test('smooth is lighter and never above 1080p; sharp is heavier', () => {
  const big = screens(3840, 2160, 3840, 2160);
  const smooth = qualitySettings('smooth', big);
  const sharp = qualitySettings('sharp', big);
  const auto = qualitySettings('auto', big);
  assert.equal(smooth.resolution, '1080p');
  assert.ok(smooth.fps >= 60);
  assert.ok(sharp.bitrate > auto.bitrate && auto.bitrate > smooth.bitrate, `${sharp.bitrate} > ${auto.bitrate} > ${smooth.bitrate}`);
  assert.equal(sharp.resolution, 'native');
  // A remote screen of 1080p or less: smooth keeps its size.
  assert.equal(qualitySettings('smooth', screens(1600, 900, 3840, 2160)).resolution, 'native');
  // Every value is one the menus offer.
  for (const s of [smooth, sharp, auto]) {
    assert.ok(BITRATES.includes(s.bitrate));
    assert.ok(s.resolution === 'native' || RESOLUTIONS.some((r) => r.value === s.resolution));
  }
});

test('the current settings name their preset', () => {
  const i = screens(1920, 1080, 1920, 1080);
  assert.equal(presetOf(qualitySettings('sharp', i), i), 'sharp');
  assert.equal(presetOf({ resolution: '720p', fps: 30, bitrate: 2000 }, i), 'custom');
});

test('a preset chosen before the remote screen was known still counts', () => {
  const early = qualitySettings('auto', screens(0, 0, 2560, 1440));
  assert.equal(presetOf(early, screens(1920, 1080, 2560, 1440)), 'auto');
});

test('untouched until someone picks a value', () => {
  const m = new Map<string, string>();
  const store = { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => { m.set(k, v); } };
  assert.equal(qualityUntouched(store, 'host:h1'), true);
  m.set('lunaris_computer_stream', JSON.stringify({ 'host:h1': { bitrate: 5000 } }));
  assert.equal(qualityUntouched(store, 'host:h1'), false);
  assert.equal(qualityUntouched(store, 'host:h2'), true);
});

test('the mode: chosen per user, else by role', () => {
  const m = new Map<string, string>();
  const store = { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => { m.set(k, v); } };
  assert.equal(readUiMode(store, 'bob', 'user'), 'simple');
  assert.equal(readUiMode(store, 'huy', 'admin'), 'advanced');
  saveUiMode(store, 'huy', 'simple');
  assert.equal(readUiMode(store, 'huy', 'admin'), 'simple');
  assert.equal(readUiMode(store, 'bob', 'user'), 'simple');
  const broken = { getItem: () => { throw new Error('denied'); }, setItem: () => { throw new Error('denied'); } };
  assert.equal(readUiMode(broken, 'x', 'admin'), 'advanced');
  saveUiMode(broken, 'x', 'simple');
});
