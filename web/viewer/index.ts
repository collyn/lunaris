// The ID viewer for Lunadesk (lunaris-space/web): built by
// `npm run build:viewer` into dist-viewer/, with React left to the page that
// embeds it. Only the stream and the ID channel are in it, nothing of the
// server's pages.
import init, { ViewerHandshake, ViewerKey, displayId, parseId } from '../id-wasm/id_handshake.js';
import type { IdWasm } from '../src/idChannel';
import { guardOpenMenus } from '../src/openMenu';

if (typeof window !== 'undefined') guardOpenMenus();

export { connectById, IdChannel, IdConnectError, KEEPALIVE_MS } from '../src/idChannel';
export type { ConnectOptions, IdWasm, SignalingSocket } from '../src/idChannel';
export { IdStream } from '../src/components/IdStream';
export { setPageLang } from '../src/i18n';

export interface LoadedWasm extends IdWasm {
  displayId(id: string): string;
}

let loaded: Promise<LoadedWasm> | null = null;

/** Loads the handshake's WebAssembly from `url` (served by the page). */
export function loadIdWasm(url: string): Promise<LoadedWasm> {
  loaded ??= init({ module_or_path: url }).then(() => ({ ViewerHandshake, ViewerKey, parseId, displayId }) as LoadedWasm);
  return loaded;
}
