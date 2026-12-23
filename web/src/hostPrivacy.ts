// "Cover the remote computer's screens": while this viewer is connected the
// people at a Windows computer see the administrator's picture and words
// (Computer settings, Covered screens) over its screens, while the viewer
// still sees and works on them (the cover is kept out of the capture).
// Remembered by this browser and asked of the agent on the general channel.

const KEY = 'lunaris_host_privacy';

export const readHostPrivacy = (): boolean => {
  try { return localStorage.getItem(KEY) === 'true'; } catch { return false; }
};

export const saveHostPrivacy = (on: boolean) => {
  try { localStorage.setItem(KEY, String(on)); } catch { /* private mode */ }
};

/** The agent's message: `{"type":"privacy","value":1}` (0: covers down). */
export const hostPrivacyCommand = (on: boolean): { type: 'privacy'; value: number } => ({ type: 'privacy', value: on ? 1 : 0 });
