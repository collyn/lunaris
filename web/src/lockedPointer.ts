// Where a locked pointer is drawn: the host's pointer, moved on by the moves
// sent that its position does not include yet.
//
// A locked pointer moves by relative steps (relativePointer.ts). Drawn where
// the host says its pointer is, it came a whole round trip (and a cursor
// poll, and a frame) after the hand: with the game mouse it lagged behind
// even the system cursor of an unlocked session (2026-12-22). Each step
// carries a number; the host says with each position the number of the last
// step applied before it (`input_seq`, agent/src/bridge.rs MoveAcks). The
// pointer is drawn at that position plus the steps sent since: on the hand
// at once, and where the host's pointer is as soon as each step has been
// applied there, whatever the host made of it (a screen edge, a game that
// holds the pointer, its pointer speed). Steps the host says nothing of for
// several round trips (a host that does not number them, moves it dropped)
// are left out: the drawn pointer goes back to the host's.
//
// Positions in the stream's pixels. Free of the DOM (tests:
// tests/lockedPointer.test.ts, `npm run test:pointer`).

interface Step { seq: number; dx: number; dy: number; at: number }

/** Whether u32 sequence number `a` is at or before `b` (wrapping). */
export const seqAtOrBefore = (a: number, b: number): boolean => ((b - a) | 0) >= 0;

export class LockedPointer {
  private steps: Step[] = [];
  private base: { x: number; y: number } | null = null;
  private acked: number | null = null;
  /** How long the host takes to say a step was applied (ms, smoothed). */
  private ackDelay = 80;
  /** Whether the host numbers the steps it applied (an older agent does not). */
  private hostAcks = false;

  /** A step of the pointer was sent. */
  sent(seq: number, dx: number, dy: number, at: number = performance.now()): void {
    this.steps.push({ seq: seq >>> 0, dx, dy, at });
    if (this.steps.length > 512) this.steps.shift();
  }

  /** The host says its pointer is at (x, y), with the steps up to `inputSeq` applied. */
  host(x: number, y: number, inputSeq: unknown, at: number = performance.now()): void {
    this.base = { x, y };
    if (typeof inputSeq !== 'number' || !Number.isFinite(inputSeq)) return;
    const seq = inputSeq >>> 0;
    this.hostAcks = true;
    if (this.acked !== null && !seqAtOrBefore(this.acked, seq)) return; // older news
    this.acked = seq;
    while (this.steps.length > 0 && seqAtOrBefore(this.steps[0].seq, seq)) {
      const step = this.steps.shift()!;
      if (step.seq === seq) {
        this.ackDelay = this.ackDelay * 0.8 + Math.max(0, at - step.at) * 0.2;
      }
    }
  }

  /** How long a step may wait for the host's word before it is left out. */
  waitLimit(): number {
    return Math.min(1000, Math.max(150, this.ackDelay * 3 + 50));
  }

  /**
   * Where to draw the pointer in a `width` x `height` stream: the host's
   * position and the steps it has not applied yet; null before the host
   * said where its pointer is.
   */
  position(width: number, height: number, at: number = performance.now()): { x: number; y: number } | null {
    if (!this.base) return null;
    let { x, y } = this.base;
    if (this.hostAcks) {
      const limit = this.waitLimit();
      this.steps = this.steps.filter((step) => at - step.at <= limit);
      for (const step of this.steps) {
        x += step.dx;
        y += step.dy;
      }
    }
    return {
      x: Math.max(0, Math.min(Math.max(0, width - 1), x)),
      y: Math.max(0, Math.min(Math.max(0, height - 1), y)),
    };
  }

  /** The pointer was let go (or the session ended): nothing is pending. */
  reset(): void {
    this.steps = [];
    this.acked = null;
  }
}
