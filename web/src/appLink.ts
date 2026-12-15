// What became of a lunaris:// link (server/src/link_tickets.rs,
// /api/links/status): the page cannot see whether the browser found a
// program for the link, but the desktop app trades the link's ticket with
// the server as soon as it starts, and says its version. No trade after a
// few seconds: the app is probably not installed here. A trade by an old
// app: an update is offered.

import { compareVersions } from './agentUpdate';

const DOWNLOAD = 'https://github.com/collyn/lunaris/releases/download';

/** The system this browser runs on, as far as the desktop app goes. */
export type AppSystem = 'windows' | 'linux' | 'macos' | 'other';

export const appSystem = (userAgent: string): AppSystem => {
  if (/Android|iPhone|iPad|iPod|CrOS/i.test(userAgent)) return 'other';
  if (/Windows/i.test(userAgent)) return 'windows';
  if (/Macintosh|Mac OS X/i.test(userAgent)) return 'macos';
  if (/Linux|X11/i.test(userAgent)) return 'linux';
  return 'other';
};

/** One way to install or update the desktop app: a sentence (an English
 *  key for t()), and a command to copy or a file to download. */
export type AppInstallStep = { text: string; command?: string; download?: string };

/** How to install the desktop app of `version` on `system` (the same steps
 *  update it). From 0.11 the app is one download with the agent (published
 *  under the agent's file names, which installed agents update from); the
 *  agent of it runs only once the computer is added to a server. */
export function appInstallSteps(system: AppSystem, version: string): AppInstallStep[] {
  const v = version.replace(/^v/, '');
  const base = `${DOWNLOAD}/v${v}`;
  switch (system) {
    case 'windows': {
      const url = `${base}/lunaris-agent-installer-windows.exe`;
      return [
        { text: 'Download the installer and run it:', download: url },
        {
          text: 'Or paste this in PowerShell:',
          command: `irm ${url} -OutFile "$env:TEMP\\lunaris-installer.exe"; & "$env:TEMP\\lunaris-installer.exe"`,
        },
      ];
    }
    case 'linux': {
      const deb = `lunaris-agent_${v}_amd64.deb`;
      // Kept under a name of its own: run without arguments it is the
      // viewer (under the agent's name, the agent).
      const appImage = `${base}/lunaris-agent-linux-x86_64.AppImage`;
      return [
        { text: 'Ubuntu 24.04 or later, Debian 13 or later, Linux Mint 22 or later: paste this in a terminal:', command: `curl -fLO ${base}/${deb}\nsudo apt install ./${deb}` },
        {
          text: 'Other Linux systems: the AppImage (running it once makes it the program for Lunaris links):',
          command: `curl -fL -o ~/Lunaris.AppImage ${appImage}\nchmod +x ~/Lunaris.AppImage\n~/Lunaris.AppImage`,
        },
      ];
    }
    case 'macos':
      // A browser does not say which processor the Mac has: both are offered.
      return [
        { text: 'A Mac with Apple silicon (M1 and later): download, unzip, and move Lunaris to Applications:', download: `${base}/Lunaris-${v}-macos-arm64.zip` },
        { text: 'A Mac with an Intel processor:', download: `${base}/Lunaris-${v}-macos-x86_64.zip` },
        { text: 'Open Lunaris once: macOS asks to confirm it the first time (System Settings, Privacy & Security, Open Anyway). Then try again here.' },
      ];
    case 'other':
      return [];
  }
}

/** What the page shows for a link: nothing yet, nothing at all (the app
 *  opened and is current), that the app seems missing, or that it is old. */
export type AppLinkVerdict = 'wait' | 'fine' | 'missing' | 'old';

/** After this long without the app taking the link, the page says so (the
 *  browser first asks whether to open the app: that takes a click). */
export const APP_LINK_MISSING_MS = 6000;
/** The page asks the server this often, */
export const APP_LINK_POLL_MS = 1000;
/** and gives up after this long (a ticket lasts a minute). */
export const APP_LINK_WATCH_MS = 70_000;

/** The server's answer for a ticket, as far as it is understood. */
export type AppLinkStatus = { state: 'waiting' | 'opened' | 'expired'; clientVersion: string | null; latestVersion: string | null };

export function parseAppLinkStatus(body: unknown): AppLinkStatus | null {
  if (!body || typeof body !== 'object') return null;
  const b = body as Record<string, unknown>;
  const state = b.state === 'waiting' || b.state === 'opened' || b.state === 'expired' ? b.state : null;
  if (!state) return null;
  const version = (x: unknown) => (typeof x === 'string' && /^[0-9A-Za-z.+_-]{1,32}$/.test(x) ? x : null);
  return { state, clientVersion: version(b.client_version), latestVersion: version(b.latest_version) };
}

/** `elapsedMs` since the link was opened. An app that does not say its
 *  version is older than the first one that does (0.9.3). */
export function appLinkVerdict(status: AppLinkStatus, elapsedMs: number): AppLinkVerdict {
  if (status.state === 'opened') {
    if (!status.latestVersion) return 'fine';
    if (!status.clientVersion) return 'old';
    return compareVersions(status.clientVersion, status.latestVersion) < 0 ? 'old' : 'fine';
  }
  if (status.state === 'expired') return 'missing';
  return elapsedMs >= APP_LINK_MISSING_MS ? 'missing' : 'wait';
}

const DISMISSED_KEY = 'lunaris_app_update_dismissed';

/** Whether the person already closed the "update the app" notice for `version`. */
export const appUpdateDismissed = (storage: Pick<Storage, 'getItem'>, version: string): boolean => {
  try { return storage.getItem(DISMISSED_KEY) === version; } catch { return false; }
};

export const dismissAppUpdate = (storage: Pick<Storage, 'setItem'>, version: string): void => {
  try { storage.setItem(DISMISSED_KEY, version); } catch { /* private mode */ }
};
