// The STUN/TURN servers of the admin page (components/AdminTurnServers.tsx;
// the server keeps them in server/src/ice_servers.rs). Pure (tests:
// tests/iceServers.test.ts).

export interface IceServerEntry {
  id: string;
  urls: string;
  username?: string | null;
  has_credential?: boolean;
  created_at?: string | null;
  enabled: boolean;
  /** "google" / "cloudflare": a public STUN service, only on or off. */
  preset?: string | null;
}

export type IceKind = 'turn' | 'stun';

/** TURN when any address relays, else STUN. */
export const iceKind = (urls: string): IceKind =>
  urls.split(',').some((u) => /^turns?:/i.test(u.trim())) ? 'turn' : 'stun';

/** The addresses of an entry, one per item. */
export const iceUrls = (urls: string): string[] =>
  urls.split(',').map((u) => u.trim()).filter((u) => u.length > 0);

/** Why the addresses cannot be saved (an English message for t()), or null. */
export const iceUrlsProblem = (urls: string): string | null => {
  const list = iceUrls(urls);
  if (list.length === 0) return 'Server URL is required';
  for (const u of list) {
    if (!/^(stuns?|turns?):\S+$/i.test(u)) {
      return /\s/.test(u)
        ? 'An address cannot contain spaces'
        : 'The address must start with stun:, turn: or turns: (e.g. turn:turn.example.com:3478)';
    }
  }
  return null;
};

/** Whether peers get any way to learn their public address: a STUN or a
 *  TURN entry that is on (or the server's own relay). */
export const hasAddressDiscovery = (entries: IceServerEntry[], builtinRelay: boolean): boolean =>
  builtinRelay || entries.some((e) => e.enabled);

/** Presets first (Cloudflare, the default, then Google), then the administrator's, newest first. */
export const sortEntries = (entries: IceServerEntry[]): IceServerEntry[] => {
  const presetRank = (p?: string | null) => (p === 'cloudflare' ? 0 : p === 'google' ? 1 : 2);
  return [...entries].sort((a, b) => {
    const r = presetRank(a.preset) - presetRank(b.preset);
    if (r !== 0) return r;
    return (b.created_at ?? '').localeCompare(a.created_at ?? '');
  });
};

/** Which way the picture may travel (Stream settings → Network, and the
 *  session menu), a setting of this browser:
 *  - auto: the best path WebRTC finds (LAN or Tailscale first, then the
 *    internet, then a relay);
 *  - lan: only addresses of the LAN or Tailscale; no STUN/TURN (nothing
 *    goes through the internet; from elsewhere it does not connect);
 *  - direct: straight between the two computers (LAN, Tailscale or the
 *    internet through STUN), never through a relay;
 *  - relay: only through a TURN relay (also a test that one works). */
export type ConnectionPath = 'auto' | 'lan' | 'direct' | 'relay';

export const CONNECTION_PATHS: { value: ConnectionPath; label: string; hint: string }[] = [
  { value: 'auto', label: 'Automatic', hint: 'The best path: LAN or Tailscale first, then the internet, then a relay.' },
  { value: 'lan', label: 'LAN / Tailscale only', hint: 'Only on the same network or over Tailscale; never through the internet. From elsewhere it does not connect.' },
  { value: 'direct', label: 'Direct only', hint: 'Straight between the two computers (LAN, Tailscale or the internet), never through a relay.' },
  { value: 'relay', label: 'Relay only', hint: 'Always through a TURN relay: when a direct path is blocked, or to test a relay.' },
];

export const CONNECTION_PATH_KEY = 'lunaris_connection_path';
/** Kept from the first test switch ("relay only"): read as path "relay". */
const FORCE_RELAY_KEY = 'lunaris_force_relay';

export const parseConnectionPath = (v: string | null | undefined): ConnectionPath | null =>
  v === 'auto' || v === 'lan' || v === 'direct' || v === 'relay' ? v : null;

export const readConnectionPath = (): ConnectionPath => {
  try {
    return parseConnectionPath(localStorage.getItem(CONNECTION_PATH_KEY))
      ?? (localStorage.getItem(FORCE_RELAY_KEY) === 'true' ? 'relay' : 'auto');
  } catch {
    return 'auto';
  }
};

export const saveConnectionPath = (path: ConnectionPath) => {
  try {
    localStorage.setItem(CONNECTION_PATH_KEY, path);
    localStorage.removeItem(FORCE_RELAY_KEY);
  } catch { /* storage unavailable */ }
};

export type HandedServer = { urls: string[] | string; username?: string | null; credential?: string | null };

/** The peer connection's configuration for `path`. */
export const pathRtcConfig = (path: ConnectionPath, servers: HandedServer[] | null | undefined): RTCConfiguration => {
  const all = peerIceServers(servers);
  const urlsOf = (s: RTCIceServer) => (Array.isArray(s.urls) ? s.urls : [s.urls]);
  switch (path) {
    // Only this computer's own addresses (LAN, Tailscale): no server asked.
    case 'lan':
      return { iceServers: [], iceTransportPolicy: 'all' };
    // STUN only: no relay addresses.
    case 'direct': {
      const stun = all
        .map((s) => ({ ...s, urls: urlsOf(s).filter((u) => /^stuns?:/i.test(u)) }))
        .filter((s) => s.urls.length > 0)
        .map(({ urls }) => ({ urls }));
      return { iceServers: stun, iceTransportPolicy: 'all' };
    }
    case 'relay':
      return { iceServers: all, iceTransportPolicy: 'relay' };
    default:
      return { iceServers: all, iceTransportPolicy: 'all' };
  }
};

/** Type and address of an a=candidate line ("candidate:… typ host …"). */
export const candidateFacts = (line: string): { type?: string; address?: string } => {
  const f = line.replace(/^a=/, '').split(/\s+/);
  const typ = f.indexOf('typ');
  return { address: f[4], type: typ >= 0 ? f[typ + 1] : undefined };
};

/** Whether a candidate of the other computer may be tried on `path`. */
export const acceptRemoteCandidate = (path: ConnectionPath, line: string): boolean => {
  const { type, address } = candidateFacts(line);
  if (path === 'lan') {
    const net = addressNetwork(address ?? '');
    return type !== 'relay' && (net === 'lan' || net === 'tailscale' || net === 'local');
  }
  if (path === 'direct') return type !== 'relay';
  return true;
};

/** The servers the server handed out, as they are: an empty list is the
 *  administrator's choice (no STUN/TURN). Only a server that sends none at
 *  all (older ones) gets Google's public STUN. */
/** Servers the page adds of its own (an ID session's relay, typed in
 *  Lunadesk's form): after the ones handed over, or after the default STUN
 *  when none were. Unchanged without any. */
export const withExtraServers = (
  servers: HandedServer[] | null | undefined,
  extra: HandedServer[] | null | undefined,
): HandedServer[] | null | undefined =>
  extra && extra.length > 0 ? [...(servers ?? DEFAULT_STUN), ...extra] : servers;

const DEFAULT_STUN: HandedServer[] = [{ urls: 'stun:stun.l.google.com:19302' }, { urls: 'stun:stun1.l.google.com:19302' }];

export const peerIceServers = (
  servers: { urls: string[] | string; username?: string | null; credential?: string | null }[] | null | undefined,
): RTCIceServer[] =>
  servers
    ? servers.map((s) => ({ urls: s.urls, username: s.username ?? undefined, credential: s.credential ?? undefined }))
    : DEFAULT_STUN.map((s) => ({ urls: s.urls }));

/** Which network an address is on, as far as the path of a stream goes. */
export type AddressNetwork = 'local' | 'lan' | 'tailscale' | 'internet';

const ipv4 = (ip: string): number[] | null => {
  const m = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/.exec(ip);
  if (!m) return null;
  const parts = m.slice(1).map(Number);
  return parts.every((p) => p <= 255) ? parts : null;
};

/** LAN: private IPv4 (10/8, 172.16/12, 192.168/16), link-local, IPv6 ULA
 *  and link-local. Tailscale: 100.64.0.0/10 (CGNAT, Tailscale's range) and
 *  fd7a:115c:a1e0::/48. */
export const addressNetwork = (address: string): AddressNetwork => {
  const ip = address.trim().replace(/^\[|\]$/g, '').toLowerCase();
  const v4 = ipv4(ip);
  if (v4) {
    const [a, b] = v4;
    if (a === 127) return 'local';
    if (a === 100 && b >= 64 && b <= 127) return 'tailscale';
    if (a === 10 || (a === 172 && b >= 16 && b <= 31) || (a === 192 && b === 168) || (a === 169 && b === 254)) return 'lan';
    return 'internet';
  }
  if (ip === '::1') return 'local';
  if (ip.startsWith('fd7a:115c:a1e0:')) return 'tailscale';
  if (/^f[cd][0-9a-f]{2}:/.test(ip) || /^fe[89ab][0-9a-f]:/.test(ip)) return 'lan';
  // mDNS names (a browser hides its own addresses) are on the local network.
  if (ip.endsWith('.local')) return 'lan';
  return 'internet';
};

/** One end of the selected candidate pair (RTCIceCandidateStats). */
export interface PathEnd {
  candidateType?: string;
  address?: string | null;
  url?: string | null;
}

export type PathKind = 'lan' | 'tailscale' | 'internet' | 'relay';

/** How the stream travels: through a relay (which one, when this end
 *  allocated it), else straight over the LAN, Tailscale or the internet,
 *  judged by the other end's address. */
export const connectionPath = (local: PathEnd, remote: PathEnd): { kind: PathKind; via?: string; stun?: boolean } => {
  if (local.candidateType === 'relay' || remote.candidateType === 'relay') {
    const url = local.candidateType === 'relay' ? local.url ?? '' : '';
    const via = /^turns?:([^:?]+)/i.exec(url)?.[1];
    return via ? { kind: 'relay', via } : { kind: 'relay' };
  }
  const net = addressNetwork(remote.address ?? '');
  const kind = net === 'local' ? 'lan' : net;
  // Over the internet the two learnt their public addresses from a STUN
  // server (server reflexive candidates).
  const stun = kind === 'internet' && (local.candidateType === 'srflx' || remote.candidateType === 'srflx');
  return stun ? { kind, stun } : { kind };
};
