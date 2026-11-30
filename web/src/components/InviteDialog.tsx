import { useEffect, useState } from 'react';
import { t } from '../i18n';
import { INVITE_DURATIONS, INVITE_MAX_PEOPLE, inviteLink, timeLeft, type Invite } from '../invite';

interface InviteDialogProps {
  hostId: string;
  hostName: string;
  token: string;
  apiBase: () => string;
  onClose: () => void;
}

const durationLabel = (minutes: number) =>
  minutes < 60 ? t('%1 minutes', minutes) : minutes === 60 ? t('1 hour') : t('%1 hours', minutes / 60);

const leftLabel = (expiresAt: number) => {
  const left = timeLeft(expiresAt, Date.now());
  if (!left) return t('ended');
  return left.h > 0 ? t('%1 h %2 min left', left.h, String(left.m).padStart(2, '0')) : t('%1 min left', Math.max(1, left.m));
};

/** Invite links of one computer (server/src/invites.rs): make one, copy
 *  it, see the running ones, revoke them. */
export function InviteDialog({ hostId, hostName, token, apiBase, onClose }: InviteDialogProps) {
  const auth = { Authorization: `Bearer ${token}` };
  const [minutes, setMinutes] = useState(60);
  const [uses, setUses] = useState(1);
  const [allowControl, setAllowControl] = useState(false);
  const [askFirst, setAskFirst] = useState(true);
  const [label, setLabel] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [link, setLink] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [invites, setInvites] = useState<Invite[]>([]);

  const url = (path: string) => `${apiBase()}${path}`;
  const load = async () => {
    try {
      const r = await fetch(url(`/api/hosts/${encodeURIComponent(hostId)}/invites`), { headers: auth });
      if (r.ok) setInvites(await r.json());
    } catch {
      // The list stays as it was.
    }
  };
  useEffect(() => { load(); }, [hostId]);

  const create = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    setCopied(false);
    try {
      const r = await fetch(url(`/api/hosts/${encodeURIComponent(hostId)}/invites`), {
        method: 'POST',
        headers: { ...auth, 'Content-Type': 'application/json' },
        body: JSON.stringify({ label, minutes, max_uses: uses, allow_control: allowControl, ask_first: askFirst }),
      });
      const data = await r.json().catch(() => ({}));
      if (!r.ok) {
        setError(t(typeof data.error === 'string' ? data.error : 'Could not make the link'));
        return;
      }
      // The link is shown once: only its hash is kept on the server.
      setLink(inviteLink(window.location.origin, data.path));
      load();
    } catch {
      setError(t('Could not make the link'));
    } finally {
      setBusy(false);
    }
  };

  const copy = async () => {
    if (!link) return;
    try {
      await navigator.clipboard.writeText(link);
      setCopied(true);
    } catch {
      setCopied(false);
    }
  };

  const revoke = async (id: string) => {
    try {
      await fetch(url(`/api/invites/${encodeURIComponent(id)}`), { method: 'DELETE', headers: auth });
    } finally {
      load();
    }
  };

  return (
    <div className="admin-modal-overlay" onClick={onClose}>
      <div className="admin-modal invite-dialog" role="dialog" aria-modal="true" aria-labelledby="inviteTitle" onClick={e => e.stopPropagation()}>
        <div className="admin-modal-header">
          <h3 id="inviteTitle">{t('Invite someone to %1', hostName)}</h3>
          <button onClick={onClose} className="btn-close-modal" aria-label={t('Close')}>
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5">
              <line x1="18" y1="6" x2="6" y2="18" />
              <line x1="6" y1="6" x2="18" y2="18" />
            </svg>
          </button>
        </div>
        <div className="admin-modal-body">
          <p className="invite-intro">
            {t('A link for someone without an account: they open it, say their name, and see this computer. It works only for the time and the number of people you choose, and you can revoke it.')}
          </p>
          {link ? (
            <div className="invite-link-box">
              <input readOnly value={link} onFocus={e => e.currentTarget.select()} aria-label={t('Invite link')} />
              <button type="button" className="btn-primary" onClick={copy}>{copied ? t('Copied') : t('Copy')}</button>
              <small>{t('Send it only to the person you invite: whoever has the link can use it. It is shown once.')}</small>
              <button type="button" className="btn-secondary" onClick={() => setLink(null)}>{t('Make another')}</button>
            </div>
          ) : (
            <form className="invite-form" onSubmit={create}>
              {error && (
                <div className="auth-error-banner">
                  <span className="error-icon">⚠️</span>
                  <span>{error}</span>
                </div>
              )}
              <label>
                <span>{t('For whom (optional)')}</span>
                <input className="admin-select" value={label} maxLength={64} onChange={e => setLabel(e.target.value)} placeholder={t('e.g. IT support')} />
              </label>
              <div className="invite-row">
                <label>
                  <span>{t('Works for')}</span>
                  <select className="admin-select" value={minutes} onChange={e => setMinutes(Number(e.target.value))}>
                    {INVITE_DURATIONS.map(m => <option key={m} value={m}>{durationLabel(m)}</option>)}
                  </select>
                </label>
                <label>
                  <span>{t('How many people')}</span>
                  <input
                    className="admin-select"
                    type="number"
                    min={1}
                    max={INVITE_MAX_PEOPLE}
                    value={uses}
                    onChange={e => setUses(Math.min(INVITE_MAX_PEOPLE, Math.max(1, Math.round(Number(e.target.value) || 1))))}
                  />
                </label>
              </div>
              <label className="invite-check">
                <input type="checkbox" checked={allowControl} onChange={e => setAllowControl(e.target.checked)} />
                <span>{t('They may control it (mouse and keyboard); otherwise they only watch')}</span>
              </label>
              <label className="invite-check">
                <input type="checkbox" checked={askFirst} onChange={e => setAskFirst(e.target.checked)} />
                <span>{t('The person at the computer accepts them first')}</span>
              </label>
              {!askFirst && <small className="invite-warn">{t('Without this, they get in even when nobody is at the computer.')}</small>}
              {uses > 1 && allowControl && (
                <small className="invite-hint">{t('They can all use it at once: each one\'s game controllers are their own players; mouse and keyboard are shared.')}</small>
              )}
              <div className="admin-modal-footer">
                <button type="button" className="btn-secondary" onClick={onClose}>{t('Cancel')}</button>
                <button type="submit" className="btn-primary" disabled={busy}>
                  {busy ? <div className="inline-loader"></div> : t('Make the link')}
                </button>
              </div>
            </form>
          )}

          {invites.length > 0 && (
            <div className="invite-list">
              <div className="invite-list-title">{t('Running links')}</div>
              {invites.map(inv => (
                <div key={inv.id} className="invite-item">
                  <div>
                    <div className="invite-item-name">{inv.label || t('Invite')}{inv.created_by ? ` · ${inv.created_by}` : ''}</div>
                    <div className="invite-item-sub">
                      {inv.allow_control ? t('may control') : t('watch only')}
                      {' · '}{t('%1 of %2 opened', inv.uses, inv.max_uses)}
                      {' · '}{leftLabel(inv.expires_at)}
                    </div>
                  </div>
                  <button type="button" className="btn-secondary" onClick={() => revoke(inv.id)}>{t('Revoke')}</button>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
