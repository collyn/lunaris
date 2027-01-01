import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { getLang, t } from '../i18n';
import {
  VALIDITY_CHOICES,
  addLinkOrigins,
  enrollCommand,
  hostOfOrigin,
  installCommand,
  isLoopbackOrigin,
  joinCode,
  installScriptUrl,
  parseMaxUses,
  parseTimestamp,
  psQuote,
  relativeParts,
  tokenStatus,
  type EnrollKind,
  type InstallOs,
  type InstallToken,
  type TokenStatus,
} from '../installCommand';
import { installTokensApi, type CreatedInstallToken } from '../installTokensApi';
import { OsIcon } from './OsIcon';
import { useLunadesk } from '../lunadesk';

interface AdminInstallAgentsProps {
  token: string;
  getBackendHost: () => string;
  getBackendProtocol: () => { http: string; ws: string };
  /** Shown inside "Add computer" (no page title of its own). */
  embedded?: boolean;
  /** The command joins an agent that is already installed
   *  (`lunaris-agent --enroll`) instead of installing one. */
  enroll?: boolean;
  /** What is shown: making a token and its command ("create", inside "Add
   *  computer"), or the list of tokens ("tokens", the Install tokens page). */
  view?: 'create' | 'tokens';
  /** In the "create" view: goes to the Install tokens page. */
  onManageTokens?: () => void;
  /** Opens the remote access guide (Lunadesk), for a link that works anywhere. */
  onRemoteAccess?: () => void;
}

/** Copies text; falls back to a hidden textarea where the Clipboard API is
 *  missing (plain http on a LAN address is not a secure context). */
const copyText = async (text: string): Promise<boolean> => {
  try {
    if (navigator.clipboard && window.isSecureContext) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch { /* fall through */ }
  try {
    const area = document.createElement('textarea');
    area.value = text;
    area.setAttribute('readonly', '');
    area.style.position = 'fixed';
    area.style.opacity = '0';
    document.body.appendChild(area);
    area.select();
    const ok = document.execCommand('copy');
    document.body.removeChild(area);
    return ok;
  } catch {
    return false;
  }
};

/** The label of the tokens "Add computer" makes by itself. */
export const AUTO_TOKEN_LABEL = 'Add computer';

const locale = () => (getLang() === 'vi' ? 'vi-VN' : undefined);

const absoluteTime = (ms: number | null) => (ms === null ? '' : new Date(ms).toLocaleString(locale()));

const relativeTime = (ms: number, now: number) => {
  const { amount, unit, future } = relativeParts(ms, now);
  if (amount === 0) return t('just now');
  const key = {
    minute: future ? 'in %1 min' : '%1 min ago',
    hour: future ? 'in %1 h' : '%1 h ago',
    day: future ? 'in %1 d' : '%1 d ago',
  }[unit];
  return t(key, amount);
};

/** "No computer yet · no limit", "2 computers · up to 5". */
const usesText = (tok: InstallToken): string => {
  const used = tok.uses === 0 ? t('No computer yet') : tok.uses === 1 ? t('1 computer') : t('%1 computers', tok.uses);
  const limit = tok.max_uses === null ? t('no limit') : t('up to %1', tok.max_uses);
  return `${used} · ${limit}`;
};

const STATUS_LABEL: Record<TokenStatus, string> = {
  active: 'Active',
  expired: 'Expired',
  used_up: 'Used up',
  revoked: 'Revoked',
};

const CopyIcon = () => (
  <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <rect x="9" y="9" width="13" height="13" rx="2" /><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1" />
  </svg>
);
const CheckIcon = () => (
  <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <polyline points="20 6 9 17 4 12" />
  </svg>
);

/** A copy button that shows "Copied" for a moment. */
export function CopyButton({ text, label, className }: { text: string; label: string; className?: string }) {
  const [state, setState] = useState<'idle' | 'copied' | 'failed'>('idle');
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const onClick = async () => {
    const ok = await copyText(text);
    setState(ok ? 'copied' : 'failed');
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setState('idle'), 2000);
  };
  return (
    <button type="button" className={`install-copy-btn ${state} ${className ?? ''}`} onClick={onClick} aria-label={label} title={label}>
      {state === 'copied' ? <CheckIcon /> : <CopyIcon />}
      <span aria-live="polite">{state === 'copied' ? t('Copied') : state === 'failed' ? t('Select and copy by hand') : t('Copy')}</span>
    </button>
  );
}

export function AdminInstallAgents({ token, getBackendHost, getBackendProtocol, embedded, enroll: enrollProp, view = 'create', onManageTokens, onRemoteAccess }: AdminInstallAgentsProps) {
  // On the Install tokens page a token's command is shown again, for
  // installing or for joining an agent that is there (chosen in the window).
  const [listEnroll, setListEnroll] = useState(false);
  const enroll = view === 'tokens' ? listEnroll : !!enrollProp;
  const [commandError, setCommandError] = useState<string | null>(null);
  // Computers that joined with a token deleted since; a token whose secret
  // was not kept, about to get a new one (asked first).
  const [orphans, setOrphans] = useState<NonNullable<InstallToken['computers']>>([]);
  const [pendingRenew, setPendingRenew] = useState<InstallToken | null>(null);
  // The token whose details are open (by id: the list may be read again).
  const [openId, setOpenId] = useState<string | null>(null);
  // In "Add computer": a new token, or one that is there already; and
  // whether the token shown was made just now (only that one is cancelled).
  const [source, setSource] = useState<'new' | 'existing'>('new');
  const [pickedId, setPickedId] = useState('');
  const [madeNow, setMadeNow] = useState(false);
  // Revoke or delete (asked first), and extend (with how long).
  const [pendingDelete, setPendingDelete] = useState<InstallToken | null>(null);
  // "Also remove the computers that joined with it" (off unless chosen).
  const [deleteComputers, setDeleteComputers] = useState(false);
  useEffect(() => { setDeleteComputers(false); }, [pendingDelete]);
  const [pendingExtend, setPendingExtend] = useState<InstallToken | null>(null);
  const [extendHours, setExtendHours] = useState<number>(24);
  const [acting, setActing] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const [enrollKind, setEnrollKind] = useState<EnrollKind>('windows');
  const origin = `${getBackendProtocol().http}//${getBackendHost()}`;
  const api = useMemo(() => installTokensApi(origin, token), [origin, token]);

  const [tokens, setTokens] = useState<InstallToken[]>([]);
  const [loading, setLoading] = useState(true);
  const [listError, setListError] = useState<string | null>(null);
  const [now, setNow] = useState(() => Date.now());

  // Create form
  const [label, setLabel] = useState('');
  const [validHours, setValidHours] = useState(24);
  const [maxUsesText, setMaxUsesText] = useState('');
  const [creating, setCreating] = useState(false);
  const [createError, setCreateError] = useState<string | null>(null);

  // The token just created: shown once, kept only in memory.
  const [created, setCreated] = useState<CreatedInstallToken | null>(null);
  // A new token's command is what comes next: brought into view (in the
  // "Add computer" dialog it is below the fold).
  const revealRef = useRef<HTMLElement>(null);
  useEffect(() => {
    if (created && view !== 'create') revealRef.current?.scrollIntoView({ behavior: 'smooth', block: 'start' });
  }, [created, view]);
  const [os, setOs] = useState<InstallOs>(() =>
    navigator.userAgent.includes('Windows') ? 'windows' : navigator.userAgent.includes('Mac OS') ? 'macos' : 'linux');
  const [computerName, setComputerName] = useState('');
  const [insecure, setInsecure] = useState(false);

  // Revoke
  const [pendingRevoke, setPendingRevoke] = useState<InstallToken | null>(null);
  const [revoking, setRevoking] = useState(false);
  const [revokeError, setRevokeError] = useState<string | null>(null);

  const load = useCallback(() => api.list().then(
    (list) => { setTokens(list.tokens); setOrphans(list.orphans); setListError(null); },
    (err) => { setListError(err instanceof Error ? t(err.message) : t('Connection error')); },
  ).finally(() => { setLoading(false); setNow(Date.now()); }), [api]);

  useEffect(() => {
    load();
  }, [load]);
  // A server on HTTPS with its own certificate says so: then the commands
  // start with the self-signed option on (the person can still turn it off).
  useEffect(() => {
    if (!origin.startsWith('https:')) return;
    let gone = false;
    fetch(`${origin}/api/server/ports`)
      .then((r) => (r.ok ? r.json() : null))
      .then((p) => { if (!gone && p && p.https_self_signed === true) setInsecure(true); })
      .catch(() => {});
    return () => { gone = true; };
  }, [origin]);
  // Keep "expires in ..." and the status fresh.
  useEffect(() => {
    const id = window.setInterval(() => setNow(Date.now()), 30_000);
    return () => window.clearInterval(id);
  }, []);

  const maxUses = parseMaxUses(maxUsesText);

  // "Add computer" asks nothing: a token is made for it (or the one it made
  // before and nobody used yet is taken again) and its command shown at
  // once. Another token, a label or a limit: under "More options".
  const quick = view === 'create';
  const autoStarted = useRef(false);
  const [autoError, setAutoError] = useState<string | null>(null);
  useEffect(() => {
    if (!quick || loading || listError || autoStarted.current || created) return;
    autoStarted.current = true;
    const reuse = tokens.find(x => x.label === AUTO_TOKEN_LABEL && x.uses === 0 && x.has_command && tokenStatus(x, Date.now()) === 'active');
    (reuse ? api.command(reuse.id) : api.create({ label: AUTO_TOKEN_LABEL, valid_hours: 24, max_uses: 1 })).then(
      (tok) => { setMadeNow(!reuse); setCreated(tok); if (!reuse) load(); },
      (err) => setAutoError(err instanceof Error ? t(err.message) : t('Connection error')),
    );
  }, [quick, loading, listError, created, tokens, api, load]);

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    setCreateError(null);
    if (maxUses === undefined) {
      setCreateError(t('Max computers must be a whole number of 1 or more, or empty for no limit'));
      return;
    }
    setCreating(true);
    try {
      const tok = await api.create({ label: label.trim().slice(0, 64), valid_hours: validHours, max_uses: maxUses });
      setMadeNow(true);
      setCreated(tok);
      setComputerName('');
      setLabel('');
      setMaxUsesText('');
      load();
    } catch (err) {
      setCreateError(err instanceof Error ? t(err.message) : t('Connection error'));
    } finally {
      setCreating(false);
    }
  };

  /** "Show command" of a token in the list. */
  const showCommand = async (tok: InstallToken, renew = false) => {
    setCommandError(null);
    try {
      setListEnroll(false);
      const shown = await api.command(tok.id, renew);
      setMadeNow(false);
      setCreated(shown);
      setPendingRenew(null);
      if (renew) load();
    } catch (err) {
      setPendingRenew(null);
      setCommandError(err instanceof Error ? t(err.message) : t('Connection error'));
    }
  };

  const handleDelete = async () => {
    if (!pendingDelete) return;
    setActing(true);
    setActionError(null);
    try {
      await api.forget(pendingDelete.id, deleteComputers && (pendingDelete.computers?.length ?? 0) > 0);
      if (created && created.id === pendingDelete.id) setCreated(null);
      setPendingDelete(null);
      load();
    } catch (err) {
      setActionError(err instanceof Error ? t(err.message) : t('Connection error'));
    } finally {
      setActing(false);
    }
  };

  const handleExtend = async () => {
    if (!pendingExtend) return;
    setActing(true);
    setActionError(null);
    try {
      await api.extend(pendingExtend.id, extendHours);
      setPendingExtend(null);
      load();
    } catch (err) {
      setActionError(err instanceof Error ? t(err.message) : t('Connection error'));
    } finally {
      setActing(false);
    }
  };

  const handleRevoke = async () => {
    if (!pendingRevoke) return;
    setRevoking(true);
    setRevokeError(null);
    try {
      await api.revoke(pendingRevoke.id);
      if (created && created.id === pendingRevoke.id) setCreated(null);
      setPendingRevoke(null);
      load();
    } catch (err) {
      setRevokeError(err instanceof Error ? t(err.message) : t('Connection error'));
    } finally {
      setRevoking(false);
    }
  };

  // The server's own HTTPS listener, pinned: no certificate option needed.
  const pinned = !!created?.install?.spkiSha256;
  const scriptOrigin = created?.install?.scriptOrigin ?? origin;
  const overHttps = scriptOrigin.startsWith('https:');
  const commandOptions = { name: computerName, insecure: !pinned && overHttps && os === 'linux' && insecure, fetch: created?.install ?? null };
  const command = !created ? ''
    : enroll ? enrollCommand(enrollKind, origin, created.token, { name: computerName, fetch: created.install })
    : installCommand(os, origin, created.token, commandOptions);
  const code = created ? joinCode(origin, created.token, created.install) : '';
  const localPsCommand = created
    ? `$env:LUNARIS_INSTALL_TOKEN=${psQuote(created.token)}; powershell -ExecutionPolicy Bypass -File .\\agent.ps1${computerName.trim() ? ` -Name ${psQuote(computerName.trim())}` : ''}`
    : '';

  // In "Add computer": the link (servers from 0.9.8), from an address other
  // computers can reach when this page was opened on the server itself.
  const linkMode = quick && !!created?.addCode;
  // With remote access on, the link goes through its address: it opens anywhere.
  const remote = useLunadesk(quick ? token : null, () => origin, 5000).state;
  const remoteUrl = remote?.linked && remote.phase === 'connected' && remote.url ? remote.url : null;
  // Private (the server's network) or Public (anywhere): only the person knows
  // where the computer to add is. Not picked: the public link when there is one.
  const linkWays = addLinkOrigins(origin, created?.install ?? null, remoteUrl);
  const [pickedPlace, setPickedPlace] = useState<'private' | 'public' | null>(null);
  const isPublic = pickedPlace ? pickedPlace === 'public' : linkWays.anywhere.length > 0;
  const linkOrigins = isPublic ? linkWays.anywhere : linkWays.network;
  const [pickedOrigin, setPickedOrigin] = useState('');
  const linkOrigin = (linkOrigins.includes(pickedOrigin) ? pickedOrigin : linkOrigins[0]) ?? '';
  const linkLoopback = isLoopbackOrigin(linkOrigin);
  const addLink = created?.addCode ? `${linkOrigin.replace(/\/+$/, '')}/a/${created.addCode}` : '';
  // How many computers the link adds: another choice makes a new link (the
  // one shown before goes when nobody used it).
  const [relinking, setRelinking] = useState(false);
  const changeLinkMax = async (max: number | null) => {
    if (!created || created.max_uses === max || relinking) return;
    setRelinking(true);
    setAutoError(null);
    const old = created;
    try {
      const tok = await api.create({ label: AUTO_TOKEN_LABEL, valid_hours: 24, max_uses: max });
      setMadeNow(true);
      setCreated(tok);
      const oldUses = tokens.find(x => x.id === old.id)?.uses ?? old.uses;
      if (old.label === AUTO_TOKEN_LABEL && oldUses === 0) await api.forget(old.id).catch(() => {});
      load();
    } catch (err) {
      setAutoError(err instanceof Error ? t(err.message) : t('Connection error'));
    } finally {
      setRelinking(false);
    }
  };
  // Who joined with it: looked at every few seconds while it is shown.
  const joinedHere = (created && tokens.find(x => x.id === created.id)?.computers) || [];
  useEffect(() => {
    if (!linkMode) return;
    const id = window.setInterval(() => { load(); }, 3000);
    return () => window.clearInterval(id);
  }, [linkMode, load]);

  // The command: in place while a token is made, in a window from the list.
  const revealShell = (node: React.ReactNode) => view === 'tokens' ? (
    <div className="host-confirm-overlay" onMouseDown={(e) => { if (e.target === e.currentTarget) setCreated(null); }}>
      <div className="install-command-window install-embedded" role="dialog" aria-modal="true" aria-labelledby="install-reveal-title">{node}</div>
    </div>
  ) : node;
  const revealSection = created ? (
        <section ref={revealRef} className="install-card install-reveal" aria-labelledby="install-reveal-title">
          <div className="install-reveal-head">
            <h2 className="install-card-title" id="install-reveal-title">
              {quick && created.label === AUTO_TOKEN_LABEL ? t('Run this on the computer to add')
                : view === 'tokens' || !madeNow
                ? (created.label ? t('Command of install token "%1"', created.label) : t('Command of the install token'))
                : (created.label ? t('Install token "%1" created', created.label) : t('Install token created'))}
            </h2>
            {!quick && <div className="install-reveal-buttons">
              <button type="button" className="btn-secondary install-done" onClick={() => setCreated(null)}>{view === 'tokens' ? t('Close') : t('Done')}</button>
            </div>}
          </div>
          {view === 'tokens' && (
            <div className="install-segmented install-extend-choices" role="radiogroup" aria-label={t('How to add it')}>
              <button type="button" role="radio" aria-checked={!listEnroll} className={!listEnroll ? 'active' : ''} onClick={() => setListEnroll(false)}>{t('Install the agent there')}</button>
              <button type="button" role="radio" aria-checked={listEnroll} className={listEnroll ? 'active' : ''} onClick={() => setListEnroll(true)}>{t('It has the agent: join it to this server')}</button>
            </div>
          )}

          {!quick && <div className="install-warning" role="note">
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
              <path d="M10.29 3.86 1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z" />
              <line x1="12" y1="9" x2="12" y2="13" /><line x1="12" y1="17" x2="12.01" y2="17" />
            </svg>
            <span>{t('Anyone who has this token can add computers to this server until it expires or is revoked. Its command can be shown again on the Install tokens page.')}</span>
          </div>}

          {!quick && <div className="install-join">
            <h4 className="install-join-title">{t('Join code')}</h4>
            <p className="install-hint">{t('For a computer that already has Lunaris (downloaded and installed by hand): open Lunaris there, choose "This computer", "Add to a server", "Use a join code", paste this code and press Connect. Nothing else is needed: the code holds this server\'s addresses, its certificate and the token.')}</p>
            <div className="install-command">
              <code>{code}</code>
              <CopyButton text={code} label={t('Copy code')} />
            </div>
            <p className="install-note">{t('Without a tray icon (no desktop): run lunaris-agent --join followed by the code (with --system for the system service, as root or administrator).')}</p>
            <h4 className="install-join-title">{t('Or with one command')}</h4>
          </div>}

          {enroll ? (
            <>
              <div className="install-os-tabs" role="tablist" aria-label={t('Operating system')}>
                {([['windows', 'Windows'], ['macos', 'macOS'], ['linux-desktop', 'Linux (desktop)'], ['linux-headless', 'Linux (no desktop)']] as [EnrollKind, string][]).map(([kind, name]) => (
                  <button key={kind} type="button" role="tab" aria-selected={enrollKind === kind} className={enrollKind === kind ? 'active' : ''} onClick={() => setEnrollKind(kind)}>
                    <OsIcon os={kind === 'windows' ? 'windows' : kind === 'macos' ? 'macos' : 'linux'} />{t(name)}
                  </button>
                ))}
              </div>
              <p className="install-hint">
                {enrollKind === 'windows'
                  ? t('Paste into PowerShell opened as Administrator on that computer:')
                  : enrollKind === 'linux-desktop' || enrollKind === 'macos'
                    ? t('Paste into a terminal on that computer, as the person who uses its desktop (no sudo):')
                    : t('Paste into a terminal on that computer (needs sudo):')}
              </p>
            </>
          ) : (
            <>
              <div className="install-os-tabs" role="tablist" aria-label={t('Operating system')}>
                {(['linux', 'windows', 'macos'] as InstallOs[]).map((o) => (
                  <button
                    key={o}
                    type="button"
                    role="tab"
                    aria-selected={os === o}
                    className={os === o ? 'active' : ''}
                    onClick={() => setOs(o)}
                  >
                    <OsIcon os={o} />{o === 'linux' ? 'Linux' : o === 'macos' ? 'macOS' : 'Windows'}
                  </button>
                ))}
              </div>

              <p className="install-hint">
                {os === 'linux'
                  ? t('Paste into a terminal on each computer (needs sudo):')
                  : os === 'macos'
                    ? t('Paste into Terminal on each Mac, as the person who uses it (no sudo):')
                    : t('Paste into PowerShell opened as Administrator on each computer:')}
              </p>
            </>
          )}
          <div className="install-command">
            <code>{command}</code>
            <CopyButton text={command} label={t('Copy command')} />
          </div>
          {quick && <p className="install-hint">{t('It installs the Lunaris agent, joins it to this server, and the computer shows up in the list by itself.')}</p>}

          <div className="install-options">
            {!quick && <div className="form-group">
              <label htmlFor="install-name">{t('Computer name (optional)')}</label>
              <input
                id="install-name"
                type="text"
                maxLength={64}
                value={computerName}
                onChange={(e) => setComputerName(e.target.value)}
                placeholder={t('Leave empty to use the hostname')}
              />
              <small className="install-small">{t('For installing many computers, leave this empty: each agent uses its own hostname.')}</small>
            </div>}
            {/* Only HTTPS has a certificate to skip; a pinned one needs no option. */}
            {!enroll && overHttps && !pinned && (
              <label className="admin-toggle-label install-toggle">
                <input type="checkbox" checked={insecure} onChange={(e) => setInsecure(e.target.checked)} />
                <span>{t('Self-signed certificate')}</span>
              </label>
            )}
          </div>

          {enroll && (
            <p className="install-note">
              {t('Nothing is downloaded or installed: the agent there is told this server\'s address and joins it with the token. An agent that was on another server leaves it.')}
              {created.install?.certSha256 ? ` ${t('It accepts only this server\'s certificate.')}` : ''}
            </p>
          )}
          {created.install?.others && (
            <p className="install-note">
              {t('This one command works on every network this server is on: it tries %1 and uses the first that answers.', [scriptOrigin, ...created.install.others.origins].map(o => o.replace(/^https:\/\//, '')).join(', '))}
              {enroll ? ` ${t('The agent there must be version 0.9.6 or later for that.')}` : ''}
            </p>
          )}
          {enroll && !overHttps && (
            <p className="install-note">{t('This server has no HTTPS: the agent connects unprotected. Turn HTTPS on (LUNARIS_HTTPS_PORT) for anything but a network you trust.')}</p>
          )}
          {!enroll && pinned && (
            <p className="install-note">{t('The command downloads the script over HTTPS from %1 and accepts only this server\'s certificate, even though it is self-signed.', scriptOrigin)}</p>
          )}
          {!enroll && !overHttps && (
            <div className="install-warning" role="note">
              <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <path d="M10.29 3.86 1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z" />
                <line x1="12" y1="9" x2="12" y2="13" /><line x1="12" y1="17" x2="12.01" y2="17" />
              </svg>
              <span>{t('This server has no HTTPS: the script is downloaded unprotected and runs as administrator, so anyone on the network could change it. Turn HTTPS on (LUNARIS_HTTPS_PORT) or use this only on a network you trust.')}</span>
            </div>
          )}
          {!enroll && !pinned && overHttps && insecure && os === 'linux' && (
            <p className="install-note">{t('Adds -k to curl so the script can be downloaded from a server whose certificate is not trusted. Use it only on a network you trust.')}</p>
          )}
          {!enroll && !pinned && overHttps && insecure && os === 'windows' && (
            <div className="install-note">
              <p>{t('PowerShell on Windows cannot skip the certificate check for this download. Give the server a trusted certificate (for example from Let\'s Encrypt), or add its certificate to "Trusted Root Certification Authorities" on each computer.')}</p>
              <p>{t('Or download %1 in a browser, then run this as Administrator in the folder where it was saved:', installScriptUrl('windows', scriptOrigin))}</p>
              <div className="install-command small">
                <code>{localPsCommand}</code>
                <CopyButton text={localPsCommand} label={t('Copy command')} />
              </div>
            </div>
          )}
          {quick && (
            <div className="install-join install-join-after">
              <h4 className="install-join-title">{t('Lunaris is there already?')}</h4>
              <p className="install-hint">{t('Open Lunaris there, choose "This computer", "Add to a server", "Use a join code", paste this code and press Connect:')}</p>
              <div className="install-command">
                <code>{code}</code>
                <CopyButton text={code} label={t('Copy code')} />
              </div>
              <p className="install-note">{t('Without a tray icon (no desktop): run lunaris-agent --join followed by the code (with --system for the system service, as root or administrator).')}</p>
            </div>
          )}
        </section>
  ) : null;

  return (
    <div className={embedded ? 'install-page install-embedded' : 'admin-page-container install-page'}>
      {!embedded && (
        <div className="section-header">
          <div>
            <h1 className="section-title">{t('Install tokens')}</h1>
            <p className="section-subtitle">{t('The tokens computers join this server with. A new one is made in "Add computer"; here they are extended, revoked and deleted.')}</p>
          </div>
        </div>
      )}

      {quick && !created && (
        autoError || listError ? (
          <div className="install-error" role="alert">{autoError || listError}</div>
        ) : (
          <div className="loading-card"><div className="tech-loader"></div><div>{t('Preparing the command…')}</div></div>
        )
      )}
      {linkMode && created && (
        <section className="install-card add-link-card" aria-labelledby="add-link-title">
          <h2 className="install-card-title" id="add-link-title">{t('Where is the computer to add?')}</h2>
          <div className="add-link-places" role="radiogroup" aria-labelledby="add-link-title">
            <button type="button" role="radio" aria-checked={!isPublic} className={isPublic ? '' : 'active'} onClick={() => setPickedPlace('private')}>
              <strong>{t('Private')}</strong><span>{t('Same network or VPN')}</span>
            </button>
            <button type="button" role="radio" aria-checked={isPublic} className={isPublic ? 'active' : ''} onClick={() => setPickedPlace('public')}>
              <strong>{t('Public')}</strong><span>{t('Over the Internet')}</span>
            </button>
          </div>
          <p className="install-hint">
            {isPublic
              ? t('Choose this when the computer to add is somewhere else. The link opens anywhere: send it only to the person there.')
              : t('Choose this when the computer to add is on the same network as the server: the same Wi-Fi, office or VPN.')}
          </p>
          {autoError && <div className="install-error" role="alert">{autoError}</div>}
          {linkOrigins.length === 0 ? (
            <div className="add-link-none">
              <p>{isPublic
                ? t('There is no public link yet: remote access is off on this server. Turn it on once, and the link shows up here.')
                : t('This server gave no address on its own network. Use the public link.')}</p>
              {isPublic && remote && onRemoteAccess && <button type="button" className="btn-primary" onClick={onRemoteAccess}>{t('Turn on remote access')}</button>}
            </div>
          ) : (
            <>
              <p className="add-link-do">{t('Open this link on the computer to add, or send it to the person there. Run the installer it gives, and the computer shows up here by itself.')}</p>
              <div className="install-command add-link">
                <code>{addLink}</code>
                <CopyButton key={addLink} text={addLink} label={t('Copy link')} />
              </div>
              {linkOrigins.length > 1 && (
                <label className="add-link-address">
                  <span>{isPublic ? t('Address of the server') : t("Address of the server on that computer's network")}</span>
                  <select className="themed-select" value={linkOrigin} onChange={(e) => setPickedOrigin(e.target.value)}>
                    {linkOrigins.map(o => <option key={o} value={o}>{hostOfOrigin(o)}</option>)}
                  </select>
                </label>
              )}
              <p className={`add-link-wait${joinedHere.length > 0 ? ' done' : ''}`} role="status">
                {joinedHere.length === 0
                  ? t('Waiting for the new computer…')
                  : created.max_uses !== null && created.max_uses > 1
                    ? t('Added %1 of %2: %3', joinedHere.length, created.max_uses, joinedHere.map(c => c.name).join(', '))
                    : t('Added: %1', joinedHere.map(c => c.name).join(', '))}
              </p>
              <p className="install-hint">
                {created.max_uses === 1 ? t('The link adds one computer and works for 24 hours.')
                  : created.max_uses === null ? t('The link adds any number of computers for 24 hours: send it only to people you trust.')
                  : t('The link adds up to %1 computers and works for 24 hours.', created.max_uses)}
              </p>
              {!isPublic && !linkLoopback && linkOrigin.startsWith('https:') && (created.install?.certSha256 || created.install?.others) && (
                <p className="install-hint">{t("The browser there may warn about the certificate: choose Advanced, then continue. The certificate is this server's own.")}</p>
              )}
              {linkLoopback && <p className="install-note">{t('This page was opened on the server itself: the link uses that address, which other computers cannot reach. Open this page by the server\'s network address for a link to send.')}</p>}
            </>
          )}
        </section>
      )}
      {created && !linkMode && revealShell(revealSection)}

      {quick && (
        <details className="install-more">
          <summary>{linkMode ? t('Other ways: several computers, install command, join code') : t('More options')}</summary>
          {linkMode && created && (
            <>
              <div className="add-link-count">
                <span id="add-link-count-label">{t('Computers this link can add')}</span>
                <div className="install-segmented" role="radiogroup" aria-labelledby="add-link-count-label">
                  {([1, 5, 10, null] as (number | null)[]).map((max) => (
                    <button key={String(max)} type="button" role="radio" aria-checked={created.max_uses === max}
                      className={created.max_uses === max ? 'active' : ''} disabled={relinking} onClick={() => changeLinkMax(max)}>
                      {max === null ? t('No limit') : String(max)}
                    </button>
                  ))}
                </div>
              </div>
              {revealSection}
            </>
          )}
          <div className="form-group">
            <label htmlFor="install-name">{t('Computer name (optional)')}</label>
            <input id="install-name" type="text" maxLength={64} value={computerName}
              onChange={(e) => setComputerName(e.target.value)} placeholder={t('Leave empty to use the hostname')} />
            <small className="install-small">{t('For installing many computers, leave this empty: each agent uses its own hostname.')}</small>
          </div>
          {created && created.label === AUTO_TOKEN_LABEL && (
            <p className="install-note">{t('The link, the command and the code hold an install token made for this: whoever has one of them can add computers to this server within 24 hours (as many as chosen). To stop that sooner, revoke it on the Install tokens page.')}</p>
          )}
          <h4 className="install-join-title">{t('Use another install token')}</h4>
      {(() => {
        const usable = tokens.filter(x => tokenStatus(x, now) === 'active');
        const picked = usable.find(x => x.id === pickedId) ?? usable[0];
        return (
          <>
            <div className="install-segmented install-source" role="radiogroup" aria-label={t('Install token')}>
              <button type="button" role="radio" aria-checked={source === 'new'} className={source === 'new' ? 'active' : ''} onClick={() => setSource('new')}>{t('New token')}</button>
              <button type="button" role="radio" aria-checked={source === 'existing'} className={source === 'existing' ? 'active' : ''}
                onClick={() => { setSource('existing'); setCommandError(null); }}>
                {t('A token there already')}{usable.length > 0 ? ` (${usable.length})` : ''}
              </button>
            </div>
            {source === 'existing' && (
              <div className="install-card install-form">
                <h2 className="install-card-title">{t('Use an install token there already')}</h2>
                {usable.length === 0 ? (
                  <p className="form-hint">{t('There is no install token that can be used now (they are all expired, used up or revoked). Create a new one.')}</p>
                ) : (
                  <div className="install-existing">
                    <select className="themed-select" value={picked?.id ?? ''} onChange={(e) => setPickedId(e.target.value)} aria-label={t('Install token')}>
                      {usable.map(x => {
                        const c = parseTimestamp(x.created_at);
                        const ex = parseTimestamp(x.expires_at);
                        return (
                          <option key={x.id} value={x.id}>
                            {`${x.label || t('(no label)')} · ${t('made %1', c === null ? '—' : relativeTime(c, now))} · ${t('expires %1', ex === null ? t('Never') : relativeTime(ex, now))} · ${usesText(x)}`}
                          </option>
                        );
                      })}
                    </select>
                    <button type="button" className="btn-primary" disabled={!picked}
                      onClick={() => picked && (picked.has_command ? showCommand(picked) : setPendingRenew(picked))}>
                      {t('Show its command')}
                    </button>
                  </div>
                )}
                {commandError && <div className="install-error" role="alert">{commandError}</div>}
              </div>
            )}
          </>
        );
      })()}
      {source === 'new' && (
      <form className="install-card install-form" onSubmit={handleCreate}>
        <h2 className="install-card-title">{t('New install token')}</h2>
        <div className="install-form-grid">
          <div className="form-group">
            <label htmlFor="install-label">{t('Label')}</label>
            <input
              id="install-label"
              type="text"
              maxLength={64}
              value={label}
              onChange={(e) => setLabel(e.target.value)}
              placeholder={t('e.g. Office PCs, 3rd floor')}
            />
          </div>
          <div className="form-group">
            <span className="install-field-label" id="install-valid-label">{t('Valid for')}</span>
            <div className="install-segmented" role="radiogroup" aria-labelledby="install-valid-label">
              {VALIDITY_CHOICES.map((c) => (
                <button
                  key={c.hours}
                  type="button"
                  role="radio"
                  aria-checked={validHours === c.hours}
                  className={validHours === c.hours ? 'active' : ''}
                  onClick={() => setValidHours(c.hours)}
                >
                  {t(c.label)}
                </button>
              ))}
            </div>
          </div>
          <div className="form-group">
            <label htmlFor="install-max">{t('Max computers')}</label>
            <input
              id="install-max"
              type="text"
              inputMode="numeric"
              value={maxUsesText}
              onChange={(e) => setMaxUsesText(e.target.value)}
              placeholder={t('Unlimited')}
              aria-invalid={maxUses === undefined}
            />
          </div>
          <div className="install-form-submit">
            <button type="submit" className="btn-primary" disabled={creating}>
              {creating ? <div className="inline-loader"></div> : t('Create')}
            </button>
          </div>
        </div>
        {createError && <div className="install-error" role="alert">{createError}</div>}
      </form>
      )}
      {view === 'create' && onManageTokens && (
        <p className="install-manage">
          {tokens.length > 0 ? t('%1 install token(s) exist.', tokens.length) : ''}{' '}
          <button type="button" className="link-btn" onClick={onManageTokens}>{t('Manage install tokens')}</button>
        </p>
      )}
        </details>
      )}

      {view === 'tokens' && commandError && <div className="install-error" role="alert">{commandError}</div>}
      {view !== 'tokens' ? null : loading ? (
        <div className="loading-card">
          <div className="tech-loader"></div>
          <div>{t('Loading...')}</div>
        </div>
      ) : listError ? (
        <div className="error-card">
          <div className="error-desc">{listError}</div>
          <button onClick={() => { setLoading(true); load(); }} className="btn-secondary">{t('Retry')}</button>
        </div>
      ) : (
        <div className="admin-table-container install-table-container">
          <table className="admin-table install-table">
            <thead>
              <tr>
                <th>{t('Label')}</th>
                <th>{t('Created')}</th>
                <th>{t('Expires')}</th>
                <th>{t('Computers')}</th>
                <th>{t('Status')}</th>
                <th><span className="sr-only">{t('Actions')}</span></th>
              </tr>
            </thead>
            <tbody>
              {tokens.map((tok) => {
                const status = tokenStatus(tok, now);
                const createdMs = parseTimestamp(tok.created_at);
                const expiresMs = parseTimestamp(tok.expires_at);
                return (
                  <tr key={tok.id} className={`install-row${status === 'active' ? '' : ' inactive'}`} tabIndex={0}
                    aria-label={t('Details of %1', tok.label || t('(no label)'))}
                    onClick={(e) => { if (!(e.target as HTMLElement).closest('button')) setOpenId(tok.id); }}
                    onKeyDown={(e) => { if ((e.key === 'Enter' || e.key === ' ') && e.target === e.currentTarget) { e.preventDefault(); setOpenId(tok.id); } }}>
                    <td data-label={t('Label')}>
                      <span className="install-token-label">{tok.label || <span className="install-muted">{t('(no label)')}</span>}</span>
                    </td>
                    <td data-label={t('Created')}>
                      <span className="install-time" title={absoluteTime(createdMs)}>
                        {createdMs === null ? '—' : relativeTime(createdMs, now)}
                      </span>
                    </td>
                    <td data-label={t('Expires')}>
                      <span className="install-time" title={absoluteTime(expiresMs)}>
                        {expiresMs === null ? t('Never') : relativeTime(expiresMs, now)}
                      </span>
                    </td>
                    <td data-label={t('Computers')}>
                      <span className="install-uses">{usesText(tok)}</span>
                    </td>
                    <td data-label={t('Status')}>
                      <span className={`install-status ${status}`}>{t(STATUS_LABEL[status])}</span>
                    </td>
                    <td className="install-actions">
                      <div className="install-action-row">
                        {status === 'active' && (
                          <button type="button" className="btn-primary install-action-btn"
                            title={t('Shows the command that adds a computer with this token')}
                            onClick={() => (tok.has_command ? showCommand(tok) : setPendingRenew(tok))}>
                            {t('Add computer')}
                          </button>
                        )}
                        {status !== 'revoked' && (
                          <button type="button" className="btn-secondary install-action-btn" onClick={() => { setActionError(null); setExtendHours(24); setPendingExtend(tok); }}>
                            {t('Extend')}
                          </button>
                        )}
                        {(status === 'active' || status === 'used_up') && (
                          <button type="button" className="install-revoke-btn" onClick={() => { setRevokeError(null); setPendingRevoke(tok); }}>
                            {t('Revoke')}
                          </button>
                        )}
                        <button type="button" className="install-revoke-btn" title={t('Delete')} aria-label={t('Delete')} onClick={() => { setActionError(null); setPendingDelete(tok); }}>
                          {t('Delete')}
                        </button>
                      </div>
                    </td>
                  </tr>
                );
              })}
              {tokens.length === 0 && (
                <tr className="install-empty">
                  <td colSpan={6}>{t('No install tokens yet. One is made in "Add computer".')}</td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      )}

      {view === 'tokens' && !loading && !listError && orphans.length > 0 && (
        <div className="install-orphans">
          <h2 className="install-card-title">{t('Joined with a token that was deleted')}</h2>
          <p className="form-hint">{t('These computers keep working: they sign in with their own key, not with the token.')}</p>
          <span className="install-computers">
            {orphans.map(c => (
              <span key={c.id} className={`install-computer${c.online ? ' online' : ''}`} title={`${c.online ? t('Online') : t('Offline')} · ${c.id}`}>
                <span className="install-computer-dot" aria-hidden="true" />{c.name}
              </span>
            ))}
          </span>
        </div>
      )}

      {(() => {
        const tok = openId ? tokens.find(x => x.id === openId) : undefined;
        if (!tok || view !== 'tokens') return null;
        const status = tokenStatus(tok, now);
        const createdMs = parseTimestamp(tok.created_at);
        const expiresMs = parseTimestamp(tok.expires_at);
        const computers = tok.computers ?? [];
        const close = () => setOpenId(null);
        return (
          <div className="host-confirm-overlay" onMouseDown={(e) => { if (e.target === e.currentTarget) close(); }}
            onKeyDown={(e) => { if (e.key === 'Escape') close(); }}>
            <div className="install-detail" role="dialog" aria-modal="true" aria-labelledby="installDetailTitle">
              <div className="install-detail-head">
                <div>
                  <h2 id="installDetailTitle">{tok.label || t('(no label)')}</h2>
                  <span className={`install-status ${status}`}>{t(STATUS_LABEL[status])}</span>
                </div>
                <button type="button" className="btn-secondary install-detail-close" autoFocus onClick={close}>{t('Close')}</button>
              </div>
              <dl className="install-detail-info">
                <div><dt>{t('Created')}</dt><dd>{createdMs === null ? '—' : `${absoluteTime(createdMs)} (${relativeTime(createdMs, now)})`}</dd></div>
                <div><dt>{t('Expires')}</dt><dd>{expiresMs === null ? t('Never') : `${absoluteTime(expiresMs)} (${relativeTime(expiresMs, now)})`}</dd></div>
                <div><dt>{t('Computers')}</dt><dd>{usesText(tok)}</dd></div>
              </dl>
              {(status === 'expired' || status === 'used_up') && (
                <p className="install-note">{status === 'expired'
                  ? t('It has expired: extend it to add computers with it again.')
                  : t('It is used up: delete it and create a new one.')}</p>
              )}
              <h3 className="install-detail-sub">{t('Computers that joined with it')}</h3>
              {computers.length === 0 ? (
                <p className="form-hint">{tok.uses > 0
                  ? t('The computers that joined with it were removed from this server since.')
                  : t('No computer has joined with it yet.')}</p>
              ) : (
                <ul className="install-detail-computers">
                  {computers.map(c => (
                    <li key={c.id} className={c.online ? 'online' : ''}>
                      <span className="install-computer-dot" aria-hidden="true" />
                      <span className="install-detail-name">{c.name}</span>
                      <span className="install-detail-state">{c.online ? t('Online') : t('Offline')}</span>
                      <code className="install-detail-id">{c.id}</code>
                    </li>
                  ))}
                </ul>
              )}
              <div className="install-detail-actions">
                {status === 'active' && (
                  <button type="button" className="btn-primary" onClick={() => { close(); if (tok.has_command) showCommand(tok); else setPendingRenew(tok); }}>{t('Add computer')}</button>
                )}
                {status !== 'revoked' && (
                  <button type="button" className="btn-secondary" onClick={() => { close(); setActionError(null); setExtendHours(24); setPendingExtend(tok); }}>{t('Extend')}</button>
                )}
                <span className="install-detail-danger">
                  {(status === 'active' || status === 'used_up') && (
                    <button type="button" className="install-revoke-btn" onClick={() => { close(); setRevokeError(null); setPendingRevoke(tok); }}>{t('Revoke')}</button>
                  )}
                  <button type="button" className="install-revoke-btn" onClick={() => { close(); setActionError(null); setPendingDelete(tok); }}>{t('Delete')}</button>
                </span>
              </div>
            </div>
          </div>
        );
      })()}

      {pendingRenew && (
        <div className="host-confirm-overlay" onMouseDown={(e) => { if (e.target === e.currentTarget) setPendingRenew(null); }}>
          <div className="host-confirm-card" role="alertdialog" aria-modal="true" aria-labelledby="renewInstallTitle">
            <div className="host-confirm-icon" aria-hidden="true">
              <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                <polyline points="4 17 10 11 4 5" /><line x1="12" y1="19" x2="20" y2="19" />
              </svg>
            </div>
            <div className="host-confirm-content">
              <h2 id="renewInstallTitle">{t('A new command for this token')}</h2>
              <p>{t('%1 was made before its command could be shown again. It gets a new command; its label, expiry and limit stay. A command copied earlier for it stops working.', pendingRenew.label ? `"${pendingRenew.label}"` : t('This token'))}</p>
            </div>
            <div className="host-confirm-actions">
              <button className="btn-secondary" onClick={() => setPendingRenew(null)}>{t('Cancel')}</button>
              <button className="btn-primary" onClick={() => showCommand(pendingRenew, true)}>{t('Make the command')}</button>
            </div>
          </div>
        </div>
      )}

      {pendingDelete && (
        <div className="host-confirm-overlay" onMouseDown={(e) => { if (e.target === e.currentTarget && !acting) setPendingDelete(null); }}>
          <div className="host-confirm-card" role="alertdialog" aria-modal="true" aria-labelledby="deleteInstallTitle">
            <div className="host-confirm-icon danger">
              <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <polyline points="3 6 5 6 21 6" /><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6" /><path d="M10 11v6" /><path d="M14 11v6" /><path d="M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2" />
              </svg>
            </div>
            <div className="host-confirm-content">
              <h2 id="deleteInstallTitle">{t('Delete install token')}</h2>
              <p>{deleteComputers
                ? t('%1 is removed from the list and nobody can join with it any more.', pendingDelete.label ? `"${pendingDelete.label}"` : t('This token'))
                : t('%1 is removed from the list and nobody can join with it any more. The computers that joined with it stay.', pendingDelete.label ? `"${pendingDelete.label}"` : t('This token'))}</p>
              {(pendingDelete.computers?.length ?? 0) > 0 && (
                <label className="install-delete-computers">
                  <input type="checkbox" checked={deleteComputers} onChange={(e) => setDeleteComputers(e.target.checked)} />
                  <span>
                    <strong>{t('Also remove the computers that joined with it (%1)', pendingDelete.computers!.length)}</strong>
                    <span className="install-delete-names">{pendingDelete.computers!.map(c => c.name).join(', ')}</span>
                    <span className="form-hint">{t('They are taken off this server and their agents can no longer sign in. To come back, each is joined again with a token.')}</span>
                  </span>
                </label>
              )}
              {actionError && <p className="install-error">{actionError}</p>}
            </div>
            <div className="host-confirm-actions">
              <button className="btn-secondary" disabled={acting} onClick={() => setPendingDelete(null)}>{t('Cancel')}</button>
              <button className="btn-danger" disabled={acting} onClick={handleDelete}>
                {acting ? t('Deleting...') : deleteComputers ? t('Delete token and computers') : t('Delete')}
              </button>
            </div>
          </div>
        </div>
      )}

      {pendingExtend && (
        <div className="host-confirm-overlay" onMouseDown={(e) => { if (e.target === e.currentTarget && !acting) setPendingExtend(null); }}>
          <div className="host-confirm-card" role="dialog" aria-modal="true" aria-labelledby="extendInstallTitle">
            <div className="host-confirm-icon">
              <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <circle cx="12" cy="12" r="9" /><polyline points="12 7 12 12 15.5 14" />
              </svg>
            </div>
            <div className="host-confirm-content">
              <h2 id="extendInstallTitle">{t('Extend install token')}</h2>
              <p>{t('%1 will be valid for this long from now (an expired token works again). Its command stays the same.', pendingExtend.label ? `"${pendingExtend.label}"` : t('This token'))}</p>
              <div className="install-segmented install-extend-choices" role="radiogroup" aria-label={t('Valid for')}>
                {VALIDITY_CHOICES.map((c) => (
                  <button key={c.hours} type="button" role="radio" aria-checked={extendHours === c.hours} className={extendHours === c.hours ? 'active' : ''} onClick={() => setExtendHours(c.hours)}>
                    {t(c.label)}
                  </button>
                ))}
              </div>
              {actionError && <p className="install-error">{actionError}</p>}
            </div>
            <div className="host-confirm-actions">
              <button className="btn-secondary" disabled={acting} onClick={() => setPendingExtend(null)}>{t('Cancel')}</button>
              <button className="btn-primary" disabled={acting} onClick={handleExtend}>{acting ? t('Saving…') : t('Extend')}</button>
            </div>
          </div>
        </div>
      )}

      {pendingRevoke && (
        <div className="host-confirm-overlay" onMouseDown={(e) => { if (e.target === e.currentTarget && !revoking) setPendingRevoke(null); }}>
          <div className="host-confirm-card" role="alertdialog" aria-modal="true" aria-labelledby="revokeInstallTitle">
            <div className="host-confirm-icon danger">
              <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <circle cx="12" cy="12" r="10" /><line x1="4.93" y1="4.93" x2="19.07" y2="19.07" />
              </svg>
            </div>
            <div className="host-confirm-content">
              <h2 id="revokeInstallTitle">{t('Revoke install token')}</h2>
              <p>
                {t('No more computers can be installed with %1.', pendingRevoke.label ? `"${pendingRevoke.label}"` : t('this token'))}
              </p>
              {revokeError && <p className="install-error">{revokeError}</p>}
            </div>
            <div className="host-confirm-actions">
              <button className="btn-secondary" disabled={revoking} onClick={() => setPendingRevoke(null)}>{t('Cancel')}</button>
              <button className="btn-danger" disabled={revoking} onClick={handleRevoke}>
                {revoking ? t('Revoking...') : t('Revoke')}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
