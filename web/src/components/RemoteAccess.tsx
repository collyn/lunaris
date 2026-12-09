import { useEffect, useState } from 'react';
import { createPortal } from 'react-dom';
import { t } from '../i18n';
import { useLunadesk } from '../lunadesk';

// Remote access through Lunadesk (server/src/lunadesk.rs), for people who do
// not know what a tunnel is: a step-by-step guide, the card on the computers
// page, and the state they share.

const GLOBE = (size: number) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <circle cx="12" cy="12" r="9" /><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18" />
  </svg>
);

const copyText = async (text: string): Promise<boolean> => {
  try { await navigator.clipboard.writeText(text); return true; } catch { return false; }
};

function CopyButton({ text, className }: { text: string; className?: string }) {
  const [copied, setCopied] = useState(false);
  return (
    <button type="button" className={className ?? 'btn-secondary'} onClick={() => void copyText(text).then(ok => {
      if (ok) { setCopied(true); window.setTimeout(() => setCopied(false), 1500); }
    })}>{copied ? t('Copied') : t('Copy')}</button>
  );
}

const DISMISS_KEY = 'lunaris_remote_card_hidden';

interface CardProps {
  token: string;
  apiBase: () => string;
  onOpen: () => void;
}

/** On the computers page, for administrators: an offer to turn remote access
 *  on, or a line with the address once it is on. */
export function RemoteAccessCard({ token, apiBase, onOpen }: CardProps) {
  const { state } = useLunadesk(token, apiBase, 15000);
  const [hidden, setHidden] = useState(() => { try { return localStorage.getItem(DISMISS_KEY) === '1'; } catch { return false; } });
  if (!state) return null;
  const { phase } = state;

  if (!state.linked) {
    if (phase === 'pending') {
      return (
        <div className="update-banner remote-card" role="status">
          <span className="update-banner-icon">{GLOBE(18)}</span>
          <div className="update-banner-text"><strong>{t('Remote access is waiting for your approval on Lunadesk')}</strong></div>
          <div className="update-banner-actions">
            <button type="button" className="btn-primary update-banner-btn" onClick={onOpen}>{t('Continue')}</button>
          </div>
        </div>
      );
    }
    if (hidden) return null;
    return (
      <div className="update-banner remote-card remote-card-offer" role="region" aria-label={t('Remote access')}>
        <span className="update-banner-icon">{GLOBE(22)}</span>
        <div className="update-banner-text">
          <strong>{t('Use your computers from anywhere')}</strong>
          <span className="update-banner-sub">{t('Right now this page only opens on the same network as the server. Turn on remote access for your own https:// address that opens on your phone or any computer, anywhere. Nothing to install, nothing to change on the router.')}</span>
        </div>
        <div className="update-banner-actions">
          <button type="button" className="btn-primary update-banner-btn" onClick={onOpen}>{t('Turn on remote access')}</button>
          <button type="button" className="update-banner-close" onClick={() => { try { localStorage.setItem(DISMISS_KEY, '1'); } catch { /* private mode */ } setHidden(true); }}
            aria-label={t('Later (it stays under Administration → Remote access)')} title={t('Later (it stays under Administration → Remote access)')}>
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" aria-hidden="true">
              <line x1="18" y1="6" x2="6" y2="18" /><line x1="6" y1="6" x2="18" y2="18" />
            </svg>
          </button>
        </div>
      </div>
    );
  }

  const level = phase === 'connected' ? 'good' : phase === 'connecting' || phase === 'reconnecting' || phase === 'pending' ? 'wait' : 'bad';
  const text = phase === 'connected' ? t('Remote access is on')
    : phase === 'connecting' || phase === 'pending' ? t('Remote access is starting…')
    : phase === 'reconnecting' ? t('Remote access is connecting again…')
    : t('Remote access is not working');
  return (
    <div className={`remote-bar remote-bar-${level}`} role="status">
      <span className="remote-bar-dot" aria-hidden="true" />
      <span className="remote-bar-text">{text}</span>
      {state.url && (
        <>
          <a className="remote-bar-url" href={state.url} target="_blank" rel="noreferrer noopener">{state.url.replace(/^https:\/\//, '')}</a>
          <CopyButton text={state.url} className="btn-secondary remote-bar-btn" />
        </>
      )}
      <button type="button" className="btn-secondary remote-bar-btn" onClick={onOpen}>
        {level === 'bad' ? t('How to fix it') : t('Open on a phone')}
      </button>
    </div>
  );
}

interface WizardProps {
  token: string;
  apiBase: () => string;
  /** Right after the first administrator was made: asked as a question. */
  firstRun?: boolean;
  onClose: () => void;
  /** Opens the account's two-step sign-in settings. */
  onAccountSecurity?: () => void;
}

type View = 'intro' | 'code' | 'connecting' | 'done' | 'problem';

const STEPS = ['Start', 'Approve on Lunadesk', 'Done'];

/** Turning remote access on, one step at a time, in words anybody follows. */
export function RemoteAccessWizard({ token, apiBase, firstRun, onClose, onAccountSecurity }: WizardProps) {
  const { state, busy, error, act, setRequireMfa } = useLunadesk(token, apiBase, 2000);
  const [started, setStarted] = useState(false);
  const [mfaOn, setMfaOn] = useState<boolean | null>(null);

  const phase = state?.phase;
  const view: View = !state ? 'intro'
    : phase === 'pending' ? 'code'
    : phase === 'connecting' || (phase === 'reconnecting' && started) ? 'connecting'
    : phase === 'connected' ? 'done'
    : phase === 'unlinked' ? 'intro'
    : (phase === 'expired' || phase === 'denied' || phase === 'failed') && !started && !state.linked ? 'intro'
    : 'problem';

  // Whether the signed-in account has two-step sign-in, once there is an address.
  useEffect(() => {
    if (view !== 'done') return;
    let live = true;
    const read = async () => {
      try {
        const r = await fetch(`${apiBase()}/api/auth/mfa`, { headers: { Authorization: `Bearer ${token}` } });
        const body = r.ok ? await r.json() : null;
        if (live) setMfaOn(body ? !!body.enabled : null);
      } catch { /* left unknown */ }
    };
    void read();
    const timer = window.setInterval(() => void read(), 4000);
    return () => { live = false; window.clearInterval(timer); };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [view, token]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape') onClose(); };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [onClose]);

  const start = async () => { setStarted(true); await act('link'); };
  const stepIndex = view === 'intro' ? 0 : view === 'done' ? 2 : 1;
  const minutes = Math.max(1, Math.ceil((state?.expires_in ?? 0) / 60));

  let body: React.ReactNode;
  let actions: React.ReactNode;
  if (view === 'intro') {
    body = (
      <>
        <h2 id="remoteTitle">{firstRun ? t('Do you want to use this server from outside your home or office?') : t('Use your computers from anywhere')}</h2>
        <p>{t('Right now Lunaris only opens on the same network (the same Wi-Fi) as the server. Remote access gives this server its own address, like %1, that opens on your phone or any computer, anywhere.', 'https://your-name.lunadesk.link')}</p>
        <ul className="remote-facts">
          <li>{t('Nothing to install and nothing to change on the router.')}</li>
          <li>{t('You need a Lunadesk account. If you have none, you make one during the next step.')}</li>
          <li>{t('It takes about two minutes. You can turn it off again at any time.')}</li>
        </ul>
        {state && (phase === 'expired' || phase === 'denied' || phase === 'failed') && (
          <p className="install-hint">{t('An earlier try did not finish. Starting again is safe.')}</p>
        )}
        {firstRun && <p className="install-hint">{t('You can also do it later: Administration → Remote access.')}</p>}
      </>
    );
    actions = (
      <>
        <button type="button" className="btn-secondary" onClick={onClose}>{firstRun ? t('No, only on this network') : t('Later')}</button>
        <button type="button" className="btn-primary" onClick={() => void start()} disabled={busy || !state}>{busy ? t('Please wait…') : firstRun ? t('Yes, turn it on') : t('Start')}</button>
      </>
    );
  } else if (view === 'code' && state) {
    body = (
      <>
        <h2 id="remoteTitle">{t('Approve this server on Lunadesk')}</h2>
        <ol className="remote-steps">
          <li>
            <strong>{t('Open the Lunadesk page.')}</strong>{' '}
            {t('Press the button below. It opens in a new tab. On a phone, you can scan the square code instead.')}
            <div className="remote-open">
              {state.verify_url && <a className="btn-primary remote-open-btn" href={state.verify_url} target="_blank" rel="noreferrer noopener">{t('Open the Lunadesk page')}</a>}
              {state.qr && <img className="remote-qr remote-qr-small" src={state.qr} alt={t('QR code of the approval page')} width={112} height={112} />}
            </div>
          </li>
          <li><strong>{t('Sign in there,')}</strong> {t('or make a Lunadesk account if you have none.')}</li>
          <li>
            <strong>{t('Compare the code.')}</strong> {t('Lunadesk shows a code. Press Approve only if it is the same as this one:')}
            <div className="remote-code" aria-label={t('Code')}>{state.code}</div>
            <div className="install-hint">{t('This code works for about %1 more minutes.', String(minutes))}</div>
          </li>
          <li><strong>{t('Come back to this page.')}</strong> {t('It moves on by itself once you approve.')}</li>
        </ol>
        <p className="agent-update-progress"><span className="source-setup-spinner" aria-hidden="true" />{t('Waiting for your approval…')}</p>
      </>
    );
    actions = (
      <>
        <button type="button" className="btn-secondary" onClick={() => void act('cancel')} disabled={busy}>{t('Cancel')}</button>
        <button type="button" className="btn-secondary" onClick={onClose}>{t('Close this window')}</button>
      </>
    );
  } else if (view === 'connecting') {
    body = (
      <>
        <h2 id="remoteTitle">{t('Approved. Opening the connection…')}</h2>
        <p className="agent-update-progress"><span className="source-setup-spinner" aria-hidden="true" />{t('This usually takes a few seconds.')}</p>
      </>
    );
    actions = <button type="button" className="btn-secondary" onClick={onClose}>{t('Close this window')}</button>;
  } else if (view === 'done' && state) {
    const needMfa = state.require_mfa !== false && mfaOn === false;
    body = (
      <>
        <h2 id="remoteTitle">{t('Done! Remote access is on')}</h2>
        <p>{t('Your server\'s address:')}</p>
        {state.url && (
          <div className="remote-address">
            <a href={state.url} target="_blank" rel="noreferrer noopener"><code>{state.url}</code></a>
            <CopyButton text={state.url} />
          </div>
        )}
        {state.url_qr && (
          <div className="remote-phone">
            <img className="remote-qr" src={state.url_qr} alt={t('QR code of the address')} width={140} height={140} />
            <div>
              <strong>{t('On your phone')}</strong>
              <p className="install-hint">{t('Open the camera and point it at this square. Open the link it shows, then save the page as a bookmark or add it to the home screen.')}</p>
            </div>
          </div>
        )}
        <p className="install-hint">{t('Open this address anywhere and sign in with your Lunaris account, as you do here.')}</p>
        {state.require_mfa === false ? (
          <div className="remote-warn">
            <strong>{t('Anyone on the internet can now reach the sign-in page.')}</strong>{' '}
            {t('A password alone lets them in. Requiring two-step sign-in keeps strangers out even when they know a password.')}
            <div><button type="button" className="btn-primary" onClick={() => void setRequireMfa(true)} disabled={busy}>{t('Require two-step sign-in')}</button></div>
          </div>
        ) : needMfa ? (
          <div className="remote-warn">
            <strong>{t('One more step: turn on two-step sign-in for your account.')}</strong>{' '}
            {t('At this address Lunaris asks for a code from your phone besides the password, so a stolen password is not enough. Without it, your account cannot sign in from outside. You need an authenticator app on the phone (Google Authenticator, Microsoft Authenticator…).')}
            <div>
              {onAccountSecurity
                ? <button type="button" className="btn-primary" onClick={onAccountSecurity}>{t('Turn on two-step sign-in')}</button>
                : <span className="install-hint">{t('Press the shield at the top right of the page (Account security) and follow the steps there.')}</span>}
            </div>
          </div>
        ) : mfaOn ? (
          <p className="remote-ok">{t('Your account has two-step sign-in: it can sign in from anywhere. Other accounts need it too before they sign in from outside.')}</p>
        ) : null}
      </>
    );
    actions = <button type="button" className="btn-primary" onClick={onClose}>{t('Finish')}</button>;
  } else {
    const what = phase === 'expired' ? t('The code expired before it was approved.')
      : phase === 'denied' ? t('The request was turned down on Lunadesk.')
      : phase === 'revoked' ? t('Lunadesk no longer accepts this server. This happens when the link was removed on Lunadesk or another server took this address.')
      : phase === 'suspended' ? t('Lunadesk has turned this address off. Look at your account on Lunadesk; once it is on again, this server connects by itself.')
      : phase === 'reconnecting' ? t('The connection to Lunadesk dropped. The server keeps trying by itself: check that it has internet.')
      : t('It did not work this time.');
    const canRetry = phase === 'expired' || phase === 'denied' || phase === 'failed' || phase === 'revoked';
    body = (
      <>
        <h2 id="remoteTitle">{phase === 'reconnecting' ? t('Remote access is connecting again') : t('Remote access did not turn on')}</h2>
        <p>{what}</p>
        {state?.error && <p className="install-hint">{t(state.error)}</p>}
      </>
    );
    actions = (
      <>
        <button type="button" className="btn-secondary" onClick={onClose}>{t('Close')}</button>
        {canRetry && <button type="button" className="btn-primary" onClick={() => void start()} disabled={busy}>{t('Try again')}</button>}
      </>
    );
  }

  return createPortal(
    <div className="host-confirm-overlay remote-overlay" onMouseDown={(e) => { if (e.target === e.currentTarget) onClose(); }}>
      <div className="host-confirm-card remote-wizard" role="dialog" aria-modal="true" aria-labelledby="remoteTitle">
        <div className={`host-confirm-icon remote-icon${view === 'done' ? ' on' : ''}`} aria-hidden="true">{GLOBE(22)}</div>
        <div className="host-confirm-content">
          <ol className="remote-progress" aria-label={t('Steps')}>
            {STEPS.map((s, i) => (
              <li key={s} className={i < stepIndex ? 'past' : i === stepIndex ? 'now' : ''} aria-current={i === stepIndex ? 'step' : undefined}>
                <span>{i + 1}</span>{t(s)}
              </li>
            ))}
          </ol>
          <div aria-live="polite">{body}</div>
          {error && <div className="auth-error-banner" role="alert">{error}</div>}
        </div>
        <div className="host-confirm-actions">{actions}</div>
      </div>
    </div>,
    document.body,
  );
}
