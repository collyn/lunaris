// Waiting for a computer restarted from the session (server/src/host_restart.rs)
// to come back, then connecting again. Pure (tests: tests/restartWait.test.ts).
//
// The page asks the server for the host's state every few seconds: once its
// agent was seen away and is back, the session starts again. An agent
// restart is over in seconds and may be missed between two looks: when the
// agent was never seen away, the page connects again after
// RESTART_ASSUME_BACK_MS anyway.

export type RestartWhat = 'computer' | 'agent';

export type RestartWait = {
  what: RestartWhat;
  /** When the restart was asked for (ms). */
  since: number;
  /** The agent was seen away since. */
  sawDown: boolean;
};

/** How often the page looks at the host's state. */
export const RESTART_POLL_MS = 2000;
/** Longest wait for the computer to come back. */
export const RESTART_WAIT_MAX_MS = 10 * 60_000;
/** The agent never seen away (restarted between two looks): back after this. */
export const RESTART_ASSUME_BACK_MS = 30_000;

export type RestartStep =
  | { kind: 'wait'; wait: RestartWait }
  | { kind: 'reconnect' }
  | { kind: 'give_up' };

/** What to do after a look at the host: `online` is whether its agent is
 *  connected (null: the look failed, e.g. the server is restarting too). */
export const restartStep = (w: RestartWait, online: boolean | null, now: number): RestartStep => {
  if (now - w.since > RESTART_WAIT_MAX_MS) return { kind: 'give_up' };
  if (online === false) return { kind: 'wait', wait: { ...w, sawDown: true } };
  if (online === true && (w.sawDown || now - w.since >= RESTART_ASSUME_BACK_MS)) return { kind: 'reconnect' };
  return { kind: 'wait', wait: w };
};

/** Whether a host entry from GET /api/hosts says its agent is connected. */
export const hostOnline = (hosts: unknown, hostId: string): boolean | null => {
  if (!Array.isArray(hosts)) return null;
  const h = hosts.find((x) => x && typeof x === 'object' && (x as { id?: unknown }).id === hostId) as
    | { agent_connected?: unknown; status?: unknown }
    | undefined;
  if (!h) return null;
  return h.agent_connected === true;
};
