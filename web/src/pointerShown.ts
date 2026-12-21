// Which pointers the stream view shows.
//
// Three things can be a pointer over the picture: the host's cursor drawn by
// the page at the place the host reports ("host cursor"), the page's own
// cursor drawn where the person's mouse or finger is ("own cursor", shaped
// like the host's), and the system's pointer (the CSS `cursor` of the
// picture). What the host says decides between them:
//
// - nothing: the host sends its cursor's shape and position apart from the
//   picture, and the page shows one of the three.
// - `in_window_move_size` (a Windows host while a window is moved), or the
//   page found the host's pointer in the picture during this drag
//   (pointerInPicture.ts, after the host's `pointer_maybe_in_picture`): the
//   pointer is in the picture for the moment, so the drawn ones hide while a
//   button is held. For a Windows host only, as before.
// - `pointer_in_picture: "always"` (a computer shown through a connector
//   that always draws its pointer into what it sends, such as a Sunshine
//   host): for the whole session the only pointer is the one in the picture.
//   The page draws none and the system's pointer is hidden over the picture,
//   in every input mode, whatever the host's system and the "hide local
//   cursor" choice.
//
// The desktop client decides the same way (client-qml: main.qml
// `shouldHidePredictedCursor`, bridge.rs `pointer_always_in_picture`);
// change neither alone.

export type PointerView = {
  /** The session shows a picture. */
  streaming: boolean;
  /** The host's system as the host says it ("windows", "linux", ..., "unknown"). */
  hostOs: string;
  /** `pointer_in_picture: "always"` of the host's cursor messages. */
  alwaysInPicture: boolean;
  /** A mouse button is held over the picture. */
  buttonHeld: boolean;
  /** `in_window_move_size` of the host's last cursor message. */
  inWindowMoveSize: boolean;
  /** The host's pointer was found in the picture during this drag. */
  foundInPicture: boolean;
  /** `visible` of the host's last cursor message (false before the first). */
  hostCursorVisible: boolean;
  /** A real mouse moved over the picture (not only touches). */
  hardwareMouse: boolean;
  /** The touch mode is "trackpad". */
  trackpad: boolean;
  /** The person's choice "hide local cursor" (on by default). */
  hideLocalCursor: boolean;
  pointerLocked: boolean;
  /** The host's cursor as a CSS `cursor` value, once a cursor message came. */
  hostCssCursor: string | null;
  /** The host delivered a cursor image (not only a kind). */
  hasNativeCursorImage: boolean;
  /** The game mouse is on and the pointer locked (src/gameMouse.ts): the
   *  pointer is where the host says (the page does not predict it). On the
   *  desktop the host's cursor is drawn there; a game that hides the
   *  system's cursor draws its own into the picture, and the host says its
   *  cursor is hidden. */
  gameMouse?: boolean;
};

/** `pointer_in_picture` of a `host_cursor` message: only "always" says so. */
export const saysPointerAlwaysInPicture = (message: { pointer_in_picture?: unknown } | null | undefined): boolean =>
  message?.pointer_in_picture === 'always';

/** The host's pointer is part of the picture now: the page draws none. */
export const hostPointerInPicture = (view: PointerView): boolean =>
  view.alwaysInPicture
  || (view.buttonHeld && view.hostOs === 'windows' && (view.inWindowMoveSize || view.foundInPicture));

/** The host's cursor drawn at the place the host reports. */
export const showsHostCursor = (view: PointerView): boolean => {
  if (hostPointerInPicture(view)) return false;
  if (view.gameMouse) return view.hostCursorVisible;
  // Touchpad on a phone: only the page's own cursor is shown.
  if (view.trackpad && !view.hardwareMouse) return false;
  // Under a real mouse the own cursor or the system's pointer stands for it.
  return view.hostCursorVisible && !view.hardwareMouse;
};

/** The system draws the host-shaped pointer (the CSS cursor from the host's
 *  image): it moves with the mouse at once, while a pointer drawn by the page
 *  trails it by a frame or two. Any host, Windows included (2026-11-25: the
 *  drawn one felt late there). */
const systemDrawsHostCursor = (view: PointerView): boolean =>
  view.hostCssCursor !== null && !view.pointerLocked;

/** The page's own cursor, drawn where the person's mouse or finger is. */
export const showsOwnCursor = (view: PointerView): boolean => {
  if (hostPointerInPicture(view) || view.gameMouse) return false;
  const trackpad = view.trackpad && view.streaming && !view.hardwareMouse;
  // Under a mouse: a locked pointer is invisible, so the page draws one;
  // otherwise only when the system cannot draw the host's shape and the
  // person chose the host's pointer over the ordinary local one.
  const underMouse = view.streaming
    && view.hardwareMouse
    && (view.pointerLocked || (view.hideLocalCursor && !systemDrawsHostCursor(view)));
  return trackpad || underMouse;
};

/** The CSS `cursor` of the picture: the system's pointer over it. */
export const streamCursorCss = (view: PointerView): string => {
  if (!view.streaming) return 'default';
  if (hostPointerInPicture(view)) return 'none';
  if (view.pointerLocked) return 'none';
  // "Hide local cursor" (the default): the host-shaped pointer, drawn by the
  // system when it can, otherwise by the page. Off: the ordinary local one.
  if (!view.hideLocalCursor) return 'default';
  return systemDrawsHostCursor(view) ? view.hostCssCursor! : 'none';
};

/** A `host_cursor` message older than one already used: positions come on an
 *  unordered channel (agent bridge.rs `with_seq`), and a late one would pull
 *  the cursor back. A number far below the last is a new agent session
 *  (counting from 1 again), not a late message. */
export const isStaleCursorSeq = (last: number | null, seq: unknown): boolean =>
  typeof seq === 'number' && last !== null && seq <= last && last - seq < 1000;

/** The picture to give the drawn host cursor now: the one this message
 *  brought, else the last one received when the drawn cursor has none of
 *  its own yet or one of another shape. A picture comes only when the
 *  host's cursor changes, and one that came while the page predicted the
 *  pointer went to the page's own cursor only: with the game mouse (only
 *  the host cursor is drawn) it was then hidden until the next change of
 *  shape (2026-12-22). */
export const hostCursorImageNow = <I>(
  image: I | null,
  drawn: { native: boolean; kind: string } | null,
  kind: string,
  lastReceived: I | null,
): I | null => {
  if (image) return image;
  if (!drawn || !drawn.native || drawn.kind !== kind) return lastReceived;
  return null;
};
