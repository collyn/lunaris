// The session bar: which one (Simple or Advanced) and where it sits. Its own
// choice, apart from the page's Simple / Advanced mode (uiMode.ts): the
// Simple bar is the default for everyone. Pure (tests: tests/streamBar.test.ts).

import type { KeyValue } from './streamPrefs.ts';

export type BarStyle = 'simple' | 'advanced';
/** Top: the pill at the top. Left / right: a column of icons on that edge.
 *  Float: a round button that opens the menu (like Parsec's). */
export type BarPlace = 'top' | 'left' | 'right' | 'float';
export const BAR_PLACES: readonly BarPlace[] = ['top', 'left', 'right', 'float'];

/** Where the round button is, as fractions of the stream area (0..1). */
export type FloatSpot = { x: number; y: number };

export interface StreamBar {
  style: BarStyle;
  place: BarPlace;
  spot: FloatSpot;
}

export const DEFAULT_SPOT: FloatSpot = { x: 0, y: 0 };
export const DEFAULT_BAR: StreamBar = { style: 'simple', place: 'top', spot: DEFAULT_SPOT };

const KEY = 'lunaris_stream_bar';

const clamp01 = (v: unknown, fallback: number) =>
  typeof v === 'number' && Number.isFinite(v) ? Math.min(1, Math.max(0, v)) : fallback;

/** The bar saved on this browser; anything missing or odd is the default. */
export const readStreamBar = (store: KeyValue): StreamBar => {
  let raw: unknown;
  try { raw = JSON.parse(store.getItem(KEY) || 'null'); } catch { raw = null; }
  if (!raw || typeof raw !== 'object') return { ...DEFAULT_BAR };
  const r = raw as Record<string, unknown>;
  const spot = r.spot && typeof r.spot === 'object' ? (r.spot as Record<string, unknown>) : {};
  return {
    style: r.style === 'advanced' ? 'advanced' : 'simple',
    place: BAR_PLACES.includes(r.place as BarPlace) ? (r.place as BarPlace) : 'top',
    spot: { x: clamp01(spot.x, DEFAULT_SPOT.x), y: clamp01(spot.y, DEFAULT_SPOT.y) },
  };
};

export const saveStreamBar = (store: KeyValue, bar: StreamBar): void => {
  try { store.setItem(KEY, JSON.stringify(bar)); } catch { /* storage unavailable: this visit only */ }
};

const room = (len: number, size: number, margin: number) => Math.max(0, len - size - 2 * margin);

/** The button's top-left in px for a spot, `margin` px from every edge, in
 *  an area of w x h for a button of `size` px. */
export const spotToPixels = (spot: FloatSpot, w: number, h: number, size: number, margin: number): { left: number; top: number } =>
  ({ left: margin + spot.x * room(w, size, margin), top: margin + spot.y * room(h, size, margin) });

/** The spot for a button dropped at (left, top) px: the inverse of
 *  spotToPixels, kept inside the area. A resized window keeps it in place. */
export const spotFromDrop = (left: number, top: number, w: number, h: number, size: number, margin: number): FloatSpot => {
  const rw = room(w, size, margin);
  const rh = room(h, size, margin);
  return { x: rw > 0 ? clamp01((left - margin) / rw, 0) : 0, y: rh > 0 ? clamp01((top - margin) / rh, 0) : 0 };
};

/** Which way the menu opens from the button: toward the larger side. */
export const menuSide = (spot: FloatSpot): { right: boolean; down: boolean } => ({ right: spot.x <= 0.5, down: spot.y <= 0.5 });

/** A press that moved less than this is a click, not a drag. */
export const DRAG_SLOP_PX = 5;
