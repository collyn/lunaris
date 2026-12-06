import { useEffect, useRef, useState } from 'react';
import { t } from '../i18n';
import {
  APP_LINK_POLL_MS, APP_LINK_WATCH_MS, appInstallSteps, appLinkVerdict, appSystem, appUpdateDismissed, dismissAppUpdate,
  parseAppLinkStatus, type AppLinkStatus,
} from '../appLink';
import { webVersion } from '../serverInfo';

interface AppLinkDialogProps {
  /** The ticket of the lunaris:// link that was just opened. */
  ticket: string;
  hostName: string;
  token: string;
  apiBase: () => string;
  /** Opens the link again (a new ticket). */
  onRetry?: () => void;
  onClose: () => void;
}

/** Follows a lunaris:// link that was just opened (appLink.ts): shows
 *  nothing while the desktop app may still take it, then how to install
 *  the app when none did, or that the app that did is old. */
export function AppLinkDialog({ ticket, hostName, token, apiBase, onRetry, onClose }: AppLinkDialogProps) {
  const [status, setStatus] = useState<AppLinkStatus | null>(null);
  const [elapsed, setElapsed] = useState(0);
  const [copied, setCopied] = useState<number | null>(null);
  // What the page passes now, for the watch that started with the ticket.
  const live = useRef({ onClose, token, apiBase });
  useEffect(() => { live.current = { onClose, token, apiBase }; });

  useEffect(() => {
    const started = Date.now();
    let stopped = false;
    let timer: number | undefined;
    const ask = async () => {
      if (stopped) return;
      try {
        const r = await fetch(`${live.current.apiBase()}/api/links/status`, {
          method: 'POST',
          headers: { Authorization: `Bearer ${live.current.token}`, 'Content-Type': 'application/json' },
          body: JSON.stringify({ ticket }),
        });
        // A server from before it could say: nothing is shown.
        if (r.status === 404 || r.status === 405) { live.current.onClose(); return; }
        const parsed = r.ok ? parseAppLinkStatus(await r.json().catch(() => null)) : null;
        if (stopped) return;
        if (parsed) setStatus(parsed);
        setElapsed(Date.now() - started);
        // Opened or expired: nothing more will change.
        if (parsed && parsed.state !== 'waiting') return;
      } catch {
        // The server could not be asked now: asked again.
      }
      if (Date.now() - started < APP_LINK_WATCH_MS) timer = window.setTimeout(ask, APP_LINK_POLL_MS);
    };
    timer = window.setTimeout(ask, APP_LINK_POLL_MS);
    return () => { stopped = true; window.clearTimeout(timer); };
  }, [ticket]);

  const verdict = status ? appLinkVerdict(status, elapsed) : 'wait';
  const latest = status?.latestVersion || webVersion();
  const skipOld = verdict === 'old' && !!latest && appUpdateDismissed(localStorage, latest);
  useEffect(() => {
    if (verdict === 'fine' || skipOld) live.current.onClose();
  }, [verdict, skipOld]);
  if (verdict === 'wait' || verdict === 'fine' || skipOld) return null;

  const old = verdict === 'old';
  const system = appSystem(navigator.userAgent);
  const steps = latest ? appInstallSteps(system, latest) : [];
  const copy = (i: number, command: string) => {
    navigator.clipboard?.writeText(command).then(() => setCopied(i)).catch(() => setCopied(null));
  };
  const dismiss = () => {
    if (old && latest) dismissAppUpdate(localStorage, latest);
    onClose();
  };

  return (
    <div className="admin-modal-overlay" onClick={dismiss}>
      <div className="admin-modal app-link-dialog" role="dialog" aria-modal="true" aria-labelledby="appLinkTitle" onClick={e => e.stopPropagation()}>
        <div className="admin-modal-header">
          <h3 id="appLinkTitle">{old ? t('Update the Lunaris app') : t('The Lunaris app did not open')}</h3>
          <button onClick={dismiss} className="btn-close-modal" aria-label={t('Close')}>
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5">
              <line x1="18" y1="6" x2="6" y2="18" />
              <line x1="6" y1="6" x2="18" y2="18" />
            </svg>
          </button>
        </div>
        <div className="admin-modal-body">
          {old ? (
            <p className="invite-intro">
              {status?.clientVersion
                ? t('The Lunaris app on this computer is version %1; version %2 is out. It still works, but update it to get the fixes and new features.', status.clientVersion, latest)
                : t('The Lunaris app on this computer is older than version %1. It still works, but update it to get the fixes and new features.', latest)}
            </p>
          ) : (
            <>
              <div className="auth-error-banner">
                <span className="error-icon">⚠️</span>
                <span>{t('The Lunaris app did not open %1. It is probably not installed on this computer.', hostName)}</span>
              </div>
              <p className="invite-intro">
                {t('If the browser asked whether to open the app and you have just allowed it, close this. Otherwise install the app, then try again.')}
              </p>
            </>
          )}
          {steps.length === 0 && (
            <p className="invite-intro">{t('The Lunaris app is for Windows, Linux and macOS computers. On this device, open the computer in the browser instead.')}</p>
          )}
          {steps.map((step, i) => (
            <div key={i} className="server-update-step">
              <p>{t(step.text)}</p>
              {step.download && (
                <a className="btn-primary app-link-download" href={step.download} rel="noreferrer">{t('Download the Lunaris app')}</a>
              )}
              {step.command && (
                <div className="server-update-command">
                  <pre>{step.command}</pre>
                  <button type="button" className="btn-secondary" onClick={() => copy(i, step.command!)}>
                    {copied === i ? t('Copied') : t('Copy')}
                  </button>
                </div>
              )}
            </div>
          ))}
          <div className="admin-modal-footer">
            <button type="button" className="btn-secondary" onClick={dismiss}>{old ? t('Later') : t('Close')}</button>
            {!old && onRetry && <button type="button" className="btn-primary" onClick={onRetry}>{t('Try again')}</button>}
          </div>
        </div>
      </div>
    </div>
  );
}
