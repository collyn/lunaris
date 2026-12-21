// Pointer lock and full screen, where the browser has them. Safari on an
// iPhone has neither (no Pointer Lock; full screen for videos only), and a
// call to a missing method throws: in the stream's clean-up that unmounted
// the whole page, leaving it black. Tests: tests/pageLocks.test.ts.

type LockDocument = Pick<Document, 'pointerLockElement' | 'fullscreenElement' | 'fullscreenEnabled'> & {
  exitPointerLock?: () => void;
  exitFullscreen?: () => Promise<void>;
};

/** Lets go of the pointer, when it is locked. */
export const exitPointerLock = (doc: LockDocument = document) => {
  if (doc.pointerLockElement && typeof doc.exitPointerLock === 'function') doc.exitPointerLock();
};

/** Whether this browser can show a page element full screen. */
export const canFullscreen = (doc: LockDocument = document): boolean =>
  !!doc.fullscreenEnabled;

/** Shows `el` full screen; rejects where the browser cannot. */
export const requestFullscreen = (el: Element): Promise<void> =>
  typeof el.requestFullscreen === 'function'
    ? el.requestFullscreen()
    : Promise.reject(new Error('Full screen is not available in this browser'));

/** Leaves full screen, when the page is full screen. */
export const exitFullscreen = (doc: LockDocument = document): Promise<void> =>
  doc.fullscreenElement && typeof doc.exitFullscreen === 'function' ? doc.exitFullscreen() : Promise.resolve();

type PointerLockable = {
  requestPointerLock?: (options?: { unadjustedMovement?: boolean }) => Promise<void> | void;
};

/** Whether this browser refused a lock without the system's pointer
 *  acceleration (`unadjustedMovement`) during this visit. */
let unadjustedRefused = false;

/** Whether to ask for a lock without the system's pointer acceleration:
 *  Chrome has it on Windows, macOS and ChromeOS, not on Linux. */
export const asksUnadjusted = (platform: string, refused: boolean = unadjustedRefused): boolean => {
  if (refused) return false;
  if (/cros/i.test(platform)) return true;
  return !/linux|x11|android/i.test(platform);
};

/**
 * Locks the pointer on `el`, in the click that asked for it.
 *
 * The lock is asked for once, as it is wanted: a lock without acceleration
 * refused (Chrome on Linux) and asked for again plainly came after full
 * screen, asked for in the same click, had used the click up, and the
 * browser refused it for want of one: "Lock the pointer" went full screen
 * and left the pointer free until it was pressed again (2026-12-22). A
 * refusal is remembered for this visit; the next press asks plainly.
 */
export const lockPointer = (el: PointerLockable, platform: string): void => {
  if (typeof el.requestPointerLock !== 'function') return;
  if (!asksUnadjusted(platform)) {
    const plain = el.requestPointerLock();
    if (plain && typeof plain.catch === 'function') plain.catch(() => {});
    return;
  }
  const promise = el.requestPointerLock({ unadjustedMovement: true });
  if (promise && typeof promise.catch === 'function') {
    promise.catch((err: unknown) => {
      if ((err as { name?: string } | null)?.name === 'NotSupportedError') unadjustedRefused = true;
    });
  }
};

/** Forgets a refusal (tests). */
export const forgetUnadjustedRefusal = () => { unadjustedRefused = false; };
