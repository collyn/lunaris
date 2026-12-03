import { useEffect, useState } from 'react';
import { t } from '../i18n';
import { ago, methodLabel } from '../sessions';

type Notice = { id: string; created_at: number; browser: string; ip?: string | null; method: string };

/**
 * "New sign-in to your account" (server/src/sessions.rs): a sign-in from a
 * browser and network never seen for this account. "It was me" dismisses
 * it; "Not me" signs that device out at once and points to the account's
 * security (a new password from an administrator, two-step sign-in).
 */
export function SignInNotices({ token, apiBase, onShowSessions, onAccountSecurity }: {
  token: string;
  apiBase: () => string;
  onShowSessions: () => void;
  onAccountSecurity: () => void;
}) {
  const [notices, setNotices] = useState<Notice[]>([]);
  const [after, setAfter] = useState<'ended' | null>(null);

  useEffect(() => {
    let live = true;
    const load = async () => {
      try {
        const r = await fetch(`${apiBase()}/api/auth/notices`, { headers: { Authorization: `Bearer ${token}` } });
        if (live && r.ok) setNotices(await r.json());
      } catch { /* an older server or a blip */ }
    };
    const first = window.setTimeout(() => void load(), 0);
    const timer = window.setInterval(() => void load(), 60_000);
    return () => { live = false; window.clearTimeout(first); window.clearInterval(timer); };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [token]);

  const answer = async (n: Notice, mine: boolean) => {
    setNotices(list => list.filter(x => x.id !== n.id));
    try {
      const r = await fetch(`${apiBase()}/api/auth/notices/${encodeURIComponent(n.id)}`, {
        method: 'POST',
        headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
        body: JSON.stringify({ mine }),
      });
      if (r.ok && !mine) setAfter('ended');
    } catch { /* shown again at the next read */ }
  };

  if (!notices.length && !after) return null;
  return (
    <div className="signin-notices" role="region" aria-label={t('New sign-ins')}>
      {notices.map(n => {
        const [text, v] = ago(n.created_at);
        return (
          <div key={n.id} className="signin-notice" role="alert">
            <div>
              <strong>{t('New sign-in to your account')}</strong>
              <div>{t('%1 from %2, %3 (%4).', n.browser, n.ip || '?', t(text, v), t(methodLabel(n.method)))}</div>
            </div>
            <div className="signin-notice-actions">
              <button type="button" className="btn-secondary" onClick={() => void answer(n, true)}>{t('It was me')}</button>
              <button type="button" className="btn-primary signin-notice-danger" onClick={() => void answer(n, false)}>{t('Not me: sign it out')}</button>
            </div>
          </div>
        );
      })}
      {after === 'ended' && (
        <div className="signin-notice" role="status">
          <div>
            <strong>{t('That device is signed out.')}</strong>
            <div>{t('Someone may know your password: ask an administrator for a new one, turn on two-step sign-in, and look at your other sign-ins.')}</div>
          </div>
          <div className="signin-notice-actions">
            <button type="button" className="btn-secondary" onClick={() => { setAfter(null); onShowSessions(); }}>{t('My sign-ins')}</button>
            <button type="button" className="btn-primary" onClick={() => { setAfter(null); onAccountSecurity(); }}>{t('Account security')}</button>
            <button type="button" className="btn-secondary" onClick={() => setAfter(null)}>{t('Close')}</button>
          </div>
        </div>
      )}
    </div>
  );
}
