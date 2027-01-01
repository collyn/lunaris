import { useEffect, useState } from 'react';
import { t } from '../i18n';
import { ago, methodLabel, sortSignIns, type SignIn } from '../sessions';

/**
 * Sign-ins (server/src/sessions.rs) and ending one: every account's on the
 * Users page, or with `own` the signed-in account's ("My sign-ins").
 */
export function AdminSessions({ token, apiBase, own = false }: { token: string; apiBase: () => string; own?: boolean }) {
  const base = own ? '/api/auth/sessions' : '/api/admin/sessions';
  const [list, setList] = useState<SignIn[] | null>(null);
  const [error, setError] = useState('');
  const [filter, setFilter] = useState<string>('all');
  const [ending, setEnding] = useState<SignIn | null>(null);
  const [busy, setBusy] = useState(false);
  const [round, setRound] = useState(0);

  useEffect(() => {
    let live = true;
    const load = async () => {
      try {
        const r = await fetch(`${apiBase()}${base}`, { headers: { Authorization: `Bearer ${token}` } });
        if (!live) return;
        if (r.status === 404) { setError(t('This server is from before this page: update it to see this.')); return; }
        if (!r.ok) { setError(t('Could not read the sign-ins')); return; }
        setError('');
        setList(await r.json());
      } catch {
        if (live) setError(t('Cannot reach the server'));
      }
    };
    const first = window.setTimeout(() => void load(), 0);
    // "Last used" and "connected" change: read again now and then.
    const timer = window.setInterval(() => void load(), 15_000);
    return () => { live = false; window.clearTimeout(first); window.clearInterval(timer); };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [token, round]);

  const end = async () => {
    if (!ending) return;
    setBusy(true);
    try {
      const r = await fetch(`${apiBase()}${base}/${encodeURIComponent(ending.id)}`, {
        method: 'DELETE',
        headers: { Authorization: `Bearer ${token}` },
      });
      if (!r.ok && r.status !== 404) {
        const d = await r.json().catch(() => ({}));
        setError(t(typeof d.error === 'string' ? d.error : 'Could not end the sign-in'));
        return;
      }
      // Ending this page's own sign-in signs this page out.
      if (ending.current) { window.location.reload(); return; }
      setEnding(null);
      setRound(n => n + 1);
    } catch {
      setError(t('Cannot reach the server'));
    } finally {
      setBusy(false);
    }
  };

  const users = list ? [...new Map(list.map(s => [s.user_id, s.username])).entries()].sort((a, b) => a[1].localeCompare(b[1])) : [];
  const shown = list ? sortSignIns(list, filter) : [];
  const when = (unix: number) => { const [text, v] = ago(unix); return t(text, v); };

  return (
    <>
      {!own && <div className="section-header" style={{ marginTop: '2rem' }}>
        <div>
          <h2 className="section-title" style={{ fontSize: '1.25rem' }}>{t('Sign-in sessions')}</h2>
          <p className="section-subtitle">{t('Where each account is signed in. Ending a sign-in signs that device out at once and ends its sessions.')}</p>
        </div>
        {users.length > 1 && (
          <select className="stream-select" value={filter} onChange={e => setFilter(e.target.value)} aria-label={t('Account')}>
            <option value="all">{t('All accounts')}</option>
            {users.map(([id, name]) => <option key={id} value={id}>{name}</option>)}
          </select>
        )}
      </div>}
      {error && <div className="auth-error-banner" style={{ marginBottom: '1rem' }}><span className="error-icon">⚠️</span><span>{error}</span></div>}
      <div className="admin-table-container">
        <table className="admin-table stacked">
          <thead>
            <tr>
              {!own && <th>{t('Account')}</th>}
              <th>{t('Device')}</th>
              <th>{t('Address')}</th>
              <th>{t('Signed in with')}</th>
              <th>{t('Signed in')}</th>
              <th>{t('Last used')}</th>
              <th>{t('Actions')}</th>
            </tr>
          </thead>
          <tbody>
            {shown.map(s => (
              <tr key={s.id}>
                {!own && (
                  <td className="cell-title">
                    <span style={{ fontWeight: 600, color: 'var(--text-main)' }}>{s.username}</span>
                    {s.role === 'admin' && <span className="badge-tech" style={{ marginLeft: '0.4rem' }}>{t('Admin')}</span>}
                    {s.current && <div style={{ fontSize: '0.78rem', color: 'var(--accent-cyan)' }}>{t('This sign-in')}</div>}
                  </td>
                )}
                <td data-label={t('Device')}>
                  <span title={s.user_agent}>{s.browser}</span>
                  {own && s.current && <div style={{ fontSize: '0.78rem', color: 'var(--accent-cyan)' }}>{t('This sign-in')}</div>}
                  {s.new_device && (
                    <div style={{ fontSize: '0.75rem', color: '#d97706', fontWeight: 600 }} title={t('Signed in from a browser and network never seen for this account')}>
                      {t('New device')}
                    </div>
                  )}
                  {s.connected && (
                    <div className="host-status-badge" style={{ fontSize: '0.78rem', color: 'var(--text-muted)' }}>
                      <span className="status-indicator online" /> {t('Connected now')}
                    </div>
                  )}
                </td>
                <td data-label={t('Address')}><code>{s.ip || '—'}</code></td>
                <td data-label={t('Signed in with')}>{t(methodLabel(s.method))}</td>
                <td data-label={t('Signed in')}><span title={new Date(s.created_at * 1000).toLocaleString()}>{when(s.created_at)}</span></td>
                <td data-label={t('Last used')}><span title={new Date(s.last_seen_at * 1000).toLocaleString()}>{when(s.last_seen_at)}</span></td>
                <td className="cell-actions">
                  <button type="button" className="btn-secondary" style={{ padding: '0.35rem 0.8rem', fontSize: '0.8rem', whiteSpace: 'nowrap' }} onClick={() => setEnding(s)}>
                    {t('Sign out')}
                  </button>
                </td>
              </tr>
            ))}
            {list && shown.length === 0 && (
              <tr>
                <td colSpan={own ? 6 : 7} style={{ textAlign: 'center', padding: '2rem', color: 'var(--text-muted)' }}>
                  {t('No sign-ins yet. Sign-ins made before this server version are not listed; they end by themselves within 7 days.')}
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
      {list && list.length > 0 && (
        <p className="form-hint" style={{ marginTop: '0.6rem' }}>{t('Sign-ins made before this server version are not listed; they end by themselves within 7 days, or at once with a new password.')}</p>
      )}

      {ending && (
        <div className="admin-modal-overlay" onClick={() => setEnding(null)}>
          <div className="admin-modal" onClick={e => e.stopPropagation()} style={{ maxWidth: '440px' }}>
            <div className="admin-modal-header">
              <h3>{t('Sign out this device?')}</h3>
              <button onClick={() => setEnding(null)} className="btn-close-modal" aria-label={t('Close')}>
                <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5"><line x1="18" y1="6" x2="6" y2="18" /><line x1="6" y1="6" x2="18" y2="18" /></svg>
              </button>
            </div>
            <div className="admin-modal-body">
              <p style={{ color: 'var(--text-muted)', lineHeight: 1.6, margin: 0 }}>
                {ending.current
                  ? t('This is the sign-in of this page: you will be signed out here.')
                  : t('%1 on %2 (%3) is signed out at once; a session open there ends.', ending.username, ending.browser, ending.ip || '?')}
              </p>
            </div>
            <div className="admin-modal-footer">
              <button type="button" className="btn-secondary" onClick={() => setEnding(null)}>{t('Cancel')}</button>
              <button type="button" className="btn-primary" disabled={busy} onClick={() => void end()}
                style={{ background: 'linear-gradient(135deg, #ef4444, #dc2626)', boxShadow: '0 4px 15px rgba(239, 68, 68, 0.2)' }}>
                {t('Sign out')}
              </button>
            </div>
          </div>
        </div>
      )}
    </>
  );
}

/** "My sign-ins": the signed-in account's own, in a dialog. */
export function MySessionsDialog({ token, apiBase, onClose }: { token: string; apiBase: () => string; onClose: () => void }) {
  return (
    <div className="admin-modal-overlay" onClick={onClose}>
      <div className="admin-modal" onClick={e => e.stopPropagation()} style={{ width: 'min(960px, 94vw)', maxWidth: '94vw' }} role="dialog" aria-modal="true" aria-labelledby="my-signins-title">
        <div className="admin-modal-header">
          <h3 id="my-signins-title">{t('My sign-ins')}</h3>
          <button onClick={onClose} className="btn-close-modal" aria-label={t('Close')}>
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5"><line x1="18" y1="6" x2="6" y2="18" /><line x1="6" y1="6" x2="18" y2="18" /></svg>
          </button>
        </div>
        <div className="admin-modal-body">
          <p style={{ margin: 0, color: 'var(--text-muted)', lineHeight: 1.6 }}>
            {t('Where this account is signed in. Sign out any you do not know, then ask an administrator for a new password.')}
          </p>
          <AdminSessions token={token} apiBase={apiBase} own />
        </div>
        <div className="admin-modal-footer">
          <button type="button" className="btn-secondary" onClick={onClose}>{t('Close')}</button>
        </div>
      </div>
    </div>
  );
}
