import { useEffect, useRef, useState, type ReactNode } from 'react';
import { t } from '../i18n';
import { SettingsLayout, type SettingsCategory } from './SettingsLayout';
import { useLunadesk, type Lunadesk } from '../lunadesk';
import { addressAfterPortChange, DEFAULT_LINKS, parseGateway, parseServerInfo, portsError, synologyPackageUrl, updateSteps, updating, webVersion, windowsInstallerUrl, type GatewayInfo, type ServerInfo } from '../serverInfo';

/** GET /api/server/info (server/src/server_info.rs). */
const useServerInfo = (token: string | null, apiBase: () => string) => {
  const [info, setInfo] = useState<ServerInfo | null>(null);
  const [error, setError] = useState('');
  const [loading, setLoading] = useState(!!token);
  const [asked, setAsked] = useState(0);
  useEffect(() => {
    if (!token) return;
    let live = true;
    fetch(`${apiBase()}/api/server/info`, { headers: { Authorization: `Bearer ${token}` } })
      .then(async (r) => {
        if (!live) return;
        if (r.status === 404) { setError(t('This server is from before this page: update it to see this.')); return; }
        if (!r.ok) { setError(t('Could not read the server information')); return; }
        setError('');
        setInfo(parseServerInfo(await r.json().catch(() => null)));
      })
      .catch(() => { if (live) setError(t('Cannot reach the server')); })
      .finally(() => { if (live) setLoading(false); });
    return () => { live = false; };
    // (apiBase is the same server for as long as the page is open.)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [token, asked]);
  const reload = () => { setLoading(true); setAsked(n => n + 1); };
  // POST /api/admin/server/update-check: GitHub is asked now; the answer is
  // the same as the info's.
  const [checking, setChecking] = useState(false);
  const checkUpdate = () => {
    if (!token) return;
    setChecking(true);
    fetch(`${apiBase()}/api/admin/server/update-check`, { method: 'POST', headers: { Authorization: `Bearer ${token}` } })
      .then(async (r) => {
        if (r.status === 404 || r.status === 405) { setError(t('This server is from before this page: update it to see this.')); return; }
        if (!r.ok) { setError(t('Could not read the server information')); return; }
        setError('');
        setInfo(parseServerInfo(await r.json().catch(() => null)));
      })
      .catch(() => setError(t('Cannot reach the server')))
      .finally(() => setChecking(false));
  };
  return { info, error, loading, reload, checking, checkUpdate, setInfo };
};

/** "Update now" (POST /api/admin/server/update, self_update.rs): the server
 *  installs a newer release itself, and the page follows it through the
 *  restart. */
function UpdateNow({ token, apiBase, info, onInfo }: { token: string; apiBase: () => string; info: ServerInfo; onInfo: (i: ServerInfo) => void }) {
  const self = info.selfUpdate;
  const latest = info.update?.available ? info.update.latest : undefined;
  const [starting, setStarting] = useState(false);
  const [error, setError] = useState('');
  // When the page was opened: an update of the last day is still told.
  const [opened] = useState(() => Date.now());
  const busy = updating(self);
  // While it runs: the info again every few seconds. The server restarts on
  // the way: a request that fails then is only waited out.
  useEffect(() => {
    if (!busy) return;
    const timer = window.setInterval(() => {
      fetch(`${apiBase()}/api/server/info`, { headers: { Authorization: `Bearer ${token}` } })
        .then(r => (r.ok ? r.json() : null))
        .then(body => { const next = body && parseServerInfo(body); if (next) onInfo(next); })
        .catch(() => { /* restarting */ });
    }, 3000);
    return () => window.clearInterval(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [busy, token]);
  const start = () => {
    if (!latest || !window.confirm(t('Update this server to Lunaris %1 now? It restarts: whoever is connected is cut off for a moment, and the computers come back by themselves.', latest))) return;
    setStarting(true);
    setError('');
    fetch(`${apiBase()}/api/admin/server/update`, {
      method: 'POST',
      headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
      body: JSON.stringify({ version: latest }),
    })
      .then(async (r) => {
        const body = await r.json().catch(() => null);
        if (r.status === 404 || r.status === 405) { setError(t('This server is from before updates from this page: update it once as below.')); return; }
        if (!r.ok) { setError(typeof body?.error === 'string' ? t(body.error) : t('The update could not be started')); return; }
        const next = parseServerInfo(body);
        if (next) onInfo(next);
      })
      .catch(() => setError(t('Cannot reach the server')))
      .finally(() => setStarting(false));
  };
  const state = self?.state;
  const recent = state && opened - state.at < 24 * 3600 * 1000;
  const phaseText: Record<string, string> = {
    requested: t('Waiting for the server\'s update service…'),
    checking: t('Downloading Lunaris %1 and checking its signature…', state?.version ?? ''),
    installing: t('Installing Lunaris %1: the server restarts…', state?.version ?? ''),
  };
  let body: ReactNode = null;
  if (busy && state) {
    body = (
      <div className="server-self-update busy" role="status">
        <span className="spin-dot" aria-hidden="true" />
        <span className="server-self-update-text">{phaseText[state.phase]}</span>
      </div>
    );
  } else if (state?.phase === 'done' && recent && state.version === info.version) {
    const stale = webVersion() && webVersion() !== info.version;
    body = (
      <div className="server-self-update done" role="status">
        <span className="server-self-update-text">{t('Updated to Lunaris %1.', state.version)}</span>
        {stale && <button type="button" className="btn-primary" onClick={() => window.location.reload()}>{t('Reload the page')}</button>}
        <span className="form-hint">{t('Next, the computers: Agent and updates in each computer\'s ⋯ menu updates its agent to this version.')}</span>
      </div>
    );
  } else if (latest && self?.supported) {
    body = (
      <div className="server-self-update">
        {state?.phase === 'failed' && recent && <div className="form-error">{t('The last update did not work: %1', state.error ? t(state.error) : '?')}</div>}
        <span className="server-self-update-text">{t('Lunaris %1 is ready to install. The server downloads it, checks its signature, installs it and restarts.', latest)}</span>
        <button type="button" className="btn-primary" onClick={start} disabled={starting}>{starting ? t('Starting…') : t('Update now')}</button>
      </div>
    );
  } else if (latest && self?.why) {
    body = <p className="form-hint server-info-hint">{t(self.why)}</p>;
  }
  return (
    <>
      {error && <div className="form-error">{error}</div>}
      {body}
    </>
  );
}

const Row = ({ label, children }: { label: string; children: ReactNode }) => (
  <div className="ssd-info-row">
    <dt>{label}</dt>
    <dd>{children}</dd>
  </div>
);

const Links = ({ info }: { info: ServerInfo | null }) => {
  const links = info?.links;
  if (!links) return null;
  return (
    <div className="server-info-links">
      <a href={links.website} target="_blank" rel="noreferrer noopener">{t('Website')}</a>
      <a href={links.releases} target="_blank" rel="noreferrer noopener">{t('Releases')}</a>
      <a href={links.issues} target="_blank" rel="noreferrer noopener">{t('Report a problem')}</a>
    </div>
  );
};

const checkedText = (seconds: number) => new Date(seconds * 1000).toLocaleString();

const gatewayStateText = (g: GatewayInfo): string => {
  switch (g.state) {
    case 'running': return t('Running');
    case 'starting': return t('Starting…');
    case 'disabled': return t('Off');
    case 'not_found': return t('lunaris-agent is not installed on this server');
    case 'unsupported': return t('The lunaris-agent on this server is too old: update it');
    case 'failing': return t('Not running (started again after a while)');
  }
};

/** The server gateway (server/src/gateway.rs): where it is, and its switch. */
function GatewaySection({ token, apiBase, initial }: { token: string; apiBase: () => string; initial: GatewayInfo }) {
  const [gateway, setGateway] = useState<GatewayInfo>(initial);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const toggle = async () => {
    setBusy(true);
    setError('');
    try {
      const r = await fetch(`${apiBase()}/api/admin/server/gateway`, {
        method: 'PUT',
        headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
        body: JSON.stringify({ enabled: !gateway.enabled }),
      });
      const body = await r.json().catch(() => null);
      if (!r.ok) { setError((body && typeof body.error === 'string') ? t(body.error) : t('Could not change it')); return; }
      const next = parseGateway(body);
      if (next) setGateway(next);
    } catch {
      setError(t('Cannot reach the server'));
    } finally {
      setBusy(false);
    }
  };
  const detail = gateway.state === 'disabled' || gateway.state === 'running' ? '' : gateway.error || '';
  return (
    <>
      <h3 className="ssd-section">{t('Server gateway')}</h3>
      <p className="form-hint server-info-hint">{t('A Lunaris agent this server runs itself, so RustDesk, Sunshine, RDP and VNC computers can be added and reached through the server without installing an agent anywhere else. It never shows this server\'s own screen: it only connects to the computers added through it.')}</p>
      <dl className="ssd-card ssd-info">
        <Row label={t('State')}>
          <span className={`server-gateway-state server-gateway-${gateway.state}`}>{gatewayStateText(gateway)}</span>
          {detail && <div className="server-gateway-error">{detail}</div>}
        </Row>
        {gateway.program && <Row label={t('Program')}><code className="server-info-path">{gateway.program}</code></Row>}
        <Row label={t('Switch')}>
          <button type="button" className="btn-secondary" onClick={toggle} disabled={busy || !!gateway.forced}>
            {gateway.enabled ? t('Turn off') : t('Turn on')}
          </button>
          {gateway.forced && <div className="form-hint">{t('Set by %1 in the server\'s settings.', `LUNARIS_GATEWAY=${gateway.forced}`)}</div>}
          {error && <div className="server-gateway-error">{error}</div>}
        </Row>
      </dl>
      {gateway.state === 'not_found' && (
        <p className="form-hint server-info-hint">{t('Install lunaris-agent on this machine (the lunaris-agent package, or Lunaris Agent on Windows): the server finds it beside its own program, in PATH or where the agent installs itself, and starts it. Docker: build the image with AGENT_APPIMAGE_URL (see the Dockerfile).')}</p>
      )}
      {gateway.state === 'running' && (
        <p className="form-hint server-info-hint">{t('Add a computer and choose the gateway to reach it through. Administrators see it; put it in a group to let that group use the computers added through it.')}</p>
      )}
    </>
  );
}

type PublicAccess = {
  mode: 'off' | 'quick' | 'token';
  has_token: boolean;
  phase: 'off' | 'not_found' | 'starting' | 'connected' | 'failing';
  url?: string | null;
  error?: string | null;
  program?: string | null;
};

const publicPhaseText = (p: PublicAccess): string => {
  switch (p.phase) {
    case 'connected': return t('Connected');
    case 'starting': return t('Starting…');
    case 'off': return t('Off');
    case 'not_found': return t('cloudflared is not installed on this server');
    case 'failing': return t('Not running (started again after a while)');
  }
};

/** The ports the server listens on, changed while it runs (server/src/ports.rs). */
function PortsSection({ token, apiBase, ports, onChanged }: {
  token: string;
  apiBase: () => string;
  ports: NonNullable<ServerInfo['ports']>;
  onChanged: () => void;
}) {
  const [http, setHttp] = useState(String(ports.http ?? ''));
  const [httpsOn, setHttpsOn] = useState(ports.https !== null);
  const [https, setHttps] = useState(String(ports.https ?? 8443));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');

  if (!ports.editable) {
    return (
      <>
        <h3 className="ssd-section">{t('Ports')}</h3>
        <dl className="ssd-card ssd-info">
          <Row label={t('HTTP port')}>{ports.http ?? '?'}</Row>
          <Row label={t('HTTPS port')}>{ports.https ?? t('Off')}</Row>
        </dl>
        <p className="form-hint server-info-hint">{t('Set where the server is started: SERVER_PORT and LUNARIS_HTTPS_PORT, or the ports the Docker container publishes.')}</p>
      </>
    );
  }

  const wantedHttp = Number(http);
  const wantedHttps = httpsOn ? Number(https) : null;
  const changed = wantedHttp !== ports.http || wantedHttps !== ports.https;
  const invalid = http.trim() === '' || (httpsOn && https.trim() === '') ? 'A port is a number from 1 to 65535' : portsError(wantedHttp, wantedHttps);

  const save = async () => {
    const question = t('Change the ports to %1 (HTTP) and %2 (HTTPS)? Computers and apps that connect to the old ports lose this server until they are given the new address.', wantedHttp, wantedHttps ?? t('Off'));
    if (!window.confirm(question)) return;
    setBusy(true);
    setError('');
    setNotice('');
    try {
      const r = await fetch(`${apiBase()}/api/admin/server/ports`, {
        method: 'PUT',
        headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
        body: JSON.stringify({ http: wantedHttp, https: wantedHttps }),
      });
      const body = await r.json().catch(() => null);
      if (!r.ok) {
        setError(r.status === 404 || r.status === 405 ? t('This server is from before this setting: update it.')
          : body && typeof body.port === 'number' ? t('Port %1 cannot be used on the server: another program has it, or the server may not use it.', body.port)
          : body && typeof body.error === 'string' ? t(body.error) : t('Could not change it'));
        return;
      }
      // The page was opened on a port that is gone: it goes where the server is now.
      const to = addressAfterPortChange(window.location, ports, { http: wantedHttp, https: wantedHttps });
      if (to) {
        setNotice(t('The server listens on the new ports. Opening %1: sign in again there.', to));
        window.setTimeout(() => window.location.assign(to), 2500);
      } else {
        setNotice(t('The server listens on the new ports.'));
        onChanged();
      }
    } catch {
      setError(t('Cannot reach the server'));
    } finally {
      setBusy(false);
    }
  };

  return (
    <>
      <h3 className="ssd-section">{t('Ports')}</h3>
      <p className="form-hint server-info-hint">{t('The ports this server listens on. Computers (agents) and apps that were given the old address keep asking for the old port: give them the new address after a change, and let the new port through any firewall or router that let the old one through.')}</p>
      <dl className="ssd-card ssd-info">
        <Row label={t('HTTP port')}>
          <input type="number" min={1} max={65535} value={http} onChange={e => setHttp(e.target.value)} disabled={busy} aria-label={t('HTTP port')} style={{ width: '7rem' }} />
        </Row>
        <Row label={t('HTTPS port')}>
          <span style={{ display: 'flex', gap: '0.75rem', alignItems: 'center', flexWrap: 'wrap' }}>
            <label style={{ display: 'flex', gap: '0.4rem', alignItems: 'center', cursor: 'pointer' }}>
              <input type="checkbox" checked={httpsOn} onChange={e => setHttpsOn(e.target.checked)} disabled={busy} />
              {t('On')}
            </label>
            {httpsOn && (
              <input type="number" min={1} max={65535} value={https} onChange={e => setHttps(e.target.value)} disabled={busy} aria-label={t('HTTPS port')} style={{ width: '7rem' }} />
            )}
          </span>
          {!httpsOn && <div className="form-hint">{t('Without HTTPS, browsers do not allow game controllers and the clipboard on this page, and agents connect unprotected.')}</div>}
        </Row>
        <Row label="">
          <button type="button" className="btn-secondary" onClick={save} disabled={busy || !changed || !!invalid}>{t('Save')}</button>
          {changed && invalid && <div className="server-gateway-error">{t(invalid)}</div>}
          {error && <div className="server-gateway-error" role="alert">{error}</div>}
          {notice && <div className="form-hint" role="status">{notice}</div>}
        </Row>
      </dl>
    </>
  );
}

const lunadeskPhaseText = (p: Lunadesk['phase']): string => {
  switch (p) {
    case 'connected': return t('Connected');
    case 'connecting': return t('Connecting…');
    case 'reconnecting': return t('Connecting again…');
    case 'revoked': return t('Lunadesk no longer accepts this server\'s key');
    case 'suspended': return t('Suspended by Lunadesk');
    case 'pending': return t('Waiting for approval');
    case 'expired': return t('The code expired');
    case 'denied': return t('The request was denied');
    case 'failed': return t('Could not link');
    case 'unlinked': return t('Not linked');
  }
};

/** A public address from Lunadesk: linking with a code, the tunnel's state,
 *  unlinking (server/src/lunadesk.rs). */
function LunadeskSection({ token, apiBase, onGuide }: { token: string; apiBase: () => string; onGuide?: () => void }) {
  const { state, busy, error, act: send, setRequireMfa: sendRequireMfa } = useLunadesk(token, apiBase, 3000);
  const [confirmUnlink, setConfirmUnlink] = useState(false);
  const [copied, setCopied] = useState(false);
  const [confirmMfaOff, setConfirmMfaOff] = useState(false);
  const act = async (what: 'link' | 'cancel' | 'unlink') => { if (await send(what)) setConfirmUnlink(false); };
  const setRequireMfa = async (on: boolean) => { if (await sendRequireMfa(on)) setConfirmMfaOff(false); };

  const copy = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    } catch { /* no clipboard on a plain-http page: the address can be selected */ }
  };

  if (!state) return null;
  const { phase } = state;
  const waiting = phase === 'unlinked' || phase === 'pending' || phase === 'connecting';
  const stateClass = phase === 'connected' ? 'running' : waiting ? 'disabled' : 'failing';
  const minutes = Math.max(1, Math.ceil((state.expires_in ?? 0) / 60));
  const canStart = phase === 'unlinked' || phase === 'expired' || phase === 'denied' || phase === 'failed' || phase === 'revoked';
  return (
    <>
      <h3 className="ssd-section">Lunadesk</h3>
      {onGuide && (
        <div className="remote-guide-row">
          <button type="button" className="btn-primary" onClick={onGuide}>{state.linked ? t('Show the address and the phone code') : t('Turn on remote access, step by step')}</button>
        </div>
      )}
      <p className="form-hint server-info-hint">{t('A public https:// address for this server from the Lunadesk service: nothing to install, no port to open on the router. The server connects out to Lunadesk and keeps that connection. Only the page and the signaling go through it: the picture goes directly between the computers. Turn on two-step sign-in for every account before the address is public.')}</p>
      <dl className="ssd-card ssd-info">
        <Row label={t('State')}>
          <span className={`server-gateway-state server-gateway-${stateClass}`}>{lunadeskPhaseText(phase)}</span>
          {phase === 'reconnecting' && <div className="form-hint">{t('The address does not answer until the server is connected again. Nothing to do: it keeps trying.')}</div>}
          {phase === 'suspended' && <div className="form-hint">{t('Lunadesk has turned this workspace off, or the account that owns it. The address does not answer until it is turned on again there; this server then connects by itself, with nothing to link again.')}</div>}
          {phase === 'revoked' && <div className="form-hint">{t('The key was rotated or the link was removed on Lunadesk, or another server was linked to the same workspace. Link this server again to bring the address back.')}</div>}
          {state.error && (phase === 'failed' || phase === 'reconnecting') && <div className="server-gateway-error">{t(state.error)}</div>}
        </Row>
        {state.linked && state.url && phase !== 'pending' && (
          <Row label={t('Public address')}>
            <a href={state.url} target="_blank" rel="noreferrer noopener"><code className="server-info-path">{state.url}</code></a>{' '}
            <button type="button" className="btn-secondary" onClick={() => void copy(state.url!)}>{copied ? t('Copied') : t('Copy')}</button>
          </Row>
        )}
        {state.require_mfa !== undefined && (
          <Row label={t('Two-step sign-in')}>
            <span className={`server-gateway-state server-gateway-${state.require_mfa ? 'running' : 'failing'}`}>
              {state.require_mfa ? t('Required at the public address') : t('Not required at the public address')}
            </span>
            <div className="form-hint">
              {state.require_mfa
                ? t('Accounts without two-step sign-in cannot sign in at the public address; they turn it on from this network first. Sign-ins on this network, agents and the desktop app are not affected.')
                : t('A password alone signs in at the public address. Anyone on the internet who guesses or steals a password gets in.')}
            </div>
            {state.require_mfa && !confirmMfaOff && (
              <button type="button" className="btn-secondary" onClick={() => setConfirmMfaOff(true)} disabled={busy}>{t('Do not require')}</button>
            )}
            {state.require_mfa && confirmMfaOff && (
              <div role="group" aria-label={t('Do not require')} style={{ marginTop: 8 }}>
                <div className="form-hint">{t('Not recommended: accounts with only a password become reachable from the internet. The change is written to the access log.')}</div>
                <button type="button" className="btn-danger" onClick={() => void setRequireMfa(false)} disabled={busy}>{t('Do not require')}</button>{' '}
                <button type="button" className="btn-secondary" onClick={() => setConfirmMfaOff(false)} disabled={busy}>{t('Keep it')}</button>
              </div>
            )}
            {!state.require_mfa && (
              <button type="button" className="btn-primary" onClick={() => void setRequireMfa(true)} disabled={busy}>{t('Require')}</button>
            )}
          </Row>
        )}
        {phase === 'pending' && state.code && state.verify_url && (
          <>
            <Row label={t('Code')}>
              <code className="server-info-path" style={{ fontSize: '1.4rem', fontWeight: 700, letterSpacing: '0.08em' }}>{state.code}</code>
              <div className="form-hint">{t('Valid for about %1 min.', String(minutes))}</div>
            </Row>
            <Row label={t('Approve')}>
              {state.qr && <img src={state.qr} alt={t('QR code of the approval page')} width={148} height={148} style={{ display: 'block', background: '#fff', borderRadius: 6, marginBottom: 8 }} />}
              <a href={state.verify_url} target="_blank" rel="noreferrer noopener">{t('Open the approval page')}</a>
              <div className="form-hint">{t('Sign in to Lunadesk there and approve only if the code shown matches this one. This page continues on its own.')}</div>
            </Row>
          </>
        )}
        {state.linked && phase === 'pending' && (
          <Row label="">
            <div className="form-hint">{t('This server stays on its current address until the new link is approved.')}</div>
          </Row>
        )}
        <Row label="">
          {phase === 'pending' ? (
            <button type="button" className="btn-secondary" onClick={() => void act('cancel')} disabled={busy}>{t('Cancel')}</button>
          ) : canStart ? (
            <button type="button" className="btn-primary" onClick={() => void act('link')} disabled={busy}>
              {phase === 'unlinked' ? t('Connect Lunadesk') : phase === 'revoked' ? t('Link again') : t('Get a new code')}
            </button>
          ) : null}
          {state.linked && phase !== 'pending' && !confirmUnlink && (
            <>{' '}<button type="button" className="btn-secondary" onClick={() => setConfirmUnlink(true)} disabled={busy}>{t('Unlink')}</button></>
          )}
          {confirmUnlink && (
            <div role="group" aria-label={t('Unlink')} style={{ marginTop: 8 }}>
              <div className="form-hint">{t('The public address turns off at once. Computers and people on this network are not affected. You can link again later and keep the same address.')}</div>
              <button type="button" className="btn-danger" onClick={() => void act('unlink')} disabled={busy}>{t('Unlink')}</button>{' '}
              <button type="button" className="btn-secondary" onClick={() => setConfirmUnlink(false)} disabled={busy}>{t('Keep it')}</button>
            </div>
          )}
          {error && <div className="server-gateway-error">{error}</div>}
        </Row>
      </dl>
    </>
  );
}

/** Access from the internet through a Cloudflare Tunnel (server/src/public_tunnel.rs), off by default. */
function PublicAccessSection({ token, apiBase }: { token: string; apiBase: () => string }) {
  const [state, setState] = useState<PublicAccess | null>(null);
  const [mode, setMode] = useState<PublicAccess['mode']>('off');
  const [tunnelToken, setTunnelToken] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  // The choice follows what is saved only at first: later reads (every few
  // seconds, for the state) leave what is being chosen alone.
  const loadedRef = useRef(false);

  const load = async () => {
    try {
      const r = await fetch(`${apiBase()}/api/admin/server/public-access`, { headers: { Authorization: `Bearer ${token}` } });
      if (r.ok) {
        const body = await r.json() as PublicAccess;
        setState(body);
        if (!loadedRef.current) {
          loadedRef.current = true;
          setMode(body.mode);
        }
      }
    } catch { /* an older server: the section stays empty */ }
  };
  useEffect(() => {
    const first = window.setTimeout(() => void load(), 0);
    // The address and the state come a few seconds after a start.
    const timer = window.setInterval(() => void load(), 4000);
    return () => { window.clearTimeout(first); window.clearInterval(timer); };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const save = async () => {
    setBusy(true);
    setError('');
    try {
      const r = await fetch(`${apiBase()}/api/admin/server/public-access`, {
        method: 'PUT',
        headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
        body: JSON.stringify({ mode, ...(tunnelToken.trim() ? { token: tunnelToken.trim() } : {}) }),
      });
      const body = await r.json().catch(() => null);
      if (!r.ok) { setError(body && typeof body.error === 'string' ? t(body.error) : t('Could not change it')); return; }
      setState(body as PublicAccess);
      setTunnelToken('');
    } catch {
      setError(t('Cannot reach the server'));
    } finally {
      setBusy(false);
    }
  };

  if (!state) return null;
  const changed = mode !== state.mode || tunnelToken.trim() !== '';
  return (
    <>
      <h3 className="ssd-section">Cloudflare Tunnel</h3>
      <p className="form-hint server-info-hint">{t('Off by default. A Cloudflare Tunnel brings this server\'s page to a public https:// address without opening a port on the router. Only the page and the signaling go through it: the picture goes directly between the computers, or through a TURN relay the viewer can reach (Admin → TURN/STUN servers). Prefer a VPN when everyone who connects can use one.')}</p>
      <dl className="ssd-card ssd-info">
        <Row label={t('State')}>
          <span className={`server-gateway-state server-gateway-${state.phase === 'connected' ? 'running' : state.phase === 'off' ? 'disabled' : 'failing'}`}>{publicPhaseText(state)}</span>
          {state.error && state.phase !== 'off' && <div className="server-gateway-error">{state.error}</div>}
        </Row>
        {state.url && state.phase !== 'off' && (
          <Row label={t('Public address')}>
            <a href={state.url} target="_blank" rel="noreferrer noopener"><code className="server-info-path">{state.url}</code></a>
          </Row>
        )}
        {state.program && <Row label={t('Program')}><code className="server-info-path">{state.program}</code></Row>}
        <Row label={t('Mode')}>
          <div role="radiogroup" aria-label={t('Mode')} style={{ display: 'flex', flexDirection: 'column', gap: '0.35rem' }}>
            {([
              ['off', t('Off')],
              ['quick', t('Quick tunnel (a random trycloudflare.com address, for a try)')],
              ['token', t('My Cloudflare tunnel (token)')],
            ] as const).map(([value, label]) => (
              <label key={value} style={{ display: 'flex', gap: '0.45rem', alignItems: 'center', cursor: 'pointer' }}>
                <input type="radio" name="public-access" checked={mode === value} onChange={() => setMode(value)} disabled={busy} />
                {label}
              </label>
            ))}
          </div>
        </Row>
        {mode === 'token' && (
          <Row label={t('Tunnel token')}>
            <input
              type="password"
              autoComplete="off"
              value={tunnelToken}
              onChange={e => setTunnelToken(e.target.value)}
              placeholder={state.has_token ? t('Saved; paste a new one to replace it') : t('Paste the token of the tunnel')}
              style={{ width: '100%' }}
            />
            <div className="form-hint">{t('Cloudflare dashboard → Zero Trust → Networks → Tunnels: create a tunnel, copy its token, and add a public hostname pointing to %1.', 'http://localhost:' + (window.location.port || '8090'))}</div>
          </Row>
        )}
        <Row label="">
          <button type="button" className="btn-secondary" onClick={save} disabled={busy || !changed}>{t('Save')}</button>
          {error && <div className="server-gateway-error">{error}</div>}
        </Row>
      </dl>
      {state.phase === 'not_found' && (
        <p className="form-hint server-info-hint">{t('Install cloudflared on this machine (developers.cloudflare.com → cloudflared downloads): the server looks for it in PATH and /usr/local/bin, or where LUNARIS_CLOUDFLARED names it.')}</p>
      )}
      {mode !== 'off' && (
        <p className="form-hint server-info-hint">{t('While it is on, anyone on the internet reaches the sign-in page: use strong passwords and two-step sign-in. Agents keep connecting the way they do now.')}</p>
      )}
    </>
  );
}

/** The administrators' "Server" page: version, update, ports, data folder, links. */
/** Backup and restore of the server's data (server/src/backup.rs). */
const BackupSection = ({ token, apiBase }: { token: string; apiBase: () => string }) => {
  const [busy, setBusy] = useState<'' | 'backup' | 'restore'>('');
  const [error, setError] = useState('');
  const [note, setNote] = useState('');
  const [chosen, setChosen] = useState<File | null>(null);
  const fileInput = useRef<HTMLInputElement>(null);
  const said = async (r: Response, fallback: string) => {
    const body = await r.json().catch(() => null);
    return r.status === 404 || r.status === 405 ? t('This server is from before backups: update it.') : t(typeof body?.error === 'string' && body.error ? body.error : fallback);
  };

  const download = async () => {
    setBusy('backup'); setError(''); setNote('');
    try {
      const r = await fetch(`${apiBase()}/api/admin/server/backup`, { headers: { Authorization: `Bearer ${token}` }, cache: 'no-store' });
      if (!r.ok) { setError(await said(r, 'The backup could not be made')); return; }
      const name = /filename="([^"]+)"/.exec(r.headers.get('Content-Disposition') ?? '')?.[1] ?? 'lunaris-backup.tar.gz';
      const url = URL.createObjectURL(await r.blob());
      const a = document.createElement('a');
      a.href = url; a.download = name;
      document.body.appendChild(a); a.click(); a.remove();
      window.setTimeout(() => URL.revokeObjectURL(url), 10_000);
      setNote(t('Saved as %1. It holds this server\'s keys and password hashes: keep it somewhere safe.', name));
    } catch {
      setError(t('Cannot reach the server'));
    } finally {
      setBusy('');
    }
  };

  const restore = async () => {
    if (!chosen) return;
    setBusy('restore'); setError(''); setNote('');
    try {
      const r = await fetch(`${apiBase()}/api/admin/server/restore`, {
        method: 'POST',
        headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/gzip' },
        body: chosen,
      });
      if (!r.ok) { setError(await said(r, 'The backup could not be restored')); setChosen(null); return; }
      const body = await r.json().catch(() => ({}));
      setChosen(null);
      if (body.restart === 'now') {
        setNote(t('The backup was checked and the server is restarting with it. Sign in again in a moment, with an account of the backup.'));
        // The sign-in of this page ends with the restore.
        window.setTimeout(() => window.location.reload(), 8000);
      } else {
        setNote(t('The backup was checked and is applied when the server starts next: restart the server now, then sign in with an account of the backup.'));
      }
    } catch {
      setError(t('Cannot reach the server'));
    } finally {
      setBusy('');
    }
  };

  return (
    <>
      <h3 className="ssd-section">{t('Backup and restore')}</h3>
      <div className="ssd-card server-backup">
        <div className="server-backup-row">
          <div>
            <strong>{t('Download a backup')}</strong>
            <p className="form-hint">{t('One file with the database and the keys, as they are now. The server keeps running.')}</p>
          </div>
          <button type="button" className="btn-secondary" onClick={download} disabled={!!busy}>{busy === 'backup' ? t('Making it…') : t('Download backup')}</button>
        </div>
        <div className="server-backup-row">
          <div>
            <strong>{t('Restore a backup')}</strong>
            <p className="form-hint">{t('Replaces accounts, computers and keys with those of the backup. What is here now is kept beside it in the data folder (*.before-import-*), nothing is deleted. As a service on Linux or in Docker the server then restarts by itself; elsewhere restart it yourself.')}</p>
          </div>
          <input ref={fileInput} type="file" accept=".gz,.tgz,application/gzip" hidden
            onChange={(e) => { setChosen(e.target.files?.[0] ?? null); setError(''); setNote(''); e.target.value = ''; }} />
          <button type="button" className="btn-secondary" onClick={() => fileInput.current?.click()} disabled={!!busy}>{t('Choose a backup…')}</button>
        </div>
        {error && <div className="add-host-error" role="alert">{error}</div>}
        {note && <p className="server-backup-note" role="status">{note}</p>}
      </div>
      {chosen && (
        <div className="host-confirm-overlay" onMouseDown={(e) => { if (e.target === e.currentTarget && !busy) setChosen(null); }}>
          <div className="host-confirm-card" role="alertdialog" aria-modal="true" aria-labelledby="restoreTitle">
            <div className="host-confirm-icon danger" aria-hidden="true">
              <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                <path d="M3 12a9 9 0 1 0 3-6.7L3 8" /><path d="M3 3v5h5" />
              </svg>
            </div>
            <div className="host-confirm-content">
              <h2 id="restoreTitle">{t('Restore this backup?')}</h2>
              <p><code className="server-info-path">{chosen.name}</code></p>
              <p>{t('Accounts, computers, groups and keys become those of the backup, and everyone is signed out. What is here now is kept in the data folder. As a service on Linux or in Docker the server then restarts by itself; elsewhere restart it yourself.')}</p>
            </div>
            <div className="host-confirm-actions">
              <button className="btn-secondary" disabled={!!busy} onClick={() => setChosen(null)}>{t('Cancel')}</button>
              <button className="btn-danger" disabled={!!busy} onClick={restore}>{busy === 'restore' ? t('Checking it…') : t('Restore')}</button>
            </div>
          </div>
        </div>
      )}
    </>
  );
};

/** "How to update": the steps for the way this server was installed. */
const HowToUpdate = ({ info }: { info: ServerInfo }) => {
  const [copied, setCopied] = useState<number | null>(null);
  if (!info.install) return null;
  const version = (info.update?.available && info.update.latest) || info.version;
  const steps = updateSteps(info.install.kind, info.install.arch, version);
  const copy = (i: number, command: string) => {
    navigator.clipboard?.writeText(command).then(() => {
      setCopied(i);
      window.setTimeout(() => setCopied(c => (c === i ? null : c)), 1500);
    }).catch(() => {});
  };
  return (
    <>
      <h3 className="ssd-section" id="server-update-howto">{t('How to update')}</h3>
      <div className="ssd-card server-update-howto">
        {steps.map((step, i) => (
          <div key={i} className="server-update-step">
            <p>
              {t(step.text, version)}
              {info.install!.kind === 'windows' && (
                <> <a href={windowsInstallerUrl(version)} target="_blank" rel="noreferrer noopener">lunaris-server-installer-windows.exe</a></>
              )}
              {info.install!.kind === 'synology' && (
                <> <a href={synologyPackageUrl(version)} target="_blank" rel="noreferrer noopener">{synologyPackageUrl(version).split('/').pop()}</a></>
              )}
            </p>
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
      </div>
    </>
  );
};

type ServerCategory = 'version' | 'network' | 'gateway' | 'storage' | 'about';

const SERVER_CATEGORIES: SettingsCategory<ServerCategory>[] = [
  { key: 'version', label: 'Version & updates', icon: <><path d="M12 3v12M7 10l5 5 5-5" /><path d="M5 21h14" /></> },
  { key: 'network', label: 'Network', icon: <><circle cx="12" cy="5" r="2" /><circle cx="5" cy="19" r="2" /><circle cx="19" cy="19" r="2" /><path d="M12 7v4M12 11l-6 6M12 11l6 6" /></> },
  { key: 'gateway', label: 'Server gateway', icon: <><rect x="3" y="4" width="18" height="7" rx="1.5" /><rect x="3" y="13" width="18" height="7" rx="1.5" /><path d="M7 7.5h.01M7 16.5h.01" /></> },
  { key: 'storage', label: 'Storage & backup', icon: <><ellipse cx="12" cy="5.5" rx="8" ry="2.5" /><path d="M4 5.5v13c0 1.4 3.6 2.5 8 2.5s8-1.1 8-2.5v-13M4 12c0 1.4 3.6 2.5 8 2.5s8-1.1 8-2.5" /></> },
  { key: 'about', label: 'About', icon: <><circle cx="12" cy="12" r="9" /><path d="M12 11v5M12 8h.01" /></> },
];

type RemoteCategory = 'lunadesk' | 'tunnel';

const REMOTE_CATEGORIES: SettingsCategory<RemoteCategory>[] = [
  { key: 'lunadesk', label: 'Lunadesk (recommended)', icon: <><circle cx="12" cy="12" r="9" /><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18" /></> },
  { key: 'tunnel', label: 'Your own Cloudflare Tunnel', icon: <><path d="M7 18a4 4 0 0 1-.6-7.95A6 6 0 0 1 18 9a4.5 4.5 0 0 1-.5 9H7Z" /></> },
];

/** The Remote access page of Administration: the ways this server is
 *  reached from outside its networks. */
export function AdminRemoteAccess({ token, apiBase, onGuide }: { token: string; apiBase: () => string; onGuide?: () => void }) {
  const [category, setCategory] = useState<RemoteCategory>('lunadesk');
  return (
    <div className="admin-page-container">
      <div className="section-header">
        <div>
          <h1 className="section-title">{t('Remote access')}</h1>
          <p className="section-subtitle">{t('Open Lunaris from outside the server\'s network: on a phone, at work, anywhere. Lunadesk is the simplest way; a Cloudflare Tunnel of your own is the other.')}</p>
        </div>
      </div>
      <SettingsLayout categories={REMOTE_CATEGORIES.map(c => ({ ...c, label: t(c.label) }))} active={category} onSelect={setCategory} label={t('Remote access')}>
        <div className="server-info">
          {category === 'lunadesk' && <LunadeskSection token={token} apiBase={apiBase} onGuide={onGuide} />}
          {category === 'tunnel' && <PublicAccessSection token={token} apiBase={apiBase} />}
        </div>
      </SettingsLayout>
    </div>
  );
}

export function AdminServerInfo({ token, apiBase, focusUpdate }: { token: string; apiBase: () => string; focusUpdate?: number }) {
  const { info, error, loading, reload, checking, checkUpdate, setInfo } = useServerInfo(token, apiBase);
  const update = info?.update;
  const [category, setCategory] = useState<ServerCategory>('version');
  // Opened from the banner's "How to update": that category, scrolled to
  // the steps once they are shown.
  const hasInfo = !!info;
  useEffect(() => {
    if (!focusUpdate || !hasInfo) return;
    const timer = window.setTimeout(() => {
      setCategory('version');
      window.setTimeout(() => (document.querySelector('.server-self-update') ?? document.getElementById('server-update-howto'))?.scrollIntoView({ behavior: 'smooth', block: 'start' }), 50);
    }, 0);
    return () => window.clearTimeout(timer);
  }, [focusUpdate, hasInfo]);
  const categories = SERVER_CATEGORIES
    .filter(c => c.key !== 'gateway' || !!info?.gateway)
    .map(c => ({ ...c, label: t(c.label) }));
  return (
    <div className="admin-page-container">
      <div className="section-header">
        <div>
          <h1 className="section-title">{t('Server')}</h1>
          <p className="section-subtitle">{t('This Lunaris server: its version, whether a newer one exists, and where it keeps its data.')}</p>
        </div>
        <button type="button" className="btn-secondary refresh-btn" onClick={() => reload()} disabled={loading}>{t('Refresh')}</button>
      </div>
      {error && <div className="error-card"><div className="error-desc">{error}</div></div>}
      {info && (
        <SettingsLayout categories={categories} active={category} onSelect={setCategory} label={t('Server')}>
          <div className="server-info">
            {category === 'version' && (
              <>
                <h3 className="ssd-section">{t('Version')}</h3>
                <dl className="ssd-card ssd-info">
                  <Row label={t('Server version')}>{info.version || '?'}</Row>
                  <Row label={t('Web page version')}>{webVersion() || '?'}</Row>
                  <Row label={t('Updates')}>
                    {!update || !update.checks ? t('Not checked by this server (LUNARIS_NO_UPDATE_CHECK is set)')
                      : update.available && update.latest ? (
                        <span className="server-update-available">
                          {t('Lunaris %1 is available', update.latest)}{' '}
                          {update.url && <a href={update.url} target="_blank" rel="noreferrer noopener">{t('What is new')}</a>}
                        </span>
                      )
                      : update.latest ? t('Up to date (latest: %1)', update.latest)
                      : update.error ? t('The last check failed: %1', update.error)
                      : t('Not checked yet (the first check is shortly after the server starts)')}
                  </Row>
                  {update?.checks ? (
                    <Row label={t('Last checked')}>
                      <span className="server-update-check">
                        {update.checkedAt ? checkedText(update.checkedAt) : '—'}
                        <button type="button" className="btn-secondary" onClick={checkUpdate} disabled={checking}>
                          {checking ? t('Checking…') : t('Check for updates')}
                        </button>
                      </span>
                    </Row>
                  ) : null}
                </dl>
                <UpdateNow token={token} apiBase={apiBase} info={info} onInfo={setInfo} />
                {!info.selfUpdate && <p className="form-hint server-info-hint">{t('The server never updates itself: update the package, the Docker image or the service the way it was installed.')}</p>}
                {!info.selfUpdate?.supported && <HowToUpdate info={info} />}
              </>
            )}

            {category === 'network' && (
              <>
                {/* Read again after a change: a new section with what the server said. */}
                {info.ports && <PortsSection key={JSON.stringify(info.ports)} token={token} apiBase={apiBase} ports={info.ports} onChanged={() => reload()} />}
              </>
            )}

            {/* Read again (Refresh): a new section with what the server said. */}
            {category === 'gateway' && info.gateway && (
              <GatewaySection key={JSON.stringify(info.gateway)} token={token} apiBase={apiBase} initial={info.gateway} />
            )}

            {category === 'storage' && (
              <>
                <h3 className="ssd-section">{t('Storage')}</h3>
                <dl className="ssd-card ssd-info">
                  <Row label={t('Data folder')}><code className="server-info-path">{info.dataDir || '?'}</code></Row>
                </dl>
                <p className="form-hint server-info-hint">{t('Everything is kept in this folder: a SQLite database (accounts, computers, groups, install tokens, settings) and the server\'s keys.')}</p>
                <BackupSection token={token} apiBase={apiBase} />
              </>
            )}

            {category === 'about' && (
              <>
                <h3 className="ssd-section">{t('Project')}</h3>
                <Links info={info} />
              </>
            )}
          </div>
        </SettingsLayout>
      )}
    </div>
  );
}

/** "About Lunaris" for everyone: the versions and the project's links. */
export function AboutDialog({ token, apiBase, onClose }: { token: string | null; apiBase: () => string; onClose: () => void }) {
  const { info } = useServerInfo(token, apiBase);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape') onClose(); };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [onClose]);
  return (
    <div className="host-confirm-overlay" onMouseDown={(e) => { if (e.target === e.currentTarget) onClose(); }}>
      <div className="host-confirm-card about-card" role="dialog" aria-modal="true" aria-labelledby="aboutTitle">
        <div className="host-confirm-icon" aria-hidden="true">
          <img src="/favicon.svg" alt="" width={26} height={26} />
        </div>
        <div className="host-confirm-content">
          <h2 id="aboutTitle">{t('About Lunaris')}</h2>
          <p>{t('Open-source remote desktop: Lunaris computers and RustDesk, Sunshine, RDP and VNC ones, from a browser or the desktop app.')}</p>
          <dl className="ssd-card ssd-info about-versions">
            <Row label={t('Web page version')}>{webVersion() || '?'}</Row>
            {token && <Row label={t('Server version')}>{info?.version || '…'}</Row>}
          </dl>
          <Links info={info ?? { version: '', links: DEFAULT_LINKS }} />
        </div>
        <div className="host-confirm-actions">
          <button type="button" className="btn-primary" autoFocus onClick={onClose}>{t('Close')}</button>
        </div>
      </div>
    </div>
  );
}

