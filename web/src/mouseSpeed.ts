// How far a locked pointer (games) moves for a move of this mouse, in
// percent: 100 as on this device (client-qml keeps the same, ViewPrefs
// mouseSpeed). Kept in this browser. Pure apart from localStorage (tests:
// tests/mouseSpeed.test.ts).

export const MIN_MOUSE_SPEED = 10;
export const MAX_MOUSE_SPEED = 300;
const KEY = 'lunaris_mouse_speed';

export const clampMouseSpeed = (value: unknown): number => {
  const n = typeof value === 'number' ? value : Number(value);
  if (!Number.isFinite(n) || n <= 0) return 100;
  return Math.max(MIN_MOUSE_SPEED, Math.min(MAX_MOUSE_SPEED, Math.round(n)));
};

let cached: number | null = null;

export const readMouseSpeed = (): number => {
  if (cached === null) {
    let stored: string | null = null;
    try { stored = localStorage.getItem(KEY); } catch { /* private mode */ }
    cached = stored === null ? 100 : clampMouseSpeed(stored);
  }
  return cached;
};

export const saveMouseSpeed = (value: number): number => {
  cached = clampMouseSpeed(value);
  try { localStorage.setItem(KEY, String(cached)); } catch { /* private mode */ }
  return cached;
};

/** Another tab changed it. */
if (typeof window !== 'undefined') {
  window.addEventListener('storage', (e) => { if (e.key === KEY) cached = null; });
}
