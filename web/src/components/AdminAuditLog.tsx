import React, { useEffect, useRef, useState } from 'react';
import { t } from '../i18n';
import { AUDIT_GROUPS, auditIsWarning, auditQuery, describeAudit, type AuditEvent, type AuditFilter } from '../audit';

interface AdminAuditLogProps {
  token: string;
  getBackendHost: () => string;
  getBackendProtocol: () => { http: string; ws: string };
}

type Named = { id: string; name: string };

const PERIODS: { days: number; label: () => string }[] = [
  { days: 1, label: () => t('Last 24 hours') },
  { days: 7, label: () => t('Last 7 days') },
  { days: 30, label: () => t('Last 30 days') },
  { days: 0, label: () => t('All kept') },
];

/** The access log (server/src/audit.rs), for administrators. */
export function AdminAuditLog({ token, getBackendHost, getBackendProtocol }: AdminAuditLogProps) {
  const apiBase = () => `${getBackendProtocol().http}//${getBackendHost()}`;
  const auth = { Authorization: `Bearer ${token}` };

  const [filter, setFilter] = useState<AuditFilter>({ kinds: '', hostId: '', userId: '', days: 7 });
  const [events, setEvents] = useState<AuditEvent[]>([]);
  const [next, setNext] = useState<number | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [users, setUsers] = useState<Named[]>([]);
  const [hosts, setHosts] = useState<Named[]>([]);
  const [retention, setRetention] = useState<number | null>(null);
  const [retentionInput, setRetentionInput] = useState('');
  const [limits, setLimits] = useState<{ min: number; max: number }>({ min: 1, max: 3650 });
  const [savingRetention, setSavingRetention] = useState(false);
  const [retentionNote, setRetentionNote] = useState<string | null>(null);
  const [exporting, setExporting] = useState(false);
  // Answers to an older filter are dropped.
  const generation = useRef(0);

  const load = async (f: AuditFilter, before: number | null) => {
    const mine = before ? generation.current : ++generation.current;
    setLoading(true);
    setError(null);
    try {
      const r = await fetch(`${apiBase()}/api/admin/audit?${auditQuery(f, before)}`, { headers: auth });
      if (mine !== generation.current) return;
      if (!r.ok) {
        setError(r.status === 404 ? t('This server has no access log yet: update it.') : t('Could not load the access log'));
        return;
      }
      const data = await r.json();
      const rows: AuditEvent[] = Array.isArray(data.events) ? data.events : [];
      setEvents(prev => (before ? [...prev, ...rows] : rows));
      setNext(typeof data.next_before_id === 'number' ? data.next_before_id : null);
    } catch {
      if (mine === generation.current) setError(t('Connection error while loading the access log'));
    } finally {
      if (mine === generation.current) setLoading(false);
    }
  };

  useEffect(() => { load(filter, null); }, [filter]);

  useEffect(() => {
    (async () => {
      try {
        const [u, h, s] = await Promise.all([
          fetch(`${apiBase()}/api/admin/users`, { headers: auth }),
          fetch(`${apiBase()}/api/hosts`, { headers: auth }),
          fetch(`${apiBase()}/api/admin/audit/settings`, { headers: auth }),
        ]);
        if (u.ok) {
          const list = await u.json();
          if (Array.isArray(list)) setUsers(list.map((x: { id: string; username: string }) => ({ id: x.id, name: x.username })).sort((a, b) => a.name.localeCompare(b.name)));
        }
        if (h.ok) {
          const list = await h.json();
          if (Array.isArray(list)) setHosts(list.map((x: { id: string; name: string }) => ({ id: x.id, name: x.name || x.id })).sort((a, b) => a.name.localeCompare(b.name)));
        }
        if (s.ok) {
          const v = await s.json();
          setRetention(v.retention_days);
          setRetentionInput(String(v.retention_days));
          setLimits({ min: v.min_days ?? 1, max: v.max_days ?? 3650 });
        }
      } catch {
        // The filters stay without names; the log itself says what failed.
      }
    })();
  }, []);

  const saveRetention = async (e: React.FormEvent) => {
    e.preventDefault();
    const days = Number(retentionInput);
    if (!Number.isInteger(days) || days < limits.min || days > limits.max) {
      setRetentionNote(t('Keep the log for %1 to %2 days.', limits.min, limits.max));
      return;
    }
    setSavingRetention(true);
    setRetentionNote(null);
    try {
      const r = await fetch(`${apiBase()}/api/admin/audit/settings`, {
        method: 'PUT',
        headers: { ...auth, 'Content-Type': 'application/json' },
        body: JSON.stringify({ retention_days: days }),
      });
      const data = await r.json().catch(() => ({}));
      if (r.ok) {
        setRetention(data.retention_days ?? days);
        setRetentionNote(t('Saved'));
      } else {
        setRetentionNote(data.error || t('Could not save'));
      }
    } catch {
      setRetentionNote(t('Could not save'));
    } finally {
      setSavingRetention(false);
    }
  };

  const exportCsv = async () => {
    setExporting(true);
    try {
      const q = auditQuery(filter, null, Date.now(), 100_000);
      const r = await fetch(`${apiBase()}/api/admin/audit/export?${q}`, { headers: auth });
      if (!r.ok) {
        setError(t('Could not export the access log'));
        return;
      }
      const blob = await r.blob();
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `lunaris-access-log-${new Date().toISOString().slice(0, 10)}.csv`;
      document.body.appendChild(a);
      a.click();
      a.remove();
      URL.revokeObjectURL(url);
    } catch {
      setError(t('Could not export the access log'));
    } finally {
      setExporting(false);
    }
  };

  const set = (patch: Partial<AuditFilter>) => setFilter(f => ({ ...f, ...patch }));

  return (
    <div className="admin-page-container">
      <div className="section-header">
        <div>
          <h1 className="section-title">{t('Access log')}</h1>
          <p className="section-subtitle">
            {t('Who signed in, who opened which computer and for how long, file transfers, and what administrators changed. Chat messages and the clipboard are never logged.')}
          </p>
        </div>
        <button onClick={exportCsv} disabled={exporting} className="btn-secondary" style={{ padding: '0.6rem 1.2rem', fontSize: '0.9rem' }}>
          {exporting ? <div className="inline-loader"></div> : t('Export CSV')}
        </button>
      </div>

      <div className="audit-filters">
        <label>
          <span>{t('Show')}</span>
          <select className="admin-select" value={filter.kinds} onChange={e => set({ kinds: e.target.value })}>
            {AUDIT_GROUPS.map(g => <option key={g.value} value={g.value}>{g.label()}</option>)}
          </select>
        </label>
        <label>
          <span>{t('User')}</span>
          <select className="admin-select" value={filter.userId} onChange={e => set({ userId: e.target.value })}>
            <option value="">{t('Everyone')}</option>
            {users.map(u => <option key={u.id} value={u.id}>{u.name}</option>)}
          </select>
        </label>
        <label>
          <span>{t('Computer')}</span>
          <select className="admin-select" value={filter.hostId} onChange={e => set({ hostId: e.target.value })}>
            <option value="">{t('All computers')}</option>
            {hosts.map(h => <option key={h.id} value={h.id}>{h.name}</option>)}
          </select>
        </label>
        <label>
          <span>{t('Period')}</span>
          <select className="admin-select" value={filter.days} onChange={e => set({ days: Number(e.target.value) })}>
            {PERIODS.map(p => <option key={p.days} value={p.days}>{p.label()}</option>)}
          </select>
        </label>
      </div>

      {error && (
        <div className="auth-error-banner">
          <span className="error-icon">⚠️</span>
          <span>{error}</span>
        </div>
      )}

      <div className="admin-table-container">
        <table className="admin-table stacked audit-table">
          <thead>
            <tr>
              <th>{t('Time')}</th>
              <th>{t('User')}</th>
              <th>{t('Computer')}</th>
              <th>{t('What happened')}</th>
              <th>{t('Address')}</th>
            </tr>
          </thead>
          <tbody>
            {events.map(e => (
              <tr key={e.id} className={auditIsWarning(e) ? 'audit-warning' : undefined}>
                <td className="cell-title audit-time">{new Date(e.at).toLocaleString()}</td>
                <td data-label={t('User')}>{e.username || (e.kind === 'chat_file' && e.detail?.from_host ? t('At the computer') : '—')}</td>
                <td data-label={t('Computer')}>{e.host_name || e.host_id || '—'}</td>
                <td data-label={t('What happened')}>{describeAudit(e)}</td>
                <td data-label={t('Address')} className="audit-ip">{e.ip || '—'}</td>
              </tr>
            ))}
            {!loading && events.length === 0 && !error && (
              <tr>
                <td colSpan={5} style={{ textAlign: 'center', padding: '3rem', color: 'var(--text-muted)' }}>
                  {t('Nothing in the log for this filter.')}
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>

      <div className="audit-more">
        {loading && <div className="inline-loader"></div>}
        {!loading && next !== null && (
          <button className="btn-secondary" onClick={() => load(filter, next)}>{t('Show older')}</button>
        )}
      </div>

      <form className="audit-retention" onSubmit={saveRetention}>
        <label>
          <span>{t('Keep the log for')}</span>
          <input
            type="number"
            className="admin-select"
            min={limits.min}
            max={limits.max}
            value={retentionInput}
            onChange={e => setRetentionInput(e.target.value)}
            aria-label={t('Days to keep the log')}
          />
          <span>{t('days')}</span>
        </label>
        <button type="submit" className="btn-secondary" disabled={savingRetention || retention === null || String(retention) === retentionInput}>
          {savingRetention ? <div className="inline-loader"></div> : t('Save')}
        </button>
        {retentionNote && <span className="audit-retention-note">{retentionNote}</span>}
        <small>{t('Older entries are removed automatically. Connections made directly to a computer on the local network, without this server, are not in this log.')}</small>
      </form>
    </div>
  );
}
