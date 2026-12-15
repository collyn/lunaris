import { useCallback, useEffect, useState } from 'react';
import { t } from '../i18n';
import { MAX_APPS, appFromSuggestion, appProblem, joinArgs, splitArgs, splitNames, type AppConfig, type AppSuggestion, type HostApps } from '../hostApps';
import AppPicker, { AppIcon } from './AppPicker';

/**
 * The applications a computer offers on their own (Computer settings ›
 * Applications), like Sunshine's list: each opens in the Lunaris app with
 * its windows as windows of the viewer's computer. Asked of the computer's
 * agent each time (its apps.json); saved as a whole list.
 */

const TOO_OLD = "That computer did not answer: its Lunaris agent is probably too old for this. Update it first.";

/** The form of one application: its lists as text. */
type Draft = { id: number; name: string; path: string; args: string; working_dir: string; process_names: string };

const toDraft = (app: AppConfig): Draft => ({
  id: app.id,
  name: app.name,
  path: app.path,
  args: joinArgs(app.args),
  working_dir: app.working_dir ?? '',
  process_names: app.process_names.join(', '),
});

const fromDraft = (d: Draft): AppConfig => ({
  id: d.id,
  name: d.name.trim(),
  path: d.path.trim(),
  args: splitArgs(d.args),
  working_dir: d.working_dir.trim() || null,
  process_names: splitNames(d.process_names),
});

type Props = {
  hostId: string;
  token: string;
  apiBase: () => string;
  /** Busy saving: the dialog is not closed meanwhile. */
  onBusy: (busy: boolean) => void;
};

export default function HostAppsPanel({ hostId, token, apiBase, onBusy }: Props) {
  const [loaded, setLoaded] = useState<HostApps | null>(null);
  const [apps, setApps] = useState<AppConfig[]>([]);
  const [editing, setEditing] = useState<{ index: number; draft: Draft } | null>(null);
  const [loadError, setLoadError] = useState('');
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [busy, setBusy] = useState(false);
  const [picking, setPicking] = useState(false);

  const url = `${apiBase()}/api/admin/hosts/${encodeURIComponent(hostId)}/apps`;

  const why = async (response: Response, fallback: string) => {
    try {
      const body = await response.json();
      if (body?.code === 'agent_too_old') return t(TOO_OLD);
      if (typeof body?.error === 'string' && body.error) return t(body.error);
    } catch { /* not JSON */ }
    return t(fallback);
  };

  const take = (list: HostApps) => {
    setLoaded(list);
    setApps(list.apps);
    setEditing(null);
  };

  const load = useCallback(async () => {
    setLoadError('');
    try {
      const response = await fetch(url, { headers: { Authorization: `Bearer ${token}` } });
      if (!response.ok) { setLoadError(await why(response, 'Could not load the applications of this computer')); return; }
      take(await response.json());
    } catch {
      setLoadError(t('Could not reach the server'));
    }
  }, [url, token]);

  useEffect(() => { load(); }, [load]);

  const dirty = loaded !== null && JSON.stringify(apps) !== JSON.stringify(loaded.apps);

  const save = async (list: AppConfig[]) => {
    setBusy(true); onBusy(true); setError(''); setNotice('');
    try {
      const response = await fetch(url, {
        method: 'PUT',
        headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
        body: JSON.stringify({ apps: list }),
      });
      if (!response.ok) { setError(await why(response, 'Could not save the applications')); return; }
      const saved: HostApps = await response.json();
      // The programs to add stay as they were.
      take({ ...saved, suggestions: loaded?.suggestions ?? [] });
      setPicking(false);
      setNotice(t('Saved.'));
    } catch {
      setError(t('Could not reach the server'));
    } finally {
      setBusy(false); onBusy(false);
    }
  };

  const startNew = (from?: AppSuggestion) => {
    setNotice('');
    setPicking(false);
    const app = from ? appFromSuggestion(from) : { id: 0, name: '', path: '', args: [], working_dir: null, process_names: [] };
    setEditing({ index: -1, draft: toDraft(app) });
  };

  const keepEdit = () => {
    if (!editing) return;
    const app = fromDraft(editing.draft);
    if (appProblem(app)) return;
    setApps(list => (editing.index < 0 ? [...list, app] : list.map((a, i) => (i === editing.index ? app : a))));
    setEditing(null);
  };

  const remove = (index: number) => {
    setApps(list => list.filter((_, i) => i !== index));
    setNotice('');
  };

  const set = (key: keyof Draft, value: string) => setEditing(e => (e ? { ...e, draft: { ...e.draft, [key]: value } } : e));

  if (loadError) {
    return (
      <div className="csd-status">
        <p className="csd-error" role="alert">{loadError}</p>
        <button type="button" className="btn-secondary" onClick={load}>{t('Retry')}</button>
      </div>
    );
  }
  if (!loaded) return <p className="csd-status">{t('Asking the computer…')}</p>;

  const problem = editing ? appProblem(fromDraft(editing.draft)) : '';
  const iconOf = (app: AppConfig) => (app.id ? loaded.icons?.[String(app.id)] : undefined);

  return (
    <>
      <h3 className="ssd-section">{t('Applications')}</h3>
      <p className="hap-intro">
        {t('Each one opens in the Lunaris app on its own: its windows, dialogs included, become windows of your computer. Choose one from the arrow beside Connect.')}
      </p>
      {!loaded.supported && (
        <div className="csd-note" role="note">{t('Applications open on their own from Windows, macOS and Linux computers (KDE Plasma, GNOME with the Lunaris extension, or an X11 desktop).')}</div>
      )}

      <div className="ssd-card hap-list">
        {apps.length === 0 && !editing && <p className="hap-empty">{t('No applications yet.')}</p>}
        {apps.map((app, index) => (
          editing?.index === index ? null : (
            <div className="hap-row" key={`${app.id}-${index}`}>
              <AppIcon icon={iconOf(app)} name={app.name} size={32} />
              <div className="hap-row-text">
                <div className="hap-row-name">{app.name}</div>
                <div className="hap-row-path" title={app.path}>{app.path}{app.args.length ? ` ${joinArgs(app.args)}` : ''}</div>
              </div>
              <div className="hap-row-actions">
                <button type="button" className="btn-secondary" disabled={busy || !!editing} onClick={() => setEditing({ index, draft: toDraft(app) })}>{t('Edit')}</button>
                <button type="button" className="btn-secondary danger" disabled={busy || !!editing} onClick={() => remove(index)}>{t('Remove')}</button>
              </div>
            </div>
          )
        ))}

        {editing && (
          <div className="hap-form">
            <label className="hap-field">
              <span>{t('Name')}</span>
              <input className="csd-input" value={editing.draft.name} maxLength={80} autoFocus onChange={(e) => set('name', e.target.value)} />
            </label>
            <label className="hap-field">
              <span>{t('Program')}</span>
              <input className="csd-input" value={editing.draft.path} placeholder="C:\Program Files\App\app.exe" spellCheck={false} onChange={(e) => set('path', e.target.value)} />
            </label>
            <label className="hap-field">
              <span>{t('Arguments')}</span>
              <input className="csd-input" value={editing.draft.args} placeholder={t('Optional')} spellCheck={false} onChange={(e) => set('args', e.target.value)} />
            </label>
            <label className="hap-field">
              <span>{t('Start in')}</span>
              <input className="csd-input" value={editing.draft.working_dir} placeholder={t('Optional: the program\'s folder')} spellCheck={false} onChange={(e) => set('working_dir', e.target.value)} />
            </label>
            <label className="hap-field">
              <span>{t('Other programs')}</span>
              <input className="csd-input" value={editing.draft.process_names} placeholder="game-win64.exe" spellCheck={false} onChange={(e) => set('process_names', e.target.value)} />
              <small>{t('When it starts another program whose windows are its own (a launcher): their file names, separated by commas.')}</small>
            </label>
            <div className="hap-form-actions">
              {problem && <span className="csd-error">{t(problem)}</span>}
              <button type="button" className="btn-secondary" onClick={() => setEditing(null)}>{t('Cancel')}</button>
              <button type="button" className="btn-primary" disabled={!!problem} onClick={keepEdit}>{t(editing.index < 0 ? 'Add' : 'Done')}</button>
            </div>
          </div>
        )}
      </div>

      {!editing && apps.length < MAX_APPS && (
        <div className="hap-add">
          <button type="button" className="btn-primary" disabled={busy} onClick={() => setPicking(p => !p)}>
            {picking ? t('Hide the programs') : t('Choose a program')}
          </button>
          <button type="button" className="btn-secondary" disabled={busy} onClick={() => startNew()}>{t('Type its path')}</button>
        </div>
      )}
      {!editing && picking && (
        <div className="ssd-card hap-picker">
          <AppPicker suggestions={loaded.suggestions} apps={apps} busy={busy} onPick={(s) => startNew(s)} />
        </div>
      )}

      <div className="hap-save">
        <span className={error ? 'csd-error' : 'hap-notice'} role={error ? 'alert' : undefined}>{error || notice}</span>
        <button type="button" className="btn-secondary" disabled={!dirty || busy} onClick={() => { setApps(loaded.apps); setEditing(null); }}>{t('Undo changes')}</button>
        <button type="button" className="btn-primary" disabled={!dirty || busy || !!editing} onClick={() => save(apps)}>{busy ? t('Saving…') : t('Save applications')}</button>
      </div>
    </>
  );
}
