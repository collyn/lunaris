import { useEffect, useRef, useState } from 'react';
import { t } from '../i18n';
import { countdown, formatTypedCode, normalizeLoginCode, parsePollAnswer } from '../deviceLogin';

/**
 * Signing a device in with a QR code or a code (server/src/device_login.rs):
 * the sign-in page's "With a QR code" (this device asks and waits), and the
 * dialog where someone signed in approves (scanned link, or the code typed).
 */

type Started = { code: string; poll: string; qr: string | null; link: string | null; until: number; interval: number };

/** The sign-in page's QR code: shows the code, waits for an approval. */
export function DeviceLoginPanel({ serverUrl, onSignedIn }: {
  /** The server (the sign-in page's Server URL). */
  serverUrl: string;
  onSignedIn: (session: { token: string; username: string; role: string }) => void;
}) {
  const [started, setStarted] = useState<Started | null>(null);
  const [state, setState] = useState<'loading' | 'waiting' | 'denied' | 'expired' | 'error'>('loading');
  const [error, setError] = useState('');
  const [now, setNow] = useState(() => Date.now());
  const [round, setRound] = useState(0);
  const base = serverUrl.replace(/\/+$/, '');
  // The latest callback, for the polling timer.
  const signedIn = useRef(onSignedIn);
  useEffect(() => { signedIn.current = onSignedIn; }, [onSignedIn]);

  // A new code (again after "Get a new code").
  useEffect(() => {
    let live = true;
    const begin = window.setTimeout(async () => {
      setState('loading');
      setError('');
      try {
        const r = await fetch(`${base}/api/auth/device/start`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ base }),
        });
        const d = await r.json().catch(() => ({}));
        if (!live) return;
        if (!r.ok || typeof d.code !== 'string') {
          setError(t(typeof d.error === 'string' ? d.error : 'Could not get a sign-in code'));
          setState('error');
          return;
        }
        setStarted({
          code: d.code,
          poll: d.poll_token,
          qr: typeof d.qr === 'string' ? d.qr : null,
          link: typeof d.link === 'string' ? d.link : null,
          until: Date.now() + (Number(d.expires_in) || 300) * 1000,
          interval: Math.max(1, Number(d.interval) || 2) * 1000,
        });
        setState('waiting');
      } catch {
        if (!live) return;
        setError(t('Cannot reach the server'));
        setState('error');
      }
    }, 0);
    return () => { live = false; window.clearTimeout(begin); };
  }, [base, round]);

  // Asks until approved, denied or expired.
  useEffect(() => {
    if (!started || state !== 'waiting') return;
    let live = true;
    const timer = window.setInterval(async () => {
      setNow(Date.now());
      if (Date.now() > started.until) { setState('expired'); return; }
      try {
        const r = await fetch(`${base}/api/auth/device/poll`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ poll_token: started.poll }),
        });
        const answer = parsePollAnswer(await r.json().catch(() => null));
        if (!live) return;
        if (answer.status === 'approved') {
          setState('loading');
          signedIn.current({ token: answer.token, username: answer.username, role: answer.role });
        } else if (answer.status === 'denied' && answer.error) {
          setError(t(answer.error));
          setState('error');
        } else if (answer.status !== 'waiting') {
          setState(answer.status);
        }
      } catch { /* a blip: asked again next time */ }
    }, started.interval);
    return () => { live = false; window.clearInterval(timer); };
  }, [base, started, state]);

  const left = started ? Math.max(0, (started.until - now) / 1000) : 0;
  return (
    <div className="device-login">
      {state === 'error' && <div className="auth-error-banner"><span className="error-icon">⚠️</span><span>{error}</span></div>}
      {started && state === 'waiting' && (
        <>
          {started.qr && <img className="device-login-qr" src={started.qr} alt={t('QR code to sign in')} width={220} height={220} />}
          <div className="device-login-code" aria-label={t('Sign-in code')}>{started.code}</div>
          {/^https?:\/\/(localhost|127\.|\[::1\])/i.test(base) && (
            <div className="device-login-note">{t('This page is open at this computer\'s own address: another device cannot open the QR code\'s link. Type the code there instead.')}</div>
          )}
          <ol className="device-login-steps">
            <li>{t('On a phone or computer where you are signed in to Lunaris, scan this QR code.')}</li>
            <li>{t('Or open Lunaris there, choose "Sign in another device" (top right) and type the code.')}</li>
            <li>{t('Check that the code matches and approve: this device then signs in as you.')}</li>
          </ol>
          <div className="device-login-wait">
            <span className="inline-loader" aria-hidden="true" /> {t('Waiting for an approval… (%1)', countdown(left))}
          </div>
        </>
      )}
      {state === 'loading' && <div className="device-login-wait"><span className="inline-loader" aria-hidden="true" /></div>}
      {(state === 'denied' || state === 'expired') && (
        <div className="device-login-ended">
          <p>{state === 'denied' ? t('The sign-in was refused on the other device.') : t('The code has expired.')}</p>
          <button type="button" className="btn-primary" onClick={() => setRound(n => n + 1)}>{t('Get a new code')}</button>
        </div>
      )}
    </div>
  );
}

type DeviceInfo = { code: string; ip: string; your_ip?: string; same_network?: boolean; browser: string; age_secs: number; expires_in: number };

/** Signed in: approve (or refuse) a device that shows a code. */
export function ApproveDeviceDialog({ token, username, apiBase, initialCode, onClose }: {
  token: string;
  /** Who is signed in here: the device signs in as them. */
  username: string;
  apiBase: () => string;
  /** From a scanned link (`?login_code=`). */
  initialCode?: string | null;
  onClose: () => void;
}) {
  const [typed, setTyped] = useState(initialCode ?? '');
  const [device, setDevice] = useState<DeviceInfo | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [done, setDone] = useState<'approved' | 'denied' | null>(null);

  const look = async (input: string) => {
    const code = normalizeLoginCode(input);
    if (!code) { setError(t('A code is 8 letters, like BCDF-GHJK.')); return; }
    setBusy(true);
    setError('');
    try {
      const r = await fetch(`${apiBase()}/api/auth/device/${encodeURIComponent(code)}`, { headers: { Authorization: `Bearer ${token}` } });
      const d = await r.json().catch(() => ({}));
      if (!r.ok) { setError(t(typeof d.error === 'string' ? d.error : 'Could not find this code')); return; }
      setDevice(d as DeviceInfo);
    } catch {
      setError(t('Cannot reach the server'));
    } finally {
      setBusy(false);
    }
  };

  // A scanned link: the device is looked up at once (nothing is approved
  // without a click).
  const lookedUp = useRef(false);
  useEffect(() => {
    if (lookedUp.current || !initialCode) return;
    lookedUp.current = true;
    const timer = window.setTimeout(() => void look(initialCode), 0);
    return () => window.clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [initialCode]);

  const answer = async (approve: boolean) => {
    if (!device) return;
    setBusy(true);
    setError('');
    try {
      const r = await fetch(`${apiBase()}/api/auth/device/${encodeURIComponent(device.code)}/approve`, {
        method: 'POST',
        headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
        body: JSON.stringify({ approve }),
      });
      const d = await r.json().catch(() => ({}));
      if (!r.ok) { setError(t(typeof d.error === 'string' ? d.error : 'Could not answer')); return; }
      setDone(approve ? 'approved' : 'denied');
    } catch {
      setError(t('Cannot reach the server'));
    } finally {
      setBusy(false);
    }
  };

  const minutes = device ? Math.max(1, Math.round(device.age_secs / 60)) : 0;
  return (
    <div className="admin-modal-overlay" onClick={onClose}>
      <div className="admin-modal" onClick={e => e.stopPropagation()} role="dialog" aria-modal="true" aria-labelledby="approve-device-title">
        <div className="admin-modal-header">
          <h3 id="approve-device-title">{t('Sign in another device')}</h3>
          <button onClick={onClose} className="btn-close-modal" aria-label={t('Close')}>
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5"><line x1="18" y1="6" x2="6" y2="18" /><line x1="6" y1="6" x2="18" y2="18" /></svg>
          </button>
        </div>
        <div className="admin-modal-body">
          {error && <div className="auth-error-banner"><span className="error-icon">⚠️</span><span>{error}</span></div>}
          {done ? (
            <p style={{ margin: 0, lineHeight: 1.6 }}>
              {done === 'approved' ? t('Done: the device signs in as you in a moment.') : t('Refused: the device is not signed in.')}
            </p>
          ) : !device ? (
            <form onSubmit={e => { e.preventDefault(); void look(typed); }} className="auth-form" style={{ gap: '0.75rem' }}>
              <p style={{ margin: 0, color: 'var(--text-muted)', lineHeight: 1.6 }}>
                {t('Type the code shown on the device that wants to sign in (its sign-in page, "Sign in with a QR code or a code").')}
              </p>
              <input
                className="device-login-input"
                value={typed}
                onChange={e => setTyped(formatTypedCode(e.target.value))}
                placeholder="BCDF-GHJK"
                autoFocus
                autoComplete="off"
                autoCapitalize="characters"
                spellCheck={false}
                aria-label={t('Sign-in code')}
              />
              <button type="submit" className="btn-primary" disabled={busy || !normalizeLoginCode(typed)}>{t('Continue')}</button>
            </form>
          ) : (
            <>
              {device.same_network === false && (
                <div className="device-login-danger" role="alert">
                  <strong>{t('That device is on another network than this one.')}</strong>
                  <span>{t('It is at %1, you are at %2. If you are not in front of it yourself, someone may have sent you this code: refuse.', device.ip, device.your_ip || '?')}</span>
                </div>
              )}
              <div className="device-login-warning">
                <strong>{t('This signs that device in as you (%1).', username)}</strong>
                <span>{t('Approve only a device you are in front of and that you asked to sign in yourself. Never approve a code someone sent you.')}</span>
              </div>
              <dl className="ssd-card ssd-info">
                <div className="ssd-info-row"><dt>{t('Code')}</dt><dd><code className="device-login-code small">{device.code}</code></dd></div>
                <div className="ssd-info-row"><dt>{t('Device')}</dt><dd>{device.browser}</dd></div>
                <div className="ssd-info-row"><dt>{t('Address')}</dt><dd><code>{device.ip}</code></dd></div>
                <div className="ssd-info-row"><dt>{t('Asked')}</dt><dd>{device.age_secs < 60 ? t('just now') : t('%1 min ago', String(minutes))}</dd></div>
              </dl>
              <p style={{ margin: 0, color: 'var(--text-muted)', fontSize: '0.85rem' }}>{t('Check that this code is the one on the device\'s screen.')}</p>
            </>
          )}
        </div>
        <div className="admin-modal-footer">
          {done || !device ? (
            <button type="button" className="btn-secondary" onClick={onClose}>{t('Close')}</button>
          ) : (
            <>
              <button type="button" className="btn-secondary" disabled={busy} onClick={() => void answer(false)}>{t('Refuse')}</button>
              <button type="button" className="btn-primary" disabled={busy} onClick={() => void answer(true)}>{t('Approve')}</button>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
