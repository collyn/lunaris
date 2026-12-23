// The host's virtual screen (agent/src/virtual_display): a screen made for
// the stream at its size and rate, no monitor needed. The agent lists it
// among the displays as `virtual` (no size); a viewer asks for it by that
// id, by `virtual:alone` to also turn the host's own monitors off while it
// is shown. `virtual:cover` (covered monitors, offered once: a monitor shows
// a picture only while part of the desktop) is taken as `virtual:alone`;
// to cover the computer's own screens a viewer asks for that apart
// (hostPrivacy.ts).

export const VIRTUAL_SCREEN = 'virtual';
export const VIRTUAL_SCREEN_ALONE = 'virtual:alone';
export const VIRTUAL_SCREEN_COVER = 'virtual:cover';

/** What becomes of the host's own monitors while the virtual screen is shown. */
export type OtherMonitors = 'keep' | 'off';

export interface ScreenInfo {
  id: string;
  name: string;
  width: number;
  height: number;
  refresh_rate: number;
  is_primary: boolean;
}

/** Whether a screen id is the virtual screen (either way). */
export function isVirtualScreen(id: string | null | undefined): boolean {
  return id === VIRTUAL_SCREEN || id === VIRTUAL_SCREEN_ALONE || id === VIRTUAL_SCREEN_COVER;
}

/** The id of the list's entry for a chosen screen id. */
export function listedScreenId(id: string): string {
  return isVirtualScreen(id) ? VIRTUAL_SCREEN : id;
}

/** What becomes of the host's monitors with the chosen screen. */
export function otherMonitors(id: string): OtherMonitors {
  if (id === VIRTUAL_SCREEN_ALONE || id === VIRTUAL_SCREEN_COVER) return 'off';
  return 'keep';
}

/** The virtual screen's id with the host's monitors as asked. */
export function virtualScreenId(others: OtherMonitors): string {
  return others === 'off' ? VIRTUAL_SCREEN_ALONE : VIRTUAL_SCREEN;
}

/** A screen's line in the lists: its name and mode, or for the virtual
 *  screen what its size will be. */
export function screenLabel(d: ScreenInfo, t: (s: string) => string): string {
  if (d.id === VIRTUAL_SCREEN) return `${t('Virtual screen')} (${t('the stream\'s size')})`;
  return `${d.name} (${d.width}x${d.height} @ ${Math.round(d.refresh_rate)}Hz)${d.is_primary ? ' ★' : ''}`;
}

/** The host's displays as the viewer lists them: the virtual screen named in
 *  this page's language. */
export function namedScreens<T extends ScreenInfo>(displays: T[], t: (s: string) => string): T[] {
  return displays.map((d) => (d.id === VIRTUAL_SCREEN ? { ...d, name: t('Virtual screen') } : d));
}
