// First start of a server (server/src/setup.rs): no account yet, the first
// admin is made with the one-time setup code the server wrote to a file.
// Pure functions (tests/setup.test.ts).

/** Where the server keeps the code, per kind of install (shown as a hint). */
export const SETUP_CODE_PLACES: { label: string; path: string }[] = [
  { label: 'Linux packages', path: '/var/lib/lunaris/setup_code.txt' },
  { label: 'Windows', path: '%ProgramData%\\Lunaris\\Server\\setup_code.txt' },
  { label: 'Other installs', path: 'setup_code.txt in the server\'s data folder' },
];

/**
 * The code in the address the installer opens (`#setup-<code>`), "" for
 * none: whoever just installed the server is not asked for it. After the
 * "#" it is never sent by the browser, and the page takes it out of the
 * address at once.
 */
export const setupCodeFromHash = (hash: string): string => /^#setup-([0-9a-z-]{8,128})$/i.exec(hash)?.[1] ?? '';

/** What GET /api/setup answered: true only for a clear "needed". Older
 *  servers (no such endpoint) and errors show the sign-in page. */
export const parseSetupStatus = (ok: boolean, data: unknown): boolean =>
  ok && !!data && typeof data === 'object' && (data as Record<string, unknown>).needed === true;

/** The shortest password the server takes for a new password of an account
 *  (setup, a new user, a reset). Passwords made before keep working. */
export const MIN_ACCOUNT_PASSWORD = 10;

/** Why a new account password is not taken (an English key for t()), or null. */
export const newPasswordError = (password: string): string | null =>
  password.length < MIN_ACCOUNT_PASSWORD ? 'Password must be at least 10 characters long' : null;

/** Why the form can't be sent yet (an English key for t()), or null. The
 *  server checks the same, and the code. */
export const setupFormError = (code: string, username: string, password: string, confirm: string): string | null => {
  if (!code.replace(/[^0-9a-z]/gi, '')) return 'Enter the setup code';
  if (!username.trim()) return 'Username is required';
  const weak = newPasswordError(password);
  if (weak) return weak;
  if (password !== confirm) return 'The passwords do not match';
  return null;
};
