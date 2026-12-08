// The access log (server/src/audit.rs): what a row says, in words, and the
// query a filter makes. Pure (tests: tests/audit.test.ts).
import { t } from './i18n.ts';

export type AuditEvent = {
  id: number;
  /** Unix milliseconds. */
  at: number;
  kind: string;
  user_id?: string | null;
  username?: string | null;
  host_id?: string | null;
  host_name?: string | null;
  ip?: string | null;
  detail?: Record<string, unknown> | null;
};

export type AuditFilter = {
  /** "" (all), "sessions", "logins", "changes" or one kind. */
  kinds: string;
  hostId: string;
  userId: string;
  /** Days back from now; 0 = no limit. */
  days: number;
};

export const AUDIT_PAGE = 100;

/** The groups offered in the filter. */
export const AUDIT_GROUPS: { value: string; label: () => string }[] = [
  { value: '', label: () => t('Everything') },
  { value: 'sessions', label: () => t('Sessions and files') },
  { value: 'logins', label: () => t('Sign-ins') },
  { value: 'login_failed', label: () => t('Failed sign-ins') },
  { value: 'changes', label: () => t('Changes by administrators') },
];

/** The query string for a filter (and the page before `beforeId`). */
export const auditQuery = (f: AuditFilter, beforeId?: number | null, now = Date.now(), limit = AUDIT_PAGE): string => {
  const q = new URLSearchParams();
  if (f.kinds) q.set('kinds', f.kinds);
  if (f.hostId) q.set('host_id', f.hostId);
  if (f.userId) q.set('user_id', f.userId);
  if (f.days > 0) q.set('since', String(now - f.days * 86_400_000));
  if (beforeId) q.set('before_id', String(beforeId));
  q.set('limit', String(limit));
  return q.toString();
};

/** "1 h 05 min", "3 min 20 s", "45 s". */
export const formatDuration = (seconds: number): string => {
  const s = Math.max(0, Math.round(seconds));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const two = (n: number) => String(n).padStart(2, '0');
  if (h > 0) return t('%1 h %2 min', h, two(m));
  if (m > 0) return t('%1 min %2 s', m, two(s % 60));
  return t('%1 s', s);
};

const str = (v: unknown): string => (typeof v === 'string' ? v : typeof v === 'number' ? String(v) : '');

const formatSize = (n: number) => {
  if (n < 1024) return `${n} B`;
  const units = ['KB', 'MB', 'GB', 'TB'];
  let v = n / 1024;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) { v /= 1024; i++; }
  return `${v.toFixed(v < 10 ? 1 : 0)} ${units[i]}`;
};

const endReason = (why: string): string => {
  switch (why) {
    case 'closed': return t('closed by the viewer');
    case 'disconnected': return t('the viewer\'s connection was lost');
    case 'host_ended': return t('ended by the computer');
    case 'host_gone': return t('the computer went offline');
    case 'access_removed': return t('access was removed');
    case 'signed_out': return t('the user was signed out');
    case 'replaced': return t('another session took the computer');
    case 'switched': return t('another computer was opened');
    case 'unreachable': return t('the computer could not be reached');
    default: return why;
  }
};

/** What happened, in words (who and which computer are their own columns). */
export const describeAudit = (e: AuditEvent): string => {
  const d = e.detail ?? {};
  switch (e.kind) {
    case 'login': {
      const how = str(d.method);
      if (how === 'two_factor') return t('Signed in (with two-factor code)');
      if (how === 'recovery_code') return t('Signed in with a recovery code');
      return t('Signed in');
    }
    case 'login_failed':
      if (str(d.reason) === 'two_factor_required') return t('Sign-in refused at the public address: no two-step sign-in');
      return str(d.reason) === 'two_factor' ? t('Sign-in failed: wrong two-factor code') : t('Sign-in failed: wrong username or password');
    case 'link_opened': return t('Opened the computer in the desktop app');
    case 'session_start': return d.took_over === true ? t('Session started (took the computer over)') : t('Session started');
    case 'session_access': {
      const s = str(d.status);
      if (s === 'accepted') return t('Accepted at the computer');
      if (s === 'denied') return t('Denied at the computer');
      if (s === 'timeout') return t('Nobody answered at the computer');
      return s;
    }
    case 'session_end':
      return t('Session ended after %1 (%2)', formatDuration(Number(d.seconds) || 0), endReason(str(d.reason)));
    case 'files_start': return t('Opened file transfer');
    case 'files_end':
      return t('Closed file transfer after %1 (%2)', formatDuration(Number(d.seconds) || 0), endReason(str(d.reason)));
    case 'chat_file':
      return d.from_host === true
        ? t('The computer sent %1 (%2) in the chat', str(d.name), formatSize(Number(d.size) || 0))
        : t('Sent %1 (%2) in the chat', str(d.name), formatSize(Number(d.size) || 0));
    case 'user_created': return t('Created user %1 (%2)', str(d.target), str(d.role));
    case 'user_changed': {
      const parts: string[] = [];
      if (typeof d.role === 'string') parts.push(t('role: %1', d.role));
      if (typeof d.active === 'boolean') parts.push(d.active ? t('enabled') : t('disabled'));
      if (d.new_password === true) parts.push(t('new password'));
      if (Array.isArray(d.groups)) parts.push(t('groups: %1', d.groups.map(str).join(', ') || '—'));
      return parts.length ? t('Changed user %1: %2', str(d.target), parts.join(', ')) : t('Changed user %1', str(d.target));
    }
    case 'user_deleted': return t('Deleted user %1', str(d.target) || str(d.target_id));
    case 'signed_out_everywhere': return t('Signed out everywhere');
    case 'mfa_enabled': return t('Turned on two-factor sign-in');
    case 'mfa_disabled': return t('Turned off two-factor sign-in');
    case 'mfa_reset': return t('Reset two-factor sign-in of %1', str(d.target));
    case 'group_created': return t('Created group %1', str(d.group));
    case 'group_changed': return t('Changed group %1', str(d.group));
    case 'group_deleted': return t('Deleted group %1', str(d.group));
    case 'host_removed': return t('Removed the computer');
    case 'host_renamed': return t('Renamed the computer to %1', str(d.name));
    case 'host_key_reset': return t('Reset the computer\'s agent key');
    case 'host_update':
      return d.started === true ? t('Updated the agent to %1', str(d.version)) : t('Tried to update the agent to %1 (not done)', str(d.version));
    case 'host_settings': {
      if (typeof d.access_password === 'string') {
        const a = d.access_password;
        const what = a === 'show' ? t('Viewed the computer\'s access password') : t('Changed the computer\'s access password');
        return d.done === false ? t('%1 (not done)', what) : what;
      }
      const fields = Array.isArray(d.changed) ? d.changed.map(str).join(', ') : '';
      const what = t('Changed the computer\'s settings: %1', fields || '—');
      return d.done === false ? t('%1 (not done)', what) : what;
    }
    case 'host_wake': {
      const relays = Array.isArray(d.relays) ? d.relays.map(str).filter(Boolean) : [];
      return relays.length ? t('Sent a wake-up (also through %1)', relays.join(', ')) : t('Sent a wake-up');
    }
    case 'host_restart': {
      const what = d.what === 'agent' ? t('Restarted the agent') : t('Restarted the computer');
      // The agent restarts before it answers: without an answer it is unknown.
      if (d.answered === false) return t('%1 (no answer)', what);
      return d.done === false ? t('%1 (not done)', what) : what;
    }
    case 'invite_created': {
      const who = str(d.label);
      const what = d.allow_control === true ? t('may control') : t('watch only');
      return who ? t('Made an invite link for %1 (%2)', who, what) : t('Made an invite link (%1)', what);
    }
    case 'invite_used': return t('Opened an invite link');
    case 'invite_revoked': return t('Revoked an invite link');
    case 'install_token_created': return t('Created install token %1', str(d.label) || str(d.token_id));
    case 'install_token_revoked': return t('Revoked an install token');
    case 'backup_downloaded': return t('Downloaded a backup of the server');
    case 'server_settings': {
      if (d.gateway !== undefined) return t('Turned the server gateway %1', str(d.gateway));
      if (d.lunadesk_require_mfa !== undefined) {
        return d.lunadesk_require_mfa === true ? t('Required two-step sign-in at the Lunadesk address') : t('Stopped requiring two-step sign-in at the Lunadesk address');
      }
      if (d.turn_server_added !== undefined) return t('Added TURN server %1', str(d.turn_server_added));
      if (d.turn_server_removed !== undefined) return t('Removed a TURN server');
      const r = d.audit_retention_days as Record<string, unknown> | undefined;
      if (r) return t('Keeps the access log for %1 days (was %2)', str(r.to), str(r.from));
      return t('Changed the server\'s settings');
    }
    default: return e.kind;
  }
};

/** Whether a row is a warning to look at (shown in another colour). */
export const auditIsWarning = (e: AuditEvent): boolean =>
  e.kind === 'login_failed'
  || (e.kind === 'session_access' && e.detail?.status === 'denied')
  || e.kind === 'mfa_disabled' || e.kind === 'mfa_reset' || e.kind === 'host_key_reset';
