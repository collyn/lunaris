// One-line agent installation: the commands an administrator pastes into a
// terminal, and the state of each install token. Pure functions only, so they
// can be tested with node --test (tests/installCommand.test.ts).

export type InstallOs = 'linux' | 'windows' | 'macos';

export interface InstallOptions {
  /** Computer name; empty or missing means the agent uses the hostname. */
  name?: string;
  /** Skip the certificate check when downloading (self-signed server).
   *  Only used when the server gave no pin (`pin`). */
  insecure?: boolean;
  /** Where and how to fetch the script, as the server said when it made
   *  the token (POST /api/admin/install-tokens `install`). */
  fetch?: InstallFetch | null;
}

/** The server's own HTTPS listener: the script is fetched from
 *  `scriptOrigin`, and the connection is accepted only with this
 *  certificate (it is often self-signed, so the usual check can't be used):
 *  curl's `--pinnedpubkey` (SHA-256 of the public key, base64) and the
 *  certificate's SHA-256 (hex) in PowerShell. Without pins (a reverse
 *  proxy), the certificate is checked as usual. */
export interface InstallFetch {
  scriptOrigin: string | null;
  spkiSha256: string | null;
  certSha256: string | null;
  /** The server's own HTTPS listener on its other networks (always with
   *  its pins): a command tries them after `scriptOrigin`, so one command
   *  works on every network the server is on. */
  others?: { origins: string[]; spkiSha256: string; certSha256: string } | null;
  /** Through Lunadesk, while the server is connected to it: the address
   *  (`lunadesk://host`) and the certificate an agent pins inside the tunnel. */
  lunadesk?: { address: string; certSha256: string } | null;
}

/** The host of an origin, for people: "https://10.0.0.5:8443" reads "10.0.0.5". */
export const hostOfOrigin = (origin: string): string => {
  try { return new URL(origin).hostname.replace(/^\[|\]$/g, ''); } catch { return origin; }
};

/** Whether only the server itself opens this address. */
export const isLoopbackOrigin = (origin: string): boolean => /^(localhost|127\.[0-9.]+|::1)$/i.test(hostOfOrigin(origin));

/** Whether only computers on the server's own networks reach this address. */
export const isNetworkOrigin = (origin: string): boolean => {
  const host = hostOfOrigin(origin);
  if (host.includes(':')) return /^(::1$|f[cd]|fe[89ab])/i.test(host);
  if (/^[0-9.]+$/.test(host)) return /^(127\.|10\.|192\.168\.|172\.(1[6-9]|2[0-9]|3[01])\.|169\.254\.|100\.(6[4-9]|[7-9][0-9]|1[01][0-9]|12[0-7])\.)/.test(host);
  return !host.includes('.') || /\.local$/i.test(host);
};

/**
 * The addresses the "Add computer" link can be made with, for a computer on
 * the server's network and for one anywhere else: `publicUrl` (remote access
 * on), the one the page was opened by, then the server's others, each host
 * once. As in the app (client-qml/src/computer_form.rs `choices`).
 */
export const addLinkOrigins = (origin: string, install: InstallFetch | null, publicUrl: string | null): { network: string[]; anywhere: string[] } => {
  const all: string[] = [];
  for (const one of [publicUrl ?? '', origin, install?.scriptOrigin ?? '', ...(install?.others?.origins ?? [])]) {
    if (one && !isLoopbackOrigin(one) && !all.some(o => hostOfOrigin(o) === hostOfOrigin(one))) all.push(one);
  }
  if (all.length === 0) all.push(origin);
  return { network: all.filter(isNetworkOrigin), anywhere: all.filter(o => !isNetworkOrigin(o)) };
};

const B64_SHA256 = /^[A-Za-z0-9+/]{43}=$/;
const HEX_SHA256 = /^[0-9a-fA-F]{64}$/;

/** The server's `install` answer, checked; null when it has none (an older
 *  server, or no way to fetch the script over HTTPS). */
export const parseInstallFetch = (raw: unknown): InstallFetch | null => {
  if (!raw || typeof raw !== 'object') return null;
  const r = raw as Record<string, unknown>;
  const origin = typeof r.script_origin === 'string' && /^https:\/\/[A-Za-z0-9.:[\]-]+$/.test(r.script_origin) ? r.script_origin : null;
  if (!origin) {
    // No HTTPS address for the script (the page is on plain HTTP behind a
    // proxy), but the server may still be reached through Lunadesk.
    const via = parseLunadesk(r.lunadesk);
    return via ? { scriptOrigin: null, spkiSha256: null, certSha256: null, lunadesk: via } : null;
  }
  const spki = typeof r.spki_sha256 === 'string' && B64_SHA256.test(r.spki_sha256) ? r.spki_sha256 : null;
  const cert = typeof r.cert_sha256 === 'string' && HEX_SHA256.test(r.cert_sha256) ? r.cert_sha256.toUpperCase() : null;
  // Both pins or none: a command for one OS must not go unpinned.
  const first = spki && cert ? { scriptOrigin: origin, spkiSha256: spki, certSha256: cert } : { scriptOrigin: origin, spkiSha256: null, certSha256: null };
  const others = parseOthers(r.others, origin);
  const lunadesk = parseLunadesk(r.lunadesk);
  return { ...first, ...(others ? { others } : {}), ...(lunadesk ? { lunadesk } : {}) };
};

const parseLunadesk = (raw: unknown): InstallFetch['lunadesk'] => {
  if (!raw || typeof raw !== 'object') return null;
  const r = raw as Record<string, unknown>;
  const address = typeof r.address === 'string' && /^lunadesk:\/\/[a-z0-9.-]+(:\d{1,5})?$/.test(r.address) ? r.address : null;
  const cert = typeof r.cert_sha256 === 'string' && HEX_SHA256.test(r.cert_sha256) ? r.cert_sha256.toUpperCase() : null;
  return address && cert ? { address, certSha256: cert } : null;
};

/** The server's addresses for an agent, with the one through Lunadesk: last
 *  (a direct address that answers is used first), and in place of the
 *  workspace's https address when the page was opened there, so that the
 *  agent's connection is encrypted to the server itself and not only to the
 *  service. */
export const withLunadesk = (servers: string[], fetch?: InstallFetch | null): string[] => {
  const via = fetch?.lunadesk;
  if (!via) return servers;
  const authority = via.address.slice('lunadesk://'.length);
  const direct = servers.filter((s) => s !== `https://${authority}` && s !== `http://${authority}`);
  return [...direct, via.address];
};

const parseOthers = (raw: unknown, first: string): InstallFetch['others'] => {
  if (!raw || typeof raw !== 'object') return null;
  const o = raw as Record<string, unknown>;
  const spki = typeof o.spki_sha256 === 'string' && B64_SHA256.test(o.spki_sha256) ? o.spki_sha256 : null;
  const cert = typeof o.cert_sha256 === 'string' && HEX_SHA256.test(o.cert_sha256) ? o.cert_sha256.toUpperCase() : null;
  if (!spki || !cert || !Array.isArray(o.origins)) return null;
  // Addresses only (no name could carry anything into the command), a handful at most.
  const origins = o.origins
    .filter((x): x is string => typeof x === 'string' && /^https:\/\/[0-9.]+:[0-9]+$/.test(x) && x !== first)
    .slice(0, 8);
  return origins.length ? { origins, spkiSha256: spki, certSha256: cert } : null;
};


/** Quotes a value for bash inside single quotes ('it'\''s'). */
export const bashQuote = (value: string): string =>
  `'${value.replace(/'/g, `'\\''`)}'`;

/** Quotes a value for PowerShell inside single quotes ('it''s'). PowerShell
 *  also treats the typographic single quotes as quote characters, so those
 *  are doubled as well. */
export const psQuote = (value: string): string =>
  `'${value.replace(/['‘’‚‛]/g, (q) => q + q)}'`;

/** A URL without characters any shell would treat specially is left bare
 *  (easier to read); anything else gets quoted. */
const urlWord = (url: string, quote: (v: string) => string): string =>
  /^[A-Za-z0-9_.:/%@+=,~-]+$/.test(url) ? url : quote(url);

/** The server origin without a trailing slash, e.g. "https://lunaris.example". */
export const normalizeOrigin = (origin: string): string => origin.trim().replace(/\/+$/, '');

export const installScriptUrl = (os: InstallOs, origin: string): string =>
  `${normalizeOrigin(origin)}/install/${os === 'linux' ? 'agent.sh' : os === 'macos' ? 'agent-macos.sh' : 'agent.ps1'}`;

/** Windows PowerShell: the class that accepts only the certificate whose
 *  SHA-256 (hex, as BitConverter writes it) it is given (see installCommand). */
export const WINDOWS_PIN_CLASS =
  "if (-not ('LunarisPin' -as [type])) { Add-Type 'public static class LunarisPin { static string pin; "
  + 'static bool Check(object s, System.Security.Cryptography.X509Certificates.X509Certificate c, '
  + 'System.Security.Cryptography.X509Certificates.X509Chain ch, System.Net.Security.SslPolicyErrors e) { '
  + 'using (var h = System.Security.Cryptography.SHA256.Create()) '
  + 'return System.BitConverter.ToString(h.ComputeHash(c.GetRawCertData())).Replace("-", "") == pin; } '
  + 'public static void Use(string sha256) { pin = sha256.ToUpperInvariant(); '
  + "System.Net.ServicePointManager.ServerCertificateValidationCallback = Check; } }' }; ";

const NO_ADDRESS = 'Cannot reach the Lunaris server on any of its addresses';

/** Fetches the install script and runs it: in a root shell on Linux (with
 *  `bashEnv` set for it), as the person on macOS (the agent runs in their
 *  session: no sudo), in PowerShell run as Administrator on Windows (after
 *  `psFirst`). `args` are the script's arguments (with their leading space).
 *  With other addresses of the server (`fetch.others`) the script is fetched
 *  from the first that answers. */
const runScript = (
  os: InstallOs,
  origin: string,
  fetch: InstallFetch | null | undefined,
  insecure: boolean,
  bashEnv: string,
  psFirst: string,
  args: string,
): string => {
  const f = fetch?.scriptOrigin ? fetch : null;
  const url = installScriptUrl(os, f?.scriptOrigin ?? origin);
  const pinned = !!(f?.spkiSha256 && f.certSha256);
  const others = f?.others?.origins.length ? f.others : null;
  if (os === 'linux' || os === 'macos') {
    // -k only skips the CA check: with --pinnedpubkey curl still refuses any
    // other key than this server's.
    const curl = (flags: string, spki: string | null, more = '') => spki
      ? `curl ${flags}k${more} --pinnedpubkey ${bashQuote(`sha256//${spki}`)}`
      : insecure ? `curl ${flags}k${more}` : `curl ${flags}${more}`;
    const run = `${os === 'linux' ? 'sudo ' : ''}${bashEnv}bash -s --${args}`;
    if (!others) return `${curl('-fsSL', pinned ? f!.spkiSha256 : null)} ${urlWord(url, bashQuote)} | ${run}`;
    // Each address gets a few seconds; one that is not on this network
    // fails without a word, and only when none answers the command says so.
    const wait = ' --connect-timeout 5';
    const tries = [
      `${curl('-fsL', pinned ? f!.spkiSha256 : null, wait)} ${urlWord(url, bashQuote)}`,
      ...others.origins.map((o) => `curl -fsLk${wait} --pinnedpubkey ${bashQuote(`sha256//${others.spkiSha256}`)} ${urlWord(installScriptUrl(os, o), bashQuote)}`),
    ];
    return `s=$(${tries.join(' || ')}); if [ -n "$s" ]; then printf '%s\\n' "$s" | ${run}; else echo ${bashQuote(NO_ADDRESS)} >&2; fi`;
  }
  // Windows PowerShell 5.1 (.NET Framework). Older Windows offers only SSL 3 /
  // TLS 1.0 unless told otherwise, and the server (like GitHub) takes TLS 1.2
  // or 1.3: TLS 1.2 is added first (the script does so too, for its own
  // downloads).
  const tls = '[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12; ';
  // irm accepts the server's certificate only when its SHA-256 is this one
  // (the script turns the check back to normal for its own downloads). The
  // check is compiled C#: .NET calls it on a thread without a PowerShell
  // runspace, where a script block fails ("There is no Runspace available")
  // and irm only says "An unexpected error occurred on a send". Compiled once
  // per PowerShell window (Add-Type cannot add the class twice). Without a
  // pin `insecure` changes nothing here (no switch to skip the check); the
  // page explains the options.
  const pinWith = (cert: string) => `${WINDOWS_PIN_CLASS}[LunarisPin]::Use(${psQuote(cert)}); `;
  if (!others) {
    const check = pinned ? pinWith(f!.certSha256!) : '';
    return `${psFirst}${tls}${check}& ([scriptblock]::Create((irm ${urlWord(url, psQuote)})))${args}`;
  }
  const each = (urls: string[]) => `foreach ($u in ${urls.map((u) => psQuote(u)).join(',')}) { try { $s = irm $u -TimeoutSec 8; break } catch { } }; `;
  const otherUrls = others.origins.map((o) => installScriptUrl(os, o));
  // The address the page was opened by first: with the usual check when it
  // has no pin (a reverse proxy), then the server's own listener, pinned.
  const fetchAll = pinned && f!.certSha256 === others.certSha256
    ? `${pinWith(others.certSha256)}${each([url, ...otherUrls])}`
    : `${pinned ? pinWith(f!.certSha256!) : ''}${each([url])}if (-not $s) { ${pinWith(others.certSha256)}${each(otherUrls)}}; `;
  return `${psFirst}${tls}$s = $null; ${fetchAll}if (-not $s) { throw ${psQuote(NO_ADDRESS)} }; & ([scriptblock]::Create($s))${args}`;
};

/** The command to paste into a terminal: a root shell on Linux, PowerShell
 *  run as Administrator on Windows. */
export const installCommand = (
  os: InstallOs,
  origin: string,
  token: string,
  opts: InstallOptions = {},
): string => {
  const name = (opts.name ?? '').trim();
  const args = !name ? '' : os === 'windows' ? ` -Name ${psQuote(name)}` : ` --name ${bashQuote(name)}`;
  return runScript(os, origin, opts.fetch, !!opts.insecure,
    `LUNARIS_INSTALL_TOKEN=${bashQuote(token)} `, `$env:LUNARIS_INSTALL_TOKEN=${psQuote(token)}; `, args);
};

/** The command that updates the agent installed on a computer to this
 *  server's version (no token: the agent keeps its key, settings and place). */
export const updateCommand = (
  os: InstallOs,
  origin: string,
  opts: Pick<InstallOptions, 'fetch' | 'insecure'> = {},
): string => runScript(os, origin, opts.fetch, !!opts.insecure, '', '', os === 'windows' ? ' -Update' : ' --update');

/** Where an agent that is already installed is joined from: a Linux
 *  desktop (the agent of the person's session), a Linux computer without one
 *  (the system service) or Windows (the service). */
export type EnrollKind = 'linux-desktop' | 'linux-headless' | 'windows' | 'macos';

/** The command that joins an agent already installed on a computer to this
 *  server (`lunaris-agent --enroll`, agent/src/lib.rs): nothing is
 *  downloaded or installed. The server's HTTPS address and, for its own
 *  self-signed certificate, the certificate's SHA-256 come from `fetch`;
 *  without it (a server without HTTPS) the page's own address is used. */
export const enrollCommand = (
  kind: EnrollKind,
  origin: string,
  token: string,
  opts: Pick<InstallOptions, 'name' | 'fetch'> = {},
): string => {
  const first = opts.fetch?.scriptOrigin ?? normalizeOrigin(origin);
  // The server's other addresses after the one the page was opened by: the
  // agent (0.9.6 and later) uses the first that answers, checked against
  // the certificate.
  const others = opts.fetch?.scriptOrigin ? opts.fetch.others : null;
  const server = others ? [first, ...others.origins].join(',') : first;
  const cert = opts.fetch?.certSha256 ?? others?.certSha256 ?? null;
  const name = (opts.name ?? '').trim();
  if (kind === 'windows') {
    const args = `--system --enroll --server ${psQuote(server)}${cert ? ` --server-cert-sha256 ${cert}` : ''}${name ? ` --name ${psQuote(name)}` : ''}`;
    // The service is restarted with the new config (as agent.ps1 does).
    return `$env:LUNARIS_INSTALL_TOKEN=${psQuote(token)}; $a = Join-Path $env:ProgramFiles 'Lunaris Agent\\lunaris-agent.exe'; & $a ${args}; if ($LASTEXITCODE -eq 0) { & $a --install-service }; Remove-Item Env:\\LUNARIS_INSTALL_TOKEN`;
  }
  const args = `--enroll --server ${bashQuote(server)}${cert ? ` --server-cert-sha256 ${cert}` : ''}${name ? ` --name ${bashQuote(name)}` : ''}`;
  if (kind === 'macos') {
    // Lunaris.app is in /Applications, or in ~/Applications when the person
    // may not write to /Applications (agent-macos.sh).
    return `a=/Applications/Lunaris.app/Contents/MacOS/lunaris-agent; [ -x "$a" ] || a="$HOME$a"; LUNARIS_INSTALL_TOKEN=${bashQuote(token)} "$a" ${args}`;
  }
  return kind === 'linux-headless'
    ? `sudo env LUNARIS_INSTALL_TOKEN=${bashQuote(token)} lunaris-agent --system ${args}`
    : `LUNARIS_INSTALL_TOKEN=${bashQuote(token)} lunaris-agent ${args}`;
};

/** The join code for an agent that is already installed (`lunaris-agent
 *  --join`, or "Join a server" in its tray icon): the server's addresses,
 *  the certificate of its own HTTPS listener and the install token in one
 *  text to paste. `LJ1.` and the base64url of `{s, c, t}` (agent/src/lib.rs
 *  JoinCode). A secret, like the token in it. */
export const joinCode = (origin: string, token: string, fetch?: InstallFetch | null): string => {
  const first = fetch?.scriptOrigin ?? normalizeOrigin(origin);
  const others = fetch?.scriptOrigin ? fetch.others : null;
  const cert = fetch?.certSha256 ?? others?.certSha256 ?? fetch?.lunadesk?.certSha256 ?? undefined;
  const json = JSON.stringify({ s: withLunadesk(others ? [first, ...others.origins] : [first], fetch), c: cert, t: token });
  // Addresses, hex and the token are ASCII: btoa takes them as they are.
  return `LJ1.${btoa(json).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '')}`;
};

// ---- Tokens ---------------------------------------------------------------

export interface InstallToken {
  id: string;
  label: string;
  created_at: string | number | null;
  expires_at: string | number | null;
  max_uses: number | null;
  uses: number;
  revoked: boolean;
  /** Its command can be shown again (tokens made since 0.8.4). */
  has_command?: boolean;
  /** The computers that joined with it. */
  computers?: { id: string; name: string; online: boolean }[];
}

export type TokenStatus = 'active' | 'expired' | 'used_up' | 'revoked';

/** Milliseconds since the epoch, or null. Accepts unix seconds (or ms),
 *  ISO 8601 strings, and SQLite's "YYYY-MM-DD HH:MM:SS" which is UTC. */
export const parseTimestamp = (value: unknown): number | null => {
  if (value === null || value === undefined || value === '') return null;
  if (typeof value === 'number') {
    if (!Number.isFinite(value)) return null;
    return value < 1e12 ? value * 1000 : value; // seconds vs milliseconds
  }
  if (typeof value !== 'string') return null;
  const s = value.trim();
  if (/^\d+(\.\d+)?$/.test(s)) return parseTimestamp(Number(s));
  // A date and time without a zone: the server stores UTC.
  const m = /^(\d{4}-\d{2}-\d{2})[ T](\d{2}:\d{2}(:\d{2}(\.\d+)?)?)$/.exec(s);
  const ms = Date.parse(m ? `${m[1]}T${m[2]}Z` : s);
  return Number.isNaN(ms) ? null : ms;
};

/** Revoked wins, then expired, then used up. */
export const tokenStatus = (tok: Pick<InstallToken, 'expires_at' | 'max_uses' | 'uses' | 'revoked'>, now: number = Date.now()): TokenStatus => {
  if (tok.revoked) return 'revoked';
  const exp = parseTimestamp(tok.expires_at);
  if (exp !== null && exp <= now) return 'expired';
  if (tok.max_uses !== null && tok.max_uses !== undefined && tok.uses >= tok.max_uses) return 'used_up';
  return 'active';
};

/** "Valid for" choices in the create form, in hours. */
export const VALIDITY_CHOICES: { hours: number; label: string }[] = [
  { hours: 1, label: '1 hour' },
  { hours: 24, label: '24 hours' },
  { hours: 24 * 7, label: '7 days' },
  { hours: 24 * 30, label: '30 days' },
];

/** The "max computers" field: empty means unlimited (null); otherwise a
 *  whole number of at least 1, or undefined when it is not valid. */
export const parseMaxUses = (text: string): number | null | undefined => {
  const s = text.trim();
  if (!s) return null;
  if (!/^\d+$/.test(s)) return undefined;
  const n = Number(s);
  return n >= 1 && Number.isSafeInteger(n) ? n : undefined;
};

/** A rough relative time: [amount, unit], unit one of minute/hour/day, and
 *  the sign tells past (<0) from future (>0). Under a minute gives 0. */
export const relativeParts = (target: number, now: number = Date.now()): { amount: number; unit: 'minute' | 'hour' | 'day'; future: boolean } => {
  const diff = target - now;
  const abs = Math.abs(diff);
  const min = 60_000, hour = 60 * min, day = 24 * hour;
  if (abs >= day) return { amount: Math.round(abs / day), unit: 'day', future: diff > 0 };
  if (abs >= hour) return { amount: Math.round(abs / hour), unit: 'hour', future: diff > 0 };
  return { amount: Math.round(abs / min), unit: 'minute', future: diff > 0 };
};
