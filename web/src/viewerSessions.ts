/** The Sessions page of the stream settings: the stream sessions on the
 *  computer this one shows (the server's `Viewers`, common::ViewerMsg). */

import { ago } from './sessions.ts';

export type ViewerSession = {
  /** The session's id on the server: what `EndViewer` names. */
  id: string;
  name: string;
  /** "web" or "app". */
  client: string;
  /** Where from (administrators only). */
  ip?: string;
  /** When it started (Unix ms). */
  startedMs: number;
  /** This window's own session. */
  you: boolean;
};

/** The sessions of a `Viewers` message's payload; [] for anything else. */
export function viewersFrom(payload: unknown): { list: ViewerSession[]; canEnd: boolean } {
  const p = payload as { viewers?: unknown; can_end?: unknown } | null;
  const raw = Array.isArray(p?.viewers) ? p!.viewers : [];
  const list = raw
    .filter((v): v is Record<string, unknown> => !!v && typeof v === 'object' && typeof (v as { id?: unknown }).id === 'string')
    .map(v => ({
      id: String(v.id),
      name: String(v.name ?? ''),
      client: v.client === 'web' ? 'web' : 'app',
      ip: typeof v.ip === 'string' && v.ip ? v.ip : undefined,
      startedMs: Number(v.started_ms) || 0,
      you: v.you === true,
    }));
  return { list, canEnd: p?.can_end === true };
}

/** "Web · 192.168.1.5 · 5 min ago": what a session is under its name. */
export function sessionDetail(v: ViewerSession, translate: (text: string, ...args: string[]) => string, nowMs = Date.now()): string {
  const parts = [translate(v.client === 'web' ? 'Web browser' : 'Lunaris app')];
  if (v.ip) parts.push(v.ip);
  if (v.startedMs > 0) {
    const [text, n] = ago(Math.floor(v.startedMs / 1000), nowMs);
    parts.push(translate(text, n));
  }
  return parts.join(' · ');
}

/** What the server says when an administrator ended this session
 *  (common::ENDED_BY_ADMIN). */
export const ENDED_BY_ADMIN = "The computer's manager or an administrator ended this session.";
