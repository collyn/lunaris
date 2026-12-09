import { useCallback, useEffect, useState } from 'react';
import { t } from './i18n';

// The server's link to Lunadesk (server/src/lunadesk.rs): its state and the
// changes an administrator makes, shared by the Server page, Add computer and
// the remote access guide.

export type Lunadesk = {
  phase: 'unlinked' | 'pending' | 'expired' | 'denied' | 'failed' | 'connecting' | 'connected' | 'reconnecting' | 'revoked' | 'suspended';
  service: string;
  linked: boolean;
  name?: string | null;
  url?: string | null;
  /** The address as a QR code (servers from 0.9.9). */
  url_qr?: string | null;
  code?: string;
  verify_url?: string;
  qr?: string | null;
  expires_in?: number;
  error?: string | null;
  /** Sign-ins at the public address need two-step sign-in (absent on older servers). */
  require_mfa?: boolean;
};

/** The server's Lunadesk state, read every `everyMs`, and the changes an administrator makes. */
export function useLunadesk(token: string | null, apiBase: () => string, everyMs: number) {
  const [state, setState] = useState<Lunadesk | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  const load = useCallback(async () => {
    if (!token) return;
    try {
      const r = await fetch(`${apiBase()}/api/admin/server/lunadesk`, { headers: { Authorization: `Bearer ${token}` } });
      if (r.ok) setState(await r.json() as Lunadesk);
    } catch { /* an older server, or offline: nothing is shown */ }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [token]);

  useEffect(() => {
    const first = window.setTimeout(() => void load(), 0);
    const timer = window.setInterval(() => void load(), everyMs);
    return () => { window.clearTimeout(first); window.clearInterval(timer); };
  }, [load, everyMs]);

  const send = async (path: string, body?: unknown): Promise<boolean> => {
    setBusy(true);
    setError('');
    try {
      const r = await fetch(`${apiBase()}/api/admin/server/lunadesk/${path}`, {
        method: 'POST',
        headers: { Authorization: `Bearer ${token}`, ...(body !== undefined ? { 'Content-Type': 'application/json' } : {}) },
        ...(body !== undefined ? { body: JSON.stringify(body) } : {}),
      });
      const answer = await r.json().catch(() => null);
      if (!r.ok) { setError(answer && typeof answer.error === 'string' ? t(answer.error) : t('Could not change it')); return false; }
      setState(answer as Lunadesk);
      return true;
    } catch {
      setError(t('Cannot reach the server'));
      return false;
    } finally {
      setBusy(false);
    }
  };

  return {
    state,
    busy,
    error,
    reload: load,
    act: (what: 'link' | 'cancel' | 'unlink') => send(what),
    setRequireMfa: (on: boolean) => send('require-mfa', { on }),
  };
}
