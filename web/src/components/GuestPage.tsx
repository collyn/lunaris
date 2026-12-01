import { useEffect, useState } from 'react';
import '../App.css';
import { t } from '../i18n';
import { GUEST_KEY, guestPassFrom, guestPassToUse, inviteTokenFrom, type GuestPass } from '../invite';
import { StreamPlayer } from './StreamPlayer';

const readStored = (): unknown => {
  try {
    const raw = sessionStorage.getItem(GUEST_KEY);
    return raw ? JSON.parse(raw) : null;
  } catch {
    return null;
  }
};

const forgetPass = () => {
  try { sessionStorage.removeItem(GUEST_KEY); } catch { /* nothing kept */ }
};

/** The pass this tab goes on with for `token` (see guestPassToUse). */
const passFor = (token: string | null): GuestPass | null => {
  const { pass, forget } = guestPassToUse(token, readStored(), Date.now());
  if (forget) forgetPass();
  return pass;
};

// The token is taken out of the address bar at once (a screen shared or
// photographed must not show it); this tab keeps the guest's sign-in in
// sessionStorage only, never as the browser's account sign-in.
const takeToken = (): string | null => {
  const token = inviteTokenFrom(window.location.hash);
  if (window.location.hash) window.history.replaceState(null, '', window.location.pathname);
  return token;
};

/** /invite#lnv_...: a guest of an invite link (server/src/invites.rs). */
export default function GuestPage() {
  const [token, setToken] = useState<string | null>(takeToken);
  const [pass, setPass] = useState<GuestPass | null>(() => passFor(token));
  const [name, setName] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [ended, setEnded] = useState(false);

  // A new #lnv_ link pasted into this open tab is a new invite, as when the
  // tab opened with it.
  useEffect(() => {
    const onHash = () => {
      if (!inviteTokenFrom(window.location.hash)) return;
      const next = takeToken();
      setToken(next);
      setPass(passFor(next));
      setError(null);
      setEnded(false);
    };
    window.addEventListener('hashchange', onHash);
    return () => window.removeEventListener('hashchange', onHash);
  }, []);

  const join = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!token) return;
    setBusy(true);
    setError(null);
    try {
      const r = await fetch(`${window.location.origin}/api/invites/redeem`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ token, name }),
      });
      const data = await r.json().catch(() => ({}));
      const got = r.ok ? guestPassFrom(data, Date.now()) : null;
      if (!got) {
        setError(t(typeof data.error === 'string' ? data.error : 'Could not open the invite'));
        return;
      }
      try { sessionStorage.setItem(GUEST_KEY, JSON.stringify(got)); } catch { /* private mode: this tab only */ }
      setPass(got);
    } catch {
      setError(t('Could not open the invite'));
    } finally {
      setBusy(false);
    }
  };

  if (pass && !ended) {
    return (
      <StreamPlayer
        hostId={pass.host_id}
        hostName={pass.host_name}
        token={pass.token}
        sourceFiles={false}
        appId={0}
        simple
        viewOnly={pass.view_only}
        guest
        onBack={() => {
          forgetPass();
          setEnded(true);
        }}
      />
    );
  }

  return (
    <div className="guest-page">
      <div className="auth-card-wrapper">
        <div className="auth-card">
          <div className="auth-header">
            <img className="auth-logo" src="/favicon.svg" alt="Lunaris" width={48} height={48} />
            {ended ? (
              <>
                <h2>{t('The session has ended')}</h2>
                <p>{t('You can close this tab.')}</p>
              </>
            ) : token ? (
              <>
                <h2>{t('You are invited')}</h2>
                <p>{t('Someone shares a computer with you. Say your name: the person there sees it.')}</p>
              </>
            ) : (
              <>
                <h2>{t('This invite link is not complete')}</h2>
                <p>{t('Open the whole link you were sent, or ask for a new one.')}</p>
              </>
            )}
          </div>
          {error && (
            <div className="auth-error-banner">
              <span className="error-icon">⚠️</span>
              <span>{error}</span>
            </div>
          )}
          {token && !ended && (
            <form onSubmit={join} className="auth-form">
              <div className="form-group">
                <label htmlFor="guestName">{t('Your name')}</label>
                <input
                  id="guestName"
                  value={name}
                  maxLength={64}
                  onChange={e => setName(e.target.value)}
                  autoFocus
                  required
                  autoComplete="name"
                />
              </div>
              <button type="submit" className="btn-primary auth-submit" disabled={busy || !name.trim()}>
                {busy ? <div className="inline-loader"></div> : t('Join')}
              </button>
            </form>
          )}
        </div>
      </div>
    </div>
  );
}
