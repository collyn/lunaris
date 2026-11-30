// The three picture qualities of the Simple mode (StreamPlayer "Quality"):
// each sets resolution, frame rate and bitrate from the two screens; the
// codec stays automatic and colours 4:2:0. Pure (tests: tests/quality.test.ts).

import { BITRATES, RESOLUTIONS } from './streamOptions.ts';
import { DEFAULT_STORE_KEYS, fpsForRefresh, overrideOf, type KeyValue } from './streamPrefs.ts';

export type QualityPreset = 'auto' | 'smooth' | 'sharp';

export const QUALITY_PRESETS: QualityPreset[] = ['auto', 'smooth', 'sharp'];

export type QualityInputs = {
  /** The remote screen shown, in pixels (0 when not known yet). */
  hostWidth: number;
  hostHeight: number;
  /** This computer's screen, in device pixels. */
  clientWidth: number;
  clientHeight: number;
  /** This screen's refresh rate (Hz), when measured. */
  clientHz: number | null;
};

export type QualitySettings = {
  resolution: string;
  fps: number;
  /** kbps */
  bitrate: number;
};

const FHD = RESOLUTIONS.findIndex((r) => r.value === '1080p');

/** The largest resolution offered that fits the remote screen and this one
 *  (a known side of 0 does not limit). */
const fittingIndex = (i: QualityInputs): number => {
  const maxW = Math.min(i.hostWidth || Infinity, i.clientWidth || Infinity);
  const maxH = Math.min(i.hostHeight || Infinity, i.clientHeight || Infinity);
  if (!Number.isFinite(maxW) && !Number.isFinite(maxH)) return FHD;
  const idx = RESOLUTIONS.findIndex((r) => r.width <= maxW && r.height <= maxH);
  if (idx >= 0) return idx;
  // Smaller than all of them: the smallest.
  return RESOLUTIONS.length - 1;
};

/** The bitrate offered nearest to `kbps`. */
const nearestBitrate = (kbps: number): number =>
  BITRATES.reduce((best, b) => (Math.abs(b - kbps) < Math.abs(best - kbps) ? b : best), BITRATES[0]);

/** 20 Mbps for 1080p at 60 fps, scaled by pixels and (less than linearly) by frame rate. */
const baseBitrate = (resIndex: number, fps: number): number => {
  const r = RESOLUTIONS[resIndex];
  const pixels = (r.width * r.height) / (1920 * 1080);
  return 20000 * pixels * Math.pow(fps / 60, 0.6);
};

export const qualitySettings = (preset: QualityPreset, i: QualityInputs): QualitySettings => {
  const fit = fittingIndex(i);
  const screenFps = fpsForRefresh(i.clientHz);
  switch (preset) {
    case 'smooth': {
      // At most 1080p, at least 60 fps, a lighter stream.
      const res = Math.max(fit, FHD);
      const fps = Math.max(60, Math.min(screenFps, 144));
      return { resolution: RESOLUTIONS[res].value, fps, bitrate: nearestBitrate(Math.max(5000, baseBitrate(res, fps) * 0.7)) };
    }
    case 'sharp': {
      // Full size, 60 fps, a heavy stream for crisp text.
      const fps = 60;
      return { resolution: RESOLUTIONS[fit].value, fps, bitrate: nearestBitrate(baseBitrate(fit, fps) * 1.75) };
    }
    default: {
      const fps = Math.min(screenFps, 120);
      return { resolution: RESOLUTIONS[fit].value, fps, bitrate: nearestBitrate(baseBitrate(fit, fps)) };
    }
  }
};

/** Which preset the current settings are, or 'custom' when none. A preset
 *  chosen before the remote screen was known (only this screen counted)
 *  still counts as itself. */
export const presetOf = (current: QualitySettings, i: QualityInputs): QualityPreset | 'custom' => {
  for (const inputs of [i, { ...i, hostWidth: 0, hostHeight: 0 }]) {
    for (const p of QUALITY_PRESETS) {
      const s = qualitySettings(p, inputs);
      if (s.resolution === current.resolution && s.fps === current.fps && s.bitrate === current.bitrate) return p;
    }
  }
  return 'custom';
};

/** Nobody chose a resolution, frame rate or bitrate on this browser, for
 *  all computers or for `computer`: the Simple mode then starts Automatic. */
export const qualityUntouched = (store: KeyValue, computer: string | null | undefined): boolean => {
  const saved = (key: string) => { try { return store.getItem(key) !== null; } catch { return false; } };
  if (saved(DEFAULT_STORE_KEYS.resolution) || saved(DEFAULT_STORE_KEYS.fps) || saved(DEFAULT_STORE_KEYS.bitrate)) return false;
  const own = computer ? overrideOf(store, computer) : {};
  return own.resolution === undefined && own.fps === undefined && own.bitrate === undefined;
};
