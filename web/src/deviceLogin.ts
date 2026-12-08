// Signing a device in with a QR code or a code (server/src/device_login.rs).
// Pure helpers (tests: tests/deviceLogin.test.ts); the screens are
// components/DeviceLogin.tsx.

/** The code's letters (no vowels, no look-alikes), as the server makes them. */
const ALPHABET = 'BCDFGHJKLMNPQRSTVWXZ';

/** What was typed, as a code (`BCDF-GHJK`), or null while it cannot be one. */
export const normalizeLoginCode = (input: string): string | null => {
  const letters = input.toUpperCase().replace(/[^A-Z0-9]/g, '');
  if (letters.length !== 8 || ![...letters].every((c) => ALPHABET.includes(c))) return null;
  return `${letters.slice(0, 4)}-${letters.slice(4)}`;
};

/** As it is being typed: upper case, the dash after four letters. */
export const formatTypedCode = (input: string): string => {
  const letters = input.toUpperCase().replace(/[^A-Z0-9]/g, '').slice(0, 8);
  return letters.length > 4 ? `${letters.slice(0, 4)}-${letters.slice(4)}` : letters;
};

/** The code in a page address (`?login_code=…`, the QR code's link). */
export const loginCodeFromUrl = (search: string): string | null =>
  normalizeLoginCode(new URLSearchParams(search).get('login_code') ?? '');

/** The address without `login_code` (it is not left in the history). */
export const withoutLoginCode = (pathname: string, search: string, hash: string): string => {
  const params = new URLSearchParams(search);
  params.delete('login_code');
  const rest = params.toString();
  return `${pathname}${rest ? `?${rest}` : ''}${hash}`;
};

export type PollAnswer =
  | { status: 'waiting' }
  | { status: 'denied'; error?: string }
  | { status: 'expired' }
  | { status: 'approved'; token: string; username: string; role: string };

export const parsePollAnswer = (data: unknown): PollAnswer => {
  const d = (data ?? {}) as Record<string, unknown>;
  if (d.status === 'approved' && typeof d.token === 'string' && d.token && typeof d.username === 'string') {
    return { status: 'approved', token: d.token, username: d.username, role: typeof d.role === 'string' ? d.role : 'user' };
  }
  // Refused by the server, not by the approver: its reason is shown.
  if (d.status === 'denied' && typeof d.error === 'string' && d.error) return { status: 'denied', error: d.error };
  if (d.status === 'waiting' || d.status === 'denied') return { status: d.status };
  return { status: 'expired' };
};

/** m:ss. */
export const countdown = (secs: number): string => {
  const s = Math.max(0, Math.floor(secs));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
};
