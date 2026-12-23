// "Mute the remote computer": its own speakers stay silent while this
// viewer is connected; the sound still comes to the viewer. Remembered by
// this browser and asked of the agent on the general channel.

const KEY = 'lunaris_host_mute';

export const readHostMute = (): boolean => {
  try { return localStorage.getItem(KEY) === 'true'; } catch { return false; }
};

export const saveHostMute = (on: boolean) => {
  try { localStorage.setItem(KEY, String(on)); } catch { /* private mode */ }
};

/** The agent's message: `{"type":"host_mute","value":1}` (0: sound back). */
export const hostMuteCommand = (on: boolean): { type: 'host_mute'; value: number } => ({ type: 'host_mute', value: on ? 1 : 0 });
