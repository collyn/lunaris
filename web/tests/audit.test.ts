// The access log page's words and queries (src/audit.ts).
// Run: npm run test:audit   (node --test, no packages needed)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { auditIsWarning, auditQuery, describeAudit, formatDuration, type AuditEvent } from '../src/audit.ts';

const ev = (kind: string, detail: Record<string, unknown> = {}): AuditEvent => ({ id: 1, at: 0, kind, detail });

test('a filter makes its query', () => {
  const now = 1_000_000_000_000;
  assert.equal(auditQuery({ kinds: '', hostId: '', userId: '', days: 0 }, null, now), 'limit=100');
  assert.equal(
    auditQuery({ kinds: 'sessions', hostId: 'h 1', userId: 'u1', days: 7 }, 42, now, 10),
    `kinds=sessions&host_id=h+1&user_id=u1&since=${now - 7 * 86_400_000}&before_id=42&limit=10`,
  );
});

test('lengths read well', () => {
  assert.equal(formatDuration(0), '0 s');
  assert.equal(formatDuration(45.4), '45 s');
  assert.equal(formatDuration(200), '3 min 20 s');
  assert.equal(formatDuration(3900), '1 h 05 min');
});

test('rows say what happened', () => {
  assert.equal(describeAudit(ev('login', { method: 'two_factor' })), 'Signed in (with two-factor code)');
  assert.equal(describeAudit(ev('session_end', { seconds: 200, reason: 'host_ended' })), 'Session ended after 3 min 20 s (ended by the computer)');
  assert.equal(describeAudit(ev('chat_file', { name: 'a.txt', size: 2048, from_host: true })), 'The computer sent a.txt (2.0 KB) in the chat');
  assert.equal(
    describeAudit(ev('user_changed', { target: 'bob', role: 'admin', active: false, new_password: true, groups: ['Office'] })),
    'Changed user bob: role: admin, disabled, new password, groups: Office',
  );
  assert.equal(describeAudit(ev('host_settings', { access_password: 'show', done: true })), 'Viewed the computer\'s access password');
  assert.equal(describeAudit(ev('host_settings', { changed: ['file_access'], done: false })), 'Changed the computer\'s settings: file_access (not done)');
  assert.equal(describeAudit(ev('server_settings', { audit_retention_days: { from: 180, to: 30 } })), 'Keeps the access log for 30 days (was 180)');
  assert.equal(describeAudit(ev('server_settings', { lunadesk_require_mfa: false })), 'Stopped requiring two-step sign-in at the Lunadesk address');
  assert.equal(describeAudit(ev('server_settings', { lunadesk_require_mfa: true })), 'Required two-step sign-in at the Lunadesk address');
  assert.equal(describeAudit(ev('login_failed', { reason: 'two_factor_required' })), 'Sign-in refused at the public address: no two-step sign-in');
  assert.equal(describeAudit(ev('host_wake', { relays: ['Den PC'] })), 'Sent a wake-up (also through Den PC)');
  assert.equal(describeAudit(ev('host_wake', { relays: [] })), 'Sent a wake-up');
  assert.equal(describeAudit(ev('host_restart', { what: 'computer', done: true })), 'Restarted the computer');
  assert.equal(describeAudit(ev('host_restart', { what: 'agent', done: false })), 'Restarted the agent (not done)');
  // Asked, but the agent did not answer in time (it may be restarting).
  assert.equal(describeAudit(ev('host_restart', { what: 'computer', answered: false })), 'Restarted the computer (no answer)');
  // A kind from a newer server is shown as it is.
  assert.equal(describeAudit(ev('something_new')), 'something_new');
  // A missing or odd detail does not throw.
  assert.equal(describeAudit({ id: 1, at: 0, kind: 'session_end', detail: null }), 'Session ended after 0 s ()');
});

test('what to look at stands out', () => {
  assert.equal(auditIsWarning(ev('login_failed')), true);
  assert.equal(auditIsWarning(ev('session_access', { status: 'denied' })), true);
  assert.equal(auditIsWarning(ev('session_access', { status: 'accepted' })), false);
  assert.equal(auditIsWarning(ev('login')), false);
});
