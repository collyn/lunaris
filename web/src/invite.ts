// Invite links (server/src/invites.rs): what the dialog offers, the link,
// and what a guest's tab keeps. Pure (tests: tests/invite.test.ts).

/** How long a link lasts, in minutes. */
export const INVITE_DURATIONS: readonly number[] = [15, 60, 8 * 60, 24 * 60];
/** Most people one link may let in (server/src/invites.rs MAX_USES). */
export const INVITE_MAX_PEOPLE = 20;

export type Invite = {
  id: string;
  label: string;
  created_by?: string | null;
  allow_control: boolean;
  ask_first: boolean;
  created_at: number;
  expires_at: number;
  max_uses: number;
  uses: number;
};

/** The full link for the path the server gave ("/invite#lnv_..."). */
export const inviteLink = (origin: string, path: string): string => `${origin.replace(/\/$/, '')}${path}`;

/** The token from the address bar's "#..." (null when there is none). */
export const inviteTokenFrom = (hash: string): string | null => {
  const token = hash.replace(/^#/, '').trim();
  return /^lnv_[0-9a-f]{16,120}$/.test(token) ? token : null;
};

/** "2 h 05 min" / "12 min" / "under a minute" until `expiresAt` (Unix seconds). */
export const timeLeft = (expiresAt: number, nowMs: number): { h: number; m: number } | null => {
  const s = Math.floor(expiresAt - nowMs / 1000);
  if (s <= 0) return null;
  return { h: Math.floor(s / 3600), m: Math.floor((s % 3600) / 60) };
};

/** What a guest's tab keeps (sessionStorage: never the account's sign-in). */
export type GuestPass = {
  token: string;
  host_id: string;
  host_name: string;
  view_only: boolean;
  expires_at: number;
  name: string;
};

export const GUEST_KEY = 'lunaris_guest';

export const guestPassFrom = (value: unknown, nowMs: number): GuestPass | null => {
  const v = value as Partial<GuestPass> | null;
  if (!v || typeof v.token !== 'string' || typeof v.host_id !== 'string' || typeof v.expires_at !== 'number') return null;
  if (v.expires_at * 1000 <= nowMs) return null;
  return {
    token: v.token,
    host_id: v.host_id,
    host_name: typeof v.host_name === 'string' ? v.host_name : v.host_id,
    view_only: v.view_only !== false,
    expires_at: v.expires_at,
    name: typeof v.name === 'string' ? v.name : '',
  };
};

/**
 * Which guest pass a tab opening /invite uses. A link with a token is a new
 * invite: the pass kept from an earlier one is forgotten (`forget`), or a
 * second link opened in the same tab showed the first computer, and a revoked
 * invite's pass was tried again (issue #8). Without a token (a reload: the
 * token is taken out of the address bar at once) the kept pass goes on while
 * it lasts.
 */
export const guestPassToUse = (
  token: string | null,
  stored: unknown,
  nowMs: number,
): { pass: GuestPass | null; forget: boolean } => {
  if (token) return { pass: null, forget: stored != null };
  return { pass: guestPassFrom(stored, nowMs), forget: false };
};
