import { useCallback, useEffect, useState } from 'react';
import { t } from '../i18n';
import { MAX_APPS, appFromSuggestion, fetchAppChoices, safeIcon, type AppChoice, type AppSuggestion, type HostApps, type OpenWindowChoice } from '../hostApps';
import AppPicker, { AppIcon } from './AppPicker';

const TOO_OLD = "That computer did not answer: its Lunaris agent is probably too old for this. Update it first.";

type Props = {
  hostId: string;
  hostName: string;
  token: string;
  apiBase: () => string;
  isAdmin: boolean;
  /** Opens an application in the Lunaris app. */
  onOpen: (app: AppChoice) => void;
  /** Opens one window open there now in the Lunaris app. */
  onOpenWindow: (w: OpenWindowChoice) => void;
  /** Computer settings › Applications (names, arguments, removing). */
  onManage?: () => void;
  onClose: () => void;
};

/**
 * A computer's applications, in the middle of the screen: a grid of icons,
 * each opening in the Lunaris app on its own. Administrators add one by
 * choosing among the programs there (running, or in its Start Menu).
 */
export default function HostAppsDialog({ hostId, hostName, token, apiBase, isAdmin, onOpen, onOpenWindow, onManage, onClose }: Props) {
  const [choices, setChoices] = useState<AppChoice[] | null>(null);
  const [openWindows, setOpenWindows] = useState<OpenWindowChoice[]>([]);
  const [supported, setSupported] = useState(true);
  const [error, setError] = useState('');
  // Adding: the computer's list as set up, with the programs to add.
  const [adding, setAdding] = useState(false);
  const [setup, setSetup] = useState<HostApps | null>(null);
  const [setupError, setSetupError] = useState('');
  const [busy, setBusy] = useState(false);

  const adminUrl = `${apiBase()}/api/admin/hosts/${encodeURIComponent(hostId)}/apps`;

  const why = async (response: Response, fallback: string) => {
    try {
      const body = await response.json();
      if (body?.code === 'agent_too_old') return t(TOO_OLD);
      if (typeof body?.error === 'string' && body.error) return t(body.error);
    } catch { /* not JSON */ }
    return t(fallback);
  };

  const load = useCallback(async () => {
    const result = await fetchAppChoices(apiBase(), token, hostId);
    if ('error' in result) { setError(t(result.error)); return; }
    setError('');
    setSupported(result.supported);
    setChoices(result.apps);
    setOpenWindows(result.windows);
  }, [apiBase, token, hostId]);

  useEffect(() => {
    let live = true;
    fetchAppChoices(apiBase(), token, hostId).then(result => {
      if (!live) return;
      if ('error' in result) { setError(t(result.error)); return; }
      setSupported(result.supported);
      setChoices(result.apps);
      setOpenWindows(result.windows);
    });
    return () => { live = false; };
  }, [apiBase, token, hostId]);

  const startAdding = async () => {
    setAdding(true);
    setSetupError('');
    setSetup(null);
    try {
      const response = await fetch(adminUrl, { headers: { Authorization: `Bearer ${token}` } });
      if (!response.ok) { setSetupError(await why(response, 'Could not load the applications of this computer')); return; }
      setSetup(await response.json());
    } catch {
      setSetupError(t('Could not reach the server'));
    }
  };

  const add = async (s: AppSuggestion) => {
    if (!setup) return;
    setBusy(true);
    setSetupError('');
    try {
      const response = await fetch(adminUrl, {
        method: 'PUT',
        headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
        body: JSON.stringify({ apps: [...setup.apps, appFromSuggestion(s)] }),
      });
      if (!response.ok) { setSetupError(await why(response, 'Could not save the applications')); return; }
      const saved: HostApps = await response.json();
      setSetup({ ...saved, suggestions: setup.suggestions });
      setChoices(saved.apps.map(a => ({ id: a.id, name: a.name, icon: safeIcon(saved.icons?.[String(a.id)]) })));
      setAdding(false);
    } catch {
      setSetupError(t('Could not reach the server'));
    } finally {
      setBusy(false);
    }
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || busy) return;
      e.stopPropagation();
      if (adding) setAdding(false); else onClose();
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [adding, busy, onClose]);

  const full = (choices?.length ?? 0) >= MAX_APPS;

  return (
    <div className="host-confirm-overlay" onMouseDown={(e) => { if (e.target === e.currentTarget && !busy) onClose(); }}>
      <div className="apd-card" role="dialog" aria-modal="true" aria-labelledby="apdTitle">
        <div className="apd-head">
          {adding && (
            <button type="button" className="apd-back" disabled={busy} onClick={() => setAdding(false)} aria-label={t('Back')}>
              <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M15 18l-6-6 6-6" /></svg>
            </button>
          )}
          <div className="apd-title-wrap">
            <h2 id="apdTitle" className="apd-title">{adding ? t('Add an application') : t('Applications')}</h2>
            <div className="apd-sub">{hostName}</div>
          </div>
          <button type="button" className="apd-close" disabled={busy} onClick={onClose} aria-label={t('Close')}>
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" aria-hidden="true"><path d="M18 6L6 18M6 6l12 12" /></svg>
          </button>
        </div>

        <div className="apd-body">
          {!adding && (
            <>
              {error && (
                <div className="apd-status">
                  <p className="csd-error" role="alert">{error}</p>
                  <button type="button" className="btn-secondary" onClick={() => { setError(''); load(); }}>{t('Retry')}</button>
                </div>
              )}
              {!error && !choices && <p className="apd-status">{t('Asking the computer…')}</p>}
              {!error && choices && !supported && (
                <div className="csd-note" role="note">{t('Applications open on their own from Windows, macOS and Linux computers (KDE Plasma, GNOME with the Lunaris extension, or an X11 desktop).')}</div>
              )}
              {!error && choices && (
                <>
                  {choices.length === 0 && (
                    <p className="apd-status">{isAdmin ? t('No applications yet. Add the programs people may open on their own.') : t('No applications yet.')}</p>
                  )}
                  <div className="app-grid app-grid-large">
                    {choices.map(app => (
                      <button key={app.id} type="button" className="app-tile" title={t('Open %1 in the Lunaris app', app.name)} onClick={() => onOpen(app)}>
                        <AppIcon icon={app.icon} name={app.name} size={48} />
                        <span className="app-tile-name">{app.name}</span>
                      </button>
                    ))}
                    {isAdmin && supported && !full && (
                      <button type="button" className="app-tile app-tile-add" onClick={startAdding}>
                        <span className="app-icon app-icon-add" aria-hidden="true">
                          <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round"><path d="M12 5v14M5 12h14" /></svg>
                        </span>
                        <span className="app-tile-name">{t('Add')}</span>
                      </button>
                    )}
                  </div>
                  {choices.length > 0 && <p className="apd-hint">{t('Each one opens in the Lunaris app; its windows and dialogs become windows of your computer.')}</p>}
                  {supported && openWindows.length > 0 && (
                    <>
                      <div className="app-picker-heading apd-section">
                        <span>{t('Open there now')}</span>
                        <button type="button" className="link-btn" onClick={load}>{t('Refresh')}</button>
                      </div>
                      <div className="app-grid app-grid-large">
                        {openWindows.map(w => (
                          <button key={w.id} type="button" className="app-tile" title={t('Open %1 in the Lunaris app', w.title)} onClick={() => onOpenWindow(w)}>
                            <AppIcon icon={w.icon} name={w.name || w.title} size={48} />
                            <span className="app-tile-name">{w.title}</span>
                          </button>
                        ))}
                      </div>
                    </>
                  )}
                </>
              )}
            </>
          )}

          {adding && (
            <>
              {setupError && <p className="csd-error apd-error" role="alert">{setupError}</p>}
              {!setup && !setupError && <p className="apd-status">{t('Looking for the programs on that computer…')}</p>}
              {setup && <AppPicker suggestions={setup.suggestions} apps={setup.apps} busy={busy} onPick={add} />}
            </>
          )}
        </div>

        {isAdmin && onManage && (
          <div className="apd-foot">
            {adding && <span className="apd-foot-note">{t('Not in the list?')}</span>}
            <button type="button" className="link-btn" disabled={busy} onClick={onManage}>
              {adding ? t('Type its path instead') : t('Manage applications')}
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
