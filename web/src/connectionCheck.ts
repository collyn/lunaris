// "Check the connection" of a computer card: a WebRTC connection of its own
// to the agent (SignalingMessage::RequestProbe, agent/src/probe.rs), set up
// as a stream's would be (the same STUN/TURN servers and the same choice of
// path), whose `probe` channel the agent echoes. Said in plain words: which
// way it went (local network, internet, relay), the round trip, what was
// lost, and whether this browser can play what the computer sends.
//
// The person at the computer is not asked, and nothing is shown or changed
// there. Pure parts are tested in tests/connectionCheck.test.ts.
import { t } from './i18n.ts';
import { h264Profiles } from './h264Offer.ts';
import {
  acceptRemoteCandidate,
  connectionPath,
  pathRtcConfig,
  readConnectionPath,
  type ConnectionPath,
  type PathKind,
} from './iceServers.ts';
import { selectedCandidatePair } from './streamStats.ts';
import { compareVersions } from './agentUpdate.ts';

/** The first agent that answers the check. */
export const PROBE_AGENT_VERSION = '0.9.8';

/** Whether an agent of `version` answers the check. */
export const agentAnswersCheck = (version: string | null | undefined): boolean =>
  !!version && compareVersions(version, PROBE_AGENT_VERSION) >= 0;

/** Pings sent, and how far apart (ms). */
export const PINGS = 40;
export const PING_GAP_MS = 50;
/** A ping not back by then counts as lost. */
export const PING_WAIT_MS = 2000;

export type CheckFailure =
  | 'server' // the server cannot be reached
  | 'refused' // the server said no (no access, not connected, ...)
  | 'no-answer' // the agent never offered (an older one, or it is busy)
  | 'no-route' // offered, but the two never found a way to each other
  | 'error';

/** What the browser decodes, as far as a stream goes. */
export interface DecodeSupport {
  /** 'yes': H.264 Baseline or High; 'constrained': only Constrained
   *  Baseline (many phones; the page adapts the offer: h264Offer.ts). */
  h264: 'yes' | 'constrained' | 'no';
  h265: boolean;
  av1: boolean;
}

export interface CheckResult {
  failure?: CheckFailure;
  /** The server's or the agent's words, when it said why. */
  message?: string;
  /** The way the connection went. */
  path?: { kind: PathKind; via?: string; stun?: boolean; tcp?: boolean };
  /** From the request to the open channel (ms). */
  setupMs?: number;
  /** Round trips of the pings that came back (ms), in the order sent. */
  rtts: number[];
  sent: number;
  /** The STUN and TURN servers the server handed out. */
  servers: { stun: number; turn: number };
  /** The choice of path on this device (stream settings). */
  pathSetting: ConnectionPath;
  decode: DecodeSupport;
}

/** What this browser decodes (RTCRtpReceiver.getCapabilities('video')). */
export function decodeSupport(codecs: { mimeType: string; sdpFmtpLine?: string }[]): DecodeSupport {
  const mime = (m: string) => codecs.some((c) => c.mimeType.toLowerCase() === m);
  const profiles = h264Profiles(codecs);
  const constrainedOnly =
    profiles.length > 0 && !profiles.some((p) => p === '4200' || p.startsWith('64') || p.startsWith('4d'));
  return {
    h264: !mime('video/h264') ? 'no' : constrainedOnly ? 'constrained' : 'yes',
    h265: mime('video/h265') || mime('video/hevc'),
    av1: mime('video/av1'),
  };
}

/** The STUN and TURN servers in what the server handed out. */
export function countServers(servers: { urls: string[] | string }[] | null | undefined): { stun: number; turn: number } {
  let stun = 0;
  let turn = 0;
  for (const s of servers ?? []) {
    const urls = Array.isArray(s.urls) ? s.urls : [s.urls];
    if (urls.some((u) => /^turns?:/i.test(u))) turn += 1;
    else if (urls.some((u) => /^stuns?:/i.test(u))) stun += 1;
  }
  return { stun, turn };
}

/** Median round trip, jitter (mean change between pings that came back
 *  one after the other) and the share lost, from the round trips. */
export function pingSummary(rtts: number[], sent: number): { median: number | null; jitter: number | null; lost: number } {
  const lost = sent > 0 ? Math.max(0, sent - rtts.length) / sent : 0;
  if (rtts.length === 0) return { median: null, jitter: null, lost };
  const sorted = [...rtts].sort((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  const median = sorted.length % 2 ? sorted[mid] : (sorted[mid - 1] + sorted[mid]) / 2;
  let jitter: number | null = null;
  if (rtts.length > 1) {
    let sum = 0;
    for (let i = 1; i < rtts.length; i += 1) sum += Math.abs(rtts[i] - rtts[i - 1]);
    jitter = sum / (rtts.length - 1);
  }
  return { median, jitter, lost };
}

export type Verdict = 'good' | 'fair' | 'poor' | 'failed';

/** One line of the result: what it is about, and what it says. */
export interface CheckLine {
  label: string;
  text: string;
  level: Verdict | 'info';
}

const ms = (v: number) => `${v < 9.95 ? v.toFixed(1) : v.toFixed(0)} ms`;

const pathWords = (path: NonNullable<CheckResult['path']>): string => {
  const how = {
    lan: t('Directly, over the local network'),
    tailscale: t('Directly, over Tailscale'),
    internet: path.stun ? t('Directly over the internet (through the routers, found with STUN)') : t('Directly over the internet'),
    relay: path.via ? t('Through the relay server %1 (TURN)', path.via) : t('Through a relay server (TURN)'),
  }[path.kind];
  return path.tcp ? `${how} · TCP` : how;
};

/** The result in words: an overall verdict and its lines. */
export function describeCheck(r: CheckResult): { verdict: Verdict; summary: string; lines: CheckLine[]; advice: string[] } {
  const lines: CheckLine[] = [];
  const advice: string[] = [];
  const decodeLine = (): CheckLine => {
    const codecs = [r.decode.h264 !== 'no' ? 'H.264' : '', r.decode.h265 ? 'H.265' : '', r.decode.av1 ? 'AV1' : ''].filter(Boolean);
    if (r.decode.h264 === 'no') {
      return { label: t('Video in this browser'), text: t('This browser plays no H.264: the picture cannot be shown here.'), level: 'failed' };
    }
    const text = r.decode.h264 === 'constrained'
      ? t('%1 (H.264 Constrained Baseline only: adapted when a stream starts)', codecs.join(', '))
      : codecs.join(', ');
    return { label: t('Video in this browser'), text, level: 'info' };
  };
  if (r.pathSetting !== 'auto') {
    const setting = { lan: t('LAN / Tailscale only'), direct: t('Direct only'), relay: t('Relay only') }[r.pathSetting];
    lines.push({ label: t('Path chosen on this device'), text: setting, level: 'info' });
  }

  if (r.failure) {
    const summary = {
      server: t('The server cannot be reached from here.'),
      refused: r.message ? t(r.message) : t('The server refused the check.'),
      'no-answer': t('The computer did not answer the check. Its agent may be older than %1, or busy.', PROBE_AGENT_VERSION),
      'no-route': t('The two could not find a way to each other.'),
      error: r.message ? t(r.message) : t('The check could not be run.'),
    }[r.failure];
    if (r.failure === 'no-route') {
      if (r.pathSetting === 'lan') advice.push(t('Only the local network is allowed on this device: from another network, choose "Automatic" in the stream settings.'));
      else if (r.pathSetting === 'direct') advice.push(t('The relay is not allowed on this device: choose "Automatic" in the stream settings to use it.'));
      else if (r.servers.turn === 0) advice.push(t('The server hands out no relay (TURN) server: without one, networks that block direct connections (mobile data, many offices) cannot connect. An administrator adds one under TURN/STUN servers.'));
      else advice.push(t('The relay (TURN) server could not be used from here or from the computer: check that its port is open, and test it under TURN/STUN servers.'));
    }
    lines.push(decodeLine());
    return { verdict: 'failed', summary, lines, advice };
  }

  const { median, jitter, lost } = pingSummary(r.rtts, r.sent);
  if (r.path) {
    lines.push({ label: t('Path'), text: pathWords(r.path), level: r.path.kind === 'relay' ? 'fair' : 'good' });
    if (r.path.kind === 'relay') advice.push(t('Through a relay the picture takes a longer way and the relay server\'s bandwidth limits it. A direct way needs UDP to get through both networks (for example a port forwarded to this computer, or IPv6).'));
  }
  let verdict: Verdict = 'good';
  const worse = (v: Verdict) => {
    const order: Verdict[] = ['good', 'fair', 'poor', 'failed'];
    if (order.indexOf(v) > order.indexOf(verdict)) verdict = v;
  };
  if (median != null) {
    const level: Verdict = median <= 40 ? 'good' : median <= 100 ? 'fair' : 'poor';
    worse(level);
    lines.push({ label: t('Round trip'), text: jitter != null ? t('%1 (varies by %2)', ms(median), ms(jitter)) : ms(median), level });
    if (level === 'poor') advice.push(t('A long round trip makes the mouse feel slow: games and drawing suffer most.'));
  }
  // A few losses are repaired (NACK) without being seen; more make the picture stutter.
  const lostLevel: Verdict = lost === 0 ? 'good' : lost <= 0.05 ? 'fair' : 'poor';
  worse(lostLevel);
  lines.push({ label: t('Lost'), text: t('%1 of %2 test packets', String(r.sent - r.rtts.length), String(r.sent)), level: lostLevel });
  if (lostLevel === 'poor') advice.push(t('Packets are lost on the way: the picture will stutter. Wi-Fi far from the router, or a busy network, are the usual causes.'));
  if (r.path?.kind === 'relay') worse('fair');
  if (r.setupMs != null) lines.push({ label: t('Time to connect'), text: ms(r.setupMs), level: 'info' });
  const decode = decodeLine();
  lines.push(decode);
  if (decode.level === 'failed') worse('failed');
  const summary = {
    good: t('The connection is good.'),
    fair: t('The connection works, with limits.'),
    poor: t('The connection works, but poorly.'),
    failed: t('The connection works, but this browser cannot show the picture.'),
  }[verdict];
  return { verdict, summary, lines, advice };
}

type HandedServer = { urls: string[] | string; username?: string | null; credential?: string | null };
/** What the server and the agent send on the check's WebSocket (only what is read). */
interface SignalPayload {
  message?: string;
  sdp?: { ty?: string; sdp?: string };
  ice_servers?: HandedServer[];
  candidate?: { candidate: string; sdp_mid?: string | null; sdp_mline_index?: number | null; username_fragment?: string | null };
}
/** The fields of RTCStats reports read here (candidate pairs and candidates). */
interface StatsReport {
  id: string;
  type: string;
  localCandidateId?: string;
  remoteCandidateId?: string;
  candidateType?: string;
  address?: string;
  ip?: string;
  url?: string;
  protocol?: string;
  relayProtocol?: string;
  [key: string]: unknown;
}

/** Runs the check with `hostId` through the server's client WebSocket. */
export function runConnectionCheck(opts: { wsUrl: string; hostId: string; onStep?: (step: string) => void; signal?: AbortSignal }): Promise<CheckResult> {
  const pathSetting = readConnectionPath();
  const caps = typeof RTCRtpReceiver !== 'undefined' && RTCRtpReceiver.getCapabilities ? RTCRtpReceiver.getCapabilities('video') : null;
  const result: CheckResult = { rtts: [], sent: 0, servers: { stun: 0, turn: 0 }, pathSetting, decode: decodeSupport(caps?.codecs ?? []) };
  const started = performance.now();
  return new Promise((resolve) => {
    let ws: WebSocket | null = null;
    let pc: RTCPeerConnection | null = null;
    let done = false;
    const timers: number[] = [];
    const finish = (failure?: CheckFailure, message?: string) => {
      if (done) return;
      done = true;
      if (failure) result.failure = failure;
      if (message) result.message = message;
      timers.forEach((id) => window.clearTimeout(id));
      try {
        ws?.send(JSON.stringify({ event: 'Signaling', data: { type: 'EndSession', payload: { target_id: opts.hostId } } }));
      } catch { /* closed */ }
      try { pc?.close(); } catch { /* */ }
      try { ws?.close(); } catch { /* */ }
      resolve(result);
    };
    opts.signal?.addEventListener('abort', () => finish('error', 'Stopped'));
    const later = (ms: number, f: () => void) => timers.push(window.setTimeout(f, ms));
    // Nothing offered within this: no agent that answers.
    later(12000, () => { if (!pc) finish('no-answer'); });

    ws = new WebSocket(opts.wsUrl);
    const send = (type: string, payload: object) => {
      if (ws?.readyState === WebSocket.OPEN) ws.send(JSON.stringify({ event: 'Signaling', data: { type, payload } }));
    };
    opts.onStep?.(t('Asking the computer…'));
    ws.onopen = () => send('RequestProbe', { host_id: opts.hostId });
    ws.onerror = () => finish('server');
    ws.onclose = () => { if (!done && result.sent === 0) finish(pc ? 'no-route' : 'server'); };
    ws.onmessage = async (event) => {
      let msg: { event?: string; data?: { type: string; payload?: SignalPayload } };
      try { msg = JSON.parse(event.data); } catch { return; }
      if (msg.event !== 'Signaling' || !msg.data) return;
      const { type, payload } = msg.data;
      if (type === 'Error') { finish(pc ? 'error' : 'refused', String(payload?.message || '')); return; }
      if (type === 'Sdp' && payload?.sdp?.ty === 'offer' && !pc) {
        const servers = payload.ice_servers as HandedServer[] | undefined;
        result.servers = countServers(servers);
        opts.onStep?.(t('Finding a way to the computer…'));
        const peer = new RTCPeerConnection(pathRtcConfig(pathSetting, servers));
        pc = peer;
        // ICE gives up after about 30 s; the check sooner.
        later(20000, () => { if (result.sent === 0) finish('no-route'); });
        peer.onicecandidate = (e) => {
          if (!e.candidate) return;
          send('IceCandidate', {
            target_id: opts.hostId,
            candidate: { candidate: e.candidate.candidate, sdp_mid: e.candidate.sdpMid, sdp_mline_index: e.candidate.sdpMLineIndex, username_fragment: e.candidate.usernameFragment || null },
          });
        };
        peer.onconnectionstatechange = () => { if (peer.connectionState === 'failed' && result.sent === 0) finish('no-route'); };
        peer.ondatachannel = (e) => {
          if (e.channel.label !== 'probe') return;
          const ch = e.channel;
          const sentAt = new Map<number, number>();
          ch.onmessage = (m) => {
            const id = Number(String(m.data).split(' ')[1]);
            const at = sentAt.get(id);
            if (at == null) return;
            sentAt.delete(id);
            result.rtts.push(performance.now() - at);
          };
          const measure = async () => {
            result.setupMs = performance.now() - started;
            opts.onStep?.(t('Measuring…'));
            for (let i = 0; i < PINGS && !done; i += 1) {
              sentAt.set(i, performance.now());
              try { ch.send(`ping ${i}`); } catch { break; }
              result.sent += 1;
              await new Promise((r) => window.setTimeout(r, PING_GAP_MS));
            }
            await new Promise((r) => window.setTimeout(r, PING_WAIT_MS));
            try {
              const reports: StatsReport[] = [];
              (await peer.getStats()).forEach((r) => reports.push(r as StatsReport));
              const pair = selectedCandidatePair(reports);
              const byId = new Map(reports.map((r) => [r.id, r]));
              const local = pair && byId.get(pair.localCandidateId);
              const remote = pair && byId.get(pair.remoteCandidateId);
              if (local && remote) {
                const path = connectionPath(
                  { candidateType: local.candidateType, address: local.address ?? local.ip, url: local.url },
                  { candidateType: remote.candidateType, address: remote.address ?? remote.ip },
                );
                const tcp = String(local.protocol || '').toLowerCase() === 'tcp' || String(local.relayProtocol || '').toLowerCase().startsWith('tcp') || String(local.relayProtocol || '').toLowerCase() === 'tls';
                result.path = tcp ? { ...path, tcp } : path;
              }
            } catch { /* no stats: the path is not told */ }
            finish();
          };
          if (ch.readyState === 'open') void measure(); else ch.onopen = () => void measure();
        };
        try {
          await peer.setRemoteDescription({ type: 'offer', sdp: payload.sdp.sdp });
          const answer = await peer.createAnswer();
          await peer.setLocalDescription(answer);
          send('Sdp', { target_id: opts.hostId, sdp: { ty: 'answer', sdp: answer.sdp }, ice_servers: null, webtransport_port: null, webtransport_cert_hash: null });
        } catch (err) {
          finish('error', String((err as Error)?.message || err));
        }
      } else if (type === 'IceCandidate' && pc && payload?.candidate && acceptRemoteCandidate(pathSetting, payload.candidate.candidate)) {
        const c = payload.candidate;
        try {
          await pc.addIceCandidate({ candidate: c.candidate, sdpMid: c.sdp_mid, sdpMLineIndex: c.sdp_mline_index, usernameFragment: c.username_fragment });
        } catch { /* stale */ }
      }
    };
  });
}
