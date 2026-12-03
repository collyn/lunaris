// Sign-ins (server/src/sessions.rs), as the Users page lists them.
// Pure (tests: tests/sessions.test.ts).

export interface SignIn {
  id: string;
  user_id: string;
  username: string;
  role: string;
  created_at: number;
  last_seen_at: number;
  expires_at: number;
  ip?: string | null;
  browser: string;
  user_agent: string;
  method: string;
  /** This page's own sign-in. */
  current: boolean;
  /** It has an open connection (a session or the computer list) now. */
  connected: boolean;
  /** From a browser and network never seen for the account. */
  new_device?: boolean;
}

/** How it signed in, in English for t(). */
export const methodLabel = (method: string): string => {
  switch (method) {
    case 'password': return 'Password';
    case 'two_factor': return 'Password and two-step code';
    case 'recovery_code': return 'Password and recovery code';
    case 'qr': return 'QR code or code';
    case 'setup': return 'First start';
    case 'two_factor_off': return 'Two-step sign-in turned off';
    default: return method || '?';
  }
};

/** "now", "5 min", "3 h", "2 d" since `unix` (seconds), as [text, value] for t(). */
export const ago = (unix: number, nowMs = Date.now()): [string, string] => {
  const s = Math.max(0, Math.floor(nowMs / 1000) - unix);
  if (s < 60) return ['just now', ''];
  if (s < 3600) return ['%1 min ago', String(Math.floor(s / 60))];
  if (s < 86_400) return ['%1 h ago', String(Math.floor(s / 3600))];
  return ['%1 d ago', String(Math.floor(s / 86_400))];
};

/** Sign-ins of one user, or all; this one first, then the most recently used. */
export const sortSignIns = (list: SignIn[], userId: string | 'all'): SignIn[] =>
  list
    .filter((s) => userId === 'all' || s.user_id === userId)
    .sort((a, b) => Number(b.current) - Number(a.current) || b.last_seen_at - a.last_seen_at);
