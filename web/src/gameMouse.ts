// The game mouse of a Windows computer (agent/src/game_mouse): a USB mouse
// its agent plugs in with usbip-win2, which games with a kernel anti-cheat
// (League of Legends, Valorant) accept while they drop injected input.
// Lunaris's Windows installer carries usbip-win2: ticked there, or installed
// later by an administrator from here ("installable": the agent runs the
// setup beside it, server/src/host_settings.rs `install_game_mouse`). Its
// settings say whether it is there and how to get it. Pure but for
// `installGameMouse` (tests: tests/gameMouse.test.ts).
import type { AgentBuild } from './agentUpdate.ts';

export const USBIP_WIN2_RELEASES = 'https://github.com/vadimgrn/usbip-win2/releases/latest';

/** The "Game mouse" row of a computer's settings (English keys, translated
 *  by the caller); `null`: no row (not Windows, or nothing known). */
export interface GameMouseInfo {
  value: string;
  note: string;
  link?: { href: string; label: string };
  /** An administrator can install its driver from here. */
  install?: boolean;
}

/** What its agent said: usbip-win2 is there. */
export const gameMouseReady = (said: string | undefined): boolean => said === 'usbip';
/** Not there, but an administrator can install it (the agent carries it). */
export const gameMouseInstallable = (said: string | undefined): boolean => said === 'installable';

/** Installs the game mouse's driver on `hostId` (administrators): null when
 *  done, else what went wrong. It can take a minute. */
export const installGameMouse = async (base: string, token: string, hostId: string): Promise<string | null> => {
  try {
    const r = await fetch(`${base}/api/admin/hosts/${encodeURIComponent(hostId)}/game-mouse`, {
      method: 'POST',
      headers: { Authorization: `Bearer ${token}` },
    });
    if (r.ok) return null;
    const data = await r.json().catch(() => ({}));
    return typeof data.error === 'string' ? data.error : 'The game mouse driver could not be installed.';
  } catch {
    return 'The game mouse driver could not be installed.';
  }
};

export const gameMouseInfo = (agent: AgentBuild | null | undefined): GameMouseInfo | null => {
  if (!agent || agent.os !== 'windows') return null;
  switch (agent.game_mouse) {
    case 'usbip':
      return {
        value: 'Ready (usbip-win2)',
        note: 'Games with an anti-cheat (League of Legends, Valorant) take the mouse while the pointer is locked (Lock Pointer).',
      };
    case 'installable':
      return {
        value: 'Not installed',
        note: 'Lunaris on that computer carries the driver of the game mouse (usbip-win2): an administrator can install it from here. Games with an anti-cheat (League of Legends, Valorant) then take the mouse while the pointer is locked.',
        install: true,
      };
    case 'none':
      return {
        value: 'Not installed',
        note: 'Games with an anti-cheat (League of Legends, Valorant) ignore the remote mouse. Install usbip-win2 on that computer and restart its agent, then lock the pointer (Lock Pointer) to play.',
        link: { href: USBIP_WIN2_RELEASES, label: 'Download usbip-win2' },
      };
    default:
      // An agent before 0.7.8 does not say.
      return {
        value: 'Needs agent 0.7.8 or newer',
        note: 'Update the agent to use a mouse that games with an anti-cheat accept.',
      };
  }
};

/** Whether the viewer turned the game mouse on for this computer (kept per
 *  computer on this device; off until chosen). */
export const gameMouseKey = (hostId: string) => `lunaris_game_mouse:${hostId}`;

export const readGameMouseOn = (hostId: string): boolean => {
  try { return localStorage.getItem(gameMouseKey(hostId)) === 'true'; } catch { return false; }
};

export const saveGameMouseOn = (hostId: string, on: boolean) => {
  try { localStorage.setItem(gameMouseKey(hostId), String(on)); } catch { /* kept for this session only */ }
};

/** Mouse packet type 5 (agent/src/input.rs `GameMouse`): turns the agent's
 *  USB game mouse on or off. Agents before 0.7.8 ignore it. */
export const gameMousePacket = (on: boolean): ArrayBuffer => {
  const buffer = new ArrayBuffer(2);
  const view = new DataView(buffer);
  view.setUint8(0, 5);
  view.setUint8(1, on ? 1 : 0);
  return buffer;
};
