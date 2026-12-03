// The "Test" of a STUN/TURN entry (admin page): the browser gathers
// candidates through that one server alone. A TURN server works when it
// hands out a relay address (its address, port and password are right and
// it answers); a STUN server when it tells this browser its public address.

import { iceKind, iceUrls } from './iceServers';

export interface IceTestResult {
  ok: boolean;
  /** The address it gave (relay or public). */
  address?: string;
  /** Why not, when the browser says (e.g. 401: wrong password). */
  error?: string;
  ms: number;
}

export const testIceServer = (
  server: { urls: string[] | string; username?: string | null; credential?: string | null },
  timeoutMs = 8000,
): Promise<IceTestResult> => {
  const urls = Array.isArray(server.urls) ? server.urls : iceUrls(server.urls);
  const turn = iceKind(urls.join(',')) === 'turn';
  const started = performance.now();
  return new Promise((resolve) => {
    let pc: RTCPeerConnection;
    try {
      pc = new RTCPeerConnection({
        iceServers: [{ urls, username: server.username ?? undefined, credential: server.credential ?? undefined }],
        // TURN: only relay candidates, so a working relay is all that counts.
        iceTransportPolicy: turn ? 'relay' : 'all',
      });
    } catch (e) {
      resolve({ ok: false, error: String(e), ms: 0 });
      return;
    }
    let done = false;
    let lastError: string | undefined;
    const finish = (r: Omit<IceTestResult, 'ms'>) => {
      if (done) return;
      done = true;
      window.clearTimeout(timer);
      pc.close();
      resolve({ ...r, ms: Math.round(performance.now() - started) });
    };
    const timer = window.setTimeout(
      () => finish({ ok: false, error: lastError ?? (turn ? 'No relay address within the time limit' : 'No answer within the time limit') }),
      timeoutMs,
    );
    pc.onicecandidate = (e) => {
      const c = e.candidate;
      if (!c) {
        // Gathering ended without the candidate looked for.
        if (!done) finish({ ok: false, error: lastError ?? (turn ? 'No relay address' : 'No public address') });
        return;
      }
      if ((turn && c.type === 'relay') || (!turn && c.type === 'srflx')) {
        finish({ ok: true, address: c.address ? `${c.address}:${c.port}` : undefined });
      }
    };
    pc.onicecandidateerror = (e) => {
      const ev = e as RTCPeerConnectionIceErrorEvent;
      lastError = `${ev.errorCode}${ev.errorText ? ` ${ev.errorText}` : ''}${ev.url ? ` (${ev.url})` : ''}`;
    };
    pc.createDataChannel('test');
    pc.createOffer()
      .then((offer) => pc.setLocalDescription(offer))
      .catch((e) => finish({ ok: false, error: String(e) }));
  });
};
