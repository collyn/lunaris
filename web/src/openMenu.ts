// A select's open list is drawn by the page (App.css, `appearance:
// base-select`), so what is typed and pressed while it is open reaches the
// page too: Escape would close the dialog around it as well, a press beside
// it would press what is there, and the arrow keys would go to the computer
// being controlled. As with a list the browser draws, they only do what they
// do for the list: the browser acts on them whatever the page's listeners say.

const isOpen = (select: Element): boolean => {
  try { return select.matches(':open'); } catch { return false; } // (a browser that draws the list itself)
};

const openSelect = (): Element | null => Array.from(document.querySelectorAll('select')).find(isOpen) ?? null;

/** Before anything else listens on the window. */
export const guardOpenMenus = (): void => {
  for (const kind of ['keydown', 'keyup', 'keypress']) {
    window.addEventListener(kind, (e) => { if (openSelect()) e.stopImmediatePropagation(); }, true);
  }
  // A press that only closes the list, up to its click.
  let closing = false;
  window.addEventListener('pointerdown', (e) => {
    const select = openSelect();
    closing = !!select && !(e.target instanceof Node && select.contains(e.target));
    if (closing) e.stopImmediatePropagation();
  }, true);
  for (const kind of ['mousedown', 'pointerup', 'mouseup', 'touchstart', 'touchend', 'click']) {
    window.addEventListener(kind, (e) => {
      // (A click made by a key, or by the page, has no presses: detail 0.)
      if (!closing || !e.isTrusted || (e instanceof MouseEvent && kind === 'click' && e.detail === 0)) return;
      e.stopImmediatePropagation();
      if (kind === 'click') { e.preventDefault(); closing = false; }
    }, true);
  }
};
