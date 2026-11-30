// The Simple / Advanced switch of the web page. Simple shows fewer, labelled
// controls; Advanced is the full page. Every feature stays reachable in
// Simple (behind a "More" menu or by switching). Pure (tests: tests/uiMode.test.ts).

import type { KeyValue } from './streamPrefs.ts';

export type UiMode = 'simple' | 'advanced';

const key = (username: string | null | undefined) => `lunaris_ui_mode:${username || ''}`;

/** The mode this user chose on this browser, else administrators get
 *  Advanced (the page they know) and everyone else Simple. */
export const readUiMode = (store: KeyValue, username: string | null | undefined, role: string | null | undefined): UiMode => {
  let saved: string | null;
  try { saved = store.getItem(key(username)); } catch { saved = null; }
  if (saved === 'simple' || saved === 'advanced') return saved;
  return role === 'admin' ? 'advanced' : 'simple';
};

export const saveUiMode = (store: KeyValue, username: string | null | undefined, mode: UiMode): void => {
  try { store.setItem(key(username), mode); } catch { /* storage unavailable: this visit only */ }
};
