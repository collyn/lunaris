import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type PointerEvent as ReactPointerEvent } from 'react';
import { t } from '../i18n';
import { QUALITY_PRESETS, type QualityPreset } from '../quality';
import { BAR_PLACES, DRAG_SLOP_PX, menuSide, spotFromDrop, spotToPixels, type BarPlace, type FloatSpot } from '../streamBar';
import { BrandMark } from './BrandMark';
import { VIRTUAL_SCREEN, type OtherMonitors } from '../virtualScreen';

// The session bar: a few labelled buttons, each group of controls behind a
// click (Special keys, Screen, Mouse, Picture, More). The one bar of a
// session: every stream setting is a line of a menu that names the choice
// taken, and a click lists the choices in place. The desktop app has the
// same bar (client-qml/qml/SimpleSessionBar.qml): keep the two in step. It
// sits at the top, down the left or right edge (icons only), or behind a
// round button that can be dragged anywhere and opens the whole menu as a
// list (streamBar.ts).

export type DisplayChoice = { id: string; name: string; is_primary: boolean };
export type KeyCombo = { id: string; label: string };
export type SettingChoice = { value: string; label: string; small?: string; disabled?: boolean };
/** A stream setting with a list of choices: a line of the Picture or the
 *  Mouse menu. */
export type BarSetting = {
  id: string;
  title: string;
  /** The choice taken (a choice's `value`). */
  current: string;
  /** What the line says when it is not a choice's label. */
  shown?: string;
  choices: SettingChoice[];
  pick: (value: string) => void;
};
const shownValue = (st: BarSetting) => st.shown ?? st.choices.find((c) => c.value === st.current)?.label ?? st.current;

export interface SimpleToolbarProps {
  hostName: string;
  /** Round trip in ms (0: not known yet). */
  ping: number;
  streaming: boolean;
  chat?: { open: boolean; unread: number; toggle: () => void };
  /** Files on the remote computer (null: not offered here). */
  onFiles: (() => void) | null;
  /** On a touch screen (tablet): its keyboard, and how a finger moves the pointer. */
  touch?: { keyboardOn: boolean; keyboard: () => void; controls: () => void };
  combos: KeyCombo[];
  onCombo: (id: string) => void;
  displays: DisplayChoice[];
  activeDisplay: string;
  onDisplay: (id: string) => void;
  /** The virtual screen in the Screen menu: chosen with its frame rate and
   *  what becomes of the computer's monitors, then opened (or made again). */
  virtualScreen?: {
    fps: number;
    others: OtherMonitors;
    /** Whether the host can turn its monitors off (a Mac leaves them as they are). */
    offOffered: boolean;
    fpsChoices: { value: number; label: string }[];
    open: (fps: number, others: OtherMonitors) => void;
  };
  quality: QualityPreset | 'custom';
  onQuality: (p: QualityPreset) => void;
  /** The stream settings dialog (sound, clipboard, controllers, network…). */
  onDetails: () => void;
  /** The Picture menu's settings (resolution, frame rate, bitrate, codec…). */
  picture: BarSetting[];
  /** The Mouse menu's settings (queue limit, input protocol). */
  mouse: BarSetting[];
  /** Pointer speed while it is locked, in percent (mouseSpeed.ts); a
   *  slider under the queue limit. */
  mouseSpeed?: { value: number; min: number; max: number; set: (v: number) => void };
  fullscreen: { can: boolean; on: boolean; toggle: () => void };
  sound: { on: boolean; toggle: () => void };
  /** The remote computer's screens covered for the people there (Windows
   *  computers, a viewer that may work them; hostPrivacy.ts). */
  privacy?: { on: boolean; toggle: () => void };
  pointerLock: { on: boolean; toggle: () => void };
  localCursor: { on: boolean; toggle: () => void };
  /** Windows computers only. */
  gameMouse?: { on: boolean; available: boolean; why?: string; toggle: () => void };
  stats: { on: boolean; toggle: () => void };
  pinned: { on: boolean; toggle: () => void };
  /** Administrators only (server/src/host_restart.rs). */
  restart?: { disabled: boolean; computer: () => void; agent: () => void };
  onCollapse: () => void;
  place: BarPlace;
  onPlace: (place: BarPlace) => void;
  /** Where the round button is (place "float"). */
  spot: FloatSpot;
  onSpot: (spot: FloatSpot) => void;
  onEnd: () => void;
}

const qualityName = (q: QualityPreset | 'custom') =>
  q === 'auto' ? t('Automatic') : q === 'smooth' ? t('Smooth') : q === 'sharp' ? t('Sharp') : t('Custom');

const qualityHelp = (q: QualityPreset) =>
  q === 'auto'
    ? t('Fits both screens. Good for most uses.')
    : q === 'smooth'
      ? t('Keeps motion fluid on a slower network. For games and video.')
      : t('Crisp text and true colours, a heavier stream. For office work and design.');

/** How the connection is, in a word, from the round trip. */
const linkWord = (ping: number) => (ping <= 0 ? '' : ping < 60 ? t('Good') : ping < 150 ? t('Fair') : t('Slow'));

const Caret = () => (
  <svg className="stream-menu-caret" width="8" height="8" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="4" aria-hidden="true">
    <polyline points="6 9 12 15 18 9" />
  </svg>
);

const Chevron = ({ back }: { back?: boolean }) => (
  <svg className="simple-chevron" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <polyline points={back ? '15 6 9 12 15 18' : '9 6 15 12 9 18'} />
  </svg>
);

type MenuId = 'keys' | 'display' | 'mouse' | 'picture' | 'more' | null;

const placeName = (pl: BarPlace) =>
  pl === 'top' ? t('Top') : pl === 'left' ? t('Left') : pl === 'right' ? t('Right') : t('Round button');

const PlaceIcon = ({ place }: { place: BarPlace }) => (
  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <rect x="3" y="4" width="18" height="16" rx="2" />
    {place === 'top' && <rect x="7" y="6.5" width="10" height="2.5" rx="1.2" fill="currentColor" stroke="none" />}
    {place === 'left' && <rect x="5.5" y="8" width="2.5" height="8" rx="1.2" fill="currentColor" stroke="none" />}
    {place === 'right' && <rect x="16" y="8" width="2.5" height="8" rx="1.2" fill="currentColor" stroke="none" />}
    {place === 'float' && <circle cx="8" cy="9" r="2" fill="currentColor" stroke="none" />}
  </svg>
);

/** The round button: its size and its distance from the edges, in px. */
const FAB = 44;
const FAB_MARGIN = 12;

export function SimpleToolbar(p: SimpleToolbarProps) {
  const [menu, setMenuState] = useState<MenuId>(null);
  // The setting whose choices the open menu lists in place of its lines.
  const [sub, setSub] = useState<string | null>(null);
  const setMenu = (next: MenuId | ((cur: MenuId) => MenuId)) => { setSub(null); setMenuState(next); };
  const [panelOpen, setPanelOpen] = useState(false);
  const barRef = useRef<HTMLDivElement>(null);
  const floating = p.place === 'float';
  const vertical = p.place === 'left' || p.place === 'right';
  const toggle = (m: Exclude<MenuId, null>) => setMenu((cur) => (cur === m ? null : m));
  // Choosing something closes the menu, and the round button's list with it.
  const close = () => { setMenu(null); setPanelOpen(false); };
  // The virtual screen's choices while its list is open (sub 'virtual').
  const [virtualFps, setVirtualFps] = useState(0);
  const [virtualOthers, setVirtualOthers] = useState<OtherMonitors>('keep');

  // The area the round button moves in (the whole stream), followed as the
  // window is resized.
  const [area, setArea] = useState({ w: 0, h: 0 });
  useLayoutEffect(() => {
    const el = barRef.current;
    if (!floating || !el) return;
    const measure = () => setArea({ w: el.clientWidth, h: el.clientHeight });
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [floating]);
  const drag = useRef<{ id: number; x: number; y: number; left: number; top: number; moved: boolean } | null>(null);
  const [dragAt, setDragAt] = useState<{ left: number; top: number } | null>(null);
  const fabAt = dragAt ?? spotToPixels(p.spot, area.w, area.h, FAB, FAB_MARGIN);
  const side = menuSide(dragAt ? spotFromDrop(dragAt.left, dragAt.top, area.w, area.h, FAB, FAB_MARGIN) : p.spot);

  const onFabDown = (e: ReactPointerEvent<HTMLButtonElement>) => {
    if (e.button !== 0) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    drag.current = { id: e.pointerId, x: e.clientX, y: e.clientY, left: fabAt.left, top: fabAt.top, moved: false };
  };
  const onFabMove = (e: ReactPointerEvent<HTMLButtonElement>) => {
    const d = drag.current;
    if (!d || d.id !== e.pointerId) return;
    const dx = e.clientX - d.x;
    const dy = e.clientY - d.y;
    if (!d.moved && Math.hypot(dx, dy) < DRAG_SLOP_PX) return;
    if (!d.moved) { d.moved = true; setMenu(null); setPanelOpen(false); }
    const maxL = Math.max(FAB_MARGIN, area.w - FAB - FAB_MARGIN);
    const maxT = Math.max(FAB_MARGIN, area.h - FAB - FAB_MARGIN);
    setDragAt({ left: Math.min(maxL, Math.max(FAB_MARGIN, d.left + dx)), top: Math.min(maxT, Math.max(FAB_MARGIN, d.top + dy)) });
  };
  const onFabUp = (e: ReactPointerEvent<HTMLButtonElement>) => {
    const d = drag.current;
    if (!d || d.id !== e.pointerId) return;
    drag.current = null;
    if (d.moved && dragAt) {
      p.onSpot(spotFromDrop(dragAt.left, dragAt.top, area.w, area.h, FAB, FAB_MARGIN));
      setDragAt(null);
    } else {
      setMenu(null);
      setPanelOpen((o) => !o);
    }
  };
  const onFabCancel = () => { drag.current = null; setDragAt(null); };

  // A click elsewhere or Escape closes the open menu (and the list).
  useEffect(() => {
    if (!menu && !panelOpen) return;
    const onDown = (e: MouseEvent) => {
      if (barRef.current && e.target instanceof Node && !barRef.current.contains(e.target)) close();
    };
    const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape') close(); };
    document.addEventListener('mousedown', onDown);
    document.addEventListener('keydown', onKey, true);
    return () => {
      document.removeEventListener('mousedown', onDown);
      document.removeEventListener('keydown', onKey, true);
    };
  }, [menu, panelOpen]);

  const qualitySetting: BarSetting = {
    id: 'quality',
    title: t('Picture quality'),
    current: p.quality,
    shown: qualityName(p.quality),
    choices: QUALITY_PRESETS.map((q) => ({ value: q, label: q === 'auto' ? t('Automatic (recommended)') : qualityName(q), small: qualityHelp(q) })),
    pick: (q) => p.onQuality(q as QualityPreset),
  };
  // A setting's line: its name and the choice taken; a click lists the choices.
  const settingLine = (st: BarSetting) => (
    <button key={st.id} type="button" role="menuitem" aria-haspopup="menu" className="stream-submenu-item simple-setting" data-setting={st.id} onClick={() => setSub(st.id)}>
      <span className="stream-submenu-label">{st.title}</span>
      <span className="simple-setting-value">{shownValue(st)}<Chevron /></span>
    </button>
  );
  // The choices of the setting opened, or null for the menu's lines. A
  // choice goes back to the lines, which name it; the menu stays open.
  const choiceList = (list: BarSetting[]) => {
    const st = list.find((x) => x.id === sub);
    if (!st) return null;
    return (
      <>
        <button type="button" className="stream-submenu-item simple-back" onClick={() => setSub(null)} aria-label={t('Back')}>
          <span className="simple-back-title"><Chevron back />{st.title}</span>
        </button>
        <div role="radiogroup" aria-label={st.title} className="simple-choices">
          {st.choices.map((c) => {
            const on = c.value === st.current;
            return (
              <button key={c.value} type="button" role="radio" aria-checked={on} disabled={c.disabled} className={`stream-submenu-item${on ? ' simple-chosen' : ''}`}
                data-choice={c.value} onClick={() => { st.pick(c.value); setSub(null); }}>
                <span className="stream-submenu-label">{c.label}{c.small && <small>{c.small}</small>}</span>
                {on && <span className="simple-check" aria-hidden="true">✓</span>}
              </button>
            );
          })}
        </div>
      </>
    );
  };
  const pictureSettings = [qualitySetting, ...p.picture];
  // A screen of the list: the virtual one opens its choices first.
  const pickDisplay = (id: string) => {
    if (id === VIRTUAL_SCREEN && p.virtualScreen) {
      setVirtualFps(p.virtualScreen.fps);
      setVirtualOthers(p.virtualScreen.others);
      setSub('virtual');
      return;
    }
    p.onDisplay(id);
    close();
  };
  const othersName = (o: OtherMonitors) => (o === 'off' ? t('Monitors off') : t('Monitors as they are'));
  const virtualSummary = () => {
    const v = p.virtualScreen;
    if (!v) return '';
    const rate = v.fpsChoices.find((c) => c.value === v.fps)?.label ?? `${v.fps} FPS`;
    return v.offOffered ? `${rate} · ${othersName(v.others)}` : rate;
  };
  const radio = (key: string, on: boolean, label: string, pick: () => void) => (
    <button key={key} type="button" role="radio" aria-checked={on} className={`stream-submenu-item${on ? ' simple-chosen' : ''}`} data-choice={key} onClick={pick}>
      <span className="stream-submenu-label">{label}</span>
      {on && <span className="simple-check" aria-hidden="true">✓</span>}
    </button>
  );
  // The virtual screen's frame rate and monitors, then "Open" (or "Apply"
  // when it is shown: a new rate makes it again, the stream reconnects).
  const virtualChoices = () => {
    const v = p.virtualScreen;
    if (sub !== 'virtual' || !v) return null;
    const shown = p.activeDisplay === VIRTUAL_SCREEN;
    const same = shown && virtualFps === v.fps && virtualOthers === v.others;
    return (
      <>
        <button type="button" className="stream-submenu-item simple-back" onClick={() => setSub(null)} aria-label={t('Back')}>
          <span className="simple-back-title"><Chevron back />{t('Virtual screen')}</span>
        </button>
        <div className="simple-menu-title">{t('Frame rate')}</div>
        <div role="radiogroup" aria-label={t('Frame rate')} className="simple-choices">
          {v.fpsChoices.map((c) => radio(String(c.value), c.value === virtualFps, c.label, () => setVirtualFps(c.value)))}
        </div>
        {v.offOffered && (
          <>
            <div className="simple-menu-title">{t("The computer's monitors")}</div>
            <div role="radiogroup" aria-label={t("The computer's monitors")} className="simple-choices">
              {radio('keep', virtualOthers === 'keep', t('As they are'), () => setVirtualOthers('keep'))}
              {radio('off', virtualOthers === 'off', t('Off'), () => setVirtualOthers('off'))}
            </div>
          </>
        )}
        <button type="button" className="stream-submenu-item simple-virtual-open" disabled={same}
          onClick={() => { v.open(virtualFps, v.offOffered ? virtualOthers : 'keep'); close(); }}>
          <span className="stream-submenu-label">{shown ? t('Apply') : t('Open the virtual screen')}</span>
        </button>
      </>
    );
  };

  const word = linkWord(p.ping);
  // The computer's own screens, numbered; the virtual one is apart: a
  // switch under them (on: its frame rate and monitors first).
  const screens = p.displays.filter((d) => d.id !== VIRTUAL_SCREEN);
  const virtualOffered = !!p.virtualScreen && p.displays.some((d) => d.id === VIRTUAL_SCREEN);
  const virtualOn = p.activeDisplay === VIRTUAL_SCREEN;
  const displayIndex = Math.max(0, screens.findIndex((d) => d.id === p.activeDisplay || (p.activeDisplay === 'default' && d.is_primary)));
  const screenTitle = virtualOn ? t('Virtual screen') : t('Screen %1 / %2', displayIndex + 1, screens.length);
  const screenMenu = screens.length > 1 || virtualOffered;
  const screenItems = () => (
    <>
      {screens.map((d, i) => {
        const on = !virtualOn && i === displayIndex;
        return (
          <button key={d.id} type="button" role="menuitemradio" aria-checked={on} className="stream-submenu-item" onClick={() => pickDisplay(d.id)}>
            <span className="stream-submenu-label">{t('Screen %1', i + 1)}<small>{d.name}{d.is_primary ? ` · ${t('main')}` : ''}</small></span>
            {on && <span className="simple-check" aria-hidden="true">✓</span>}
          </button>
        );
      })}
      {virtualOffered && (
        <>
          {screens.length > 0 && <div className="simple-menu-sep" />}
          <button type="button" role="menuitemcheckbox" aria-checked={virtualOn} className="stream-submenu-item" data-virtual-switch
            onClick={() => (virtualOn ? pickDisplay('default') : pickDisplay(VIRTUAL_SCREEN))}>
            <span className="stream-submenu-label">{t('Virtual screen')}<small>{virtualOn ? virtualSummary() : t('A screen made for this stream')}</small></span>
            <span className={`stream-submenu-switch ${virtualOn ? 'on' : ''}`} />
          </button>
          {virtualOn && (
            <button type="button" role="menuitem" aria-haspopup="menu" className="stream-submenu-item simple-setting" onClick={() => pickDisplay(VIRTUAL_SCREEN)}>
              <span className="stream-submenu-label">{t('Frame rate and monitors')}</span>
              <span className="simple-setting-value"><Chevron /></span>
            </button>
          )}
        </>
      )}
    </>
  );

  const content = (
    <>
      <span className="simple-bar-host" title={word ? `${p.hostName} · ${word} · ${p.ping < 1 ? '<1' : Math.round(p.ping)} ms` : p.hostName}>
        <span className={`simple-bar-dot ${p.streaming ? 'on' : ''}`} aria-hidden="true" />
        <span className="simple-bar-name">{p.hostName}</span>
        {word && <span className="simple-bar-link">{word} · {p.ping < 1 ? '<1' : Math.round(p.ping)} ms</span>}
      </span>
      <span className="stream-menu-separator" />

      {p.chat && (
        <button type="button" className={`simple-btn${p.chat.open ? ' active' : ''}`} onClick={p.chat.toggle} aria-pressed={p.chat.open}
          aria-label={p.chat.unread ? t('Chat and files, %1 new', p.chat.unread) : t('Chat')}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
            <path d="M21 12a8 8 0 0 1-11.8 7L4 20l1.1-4.6A8 8 0 1 1 21 12z" />
          </svg>
          <span>{t('Chat')}</span>
          {p.chat.unread > 0 && <span className="chat-badge" aria-hidden="true">{p.chat.unread > 9 ? '9+' : p.chat.unread}</span>}
        </button>
      )}

      {p.onFiles && (
        <button type="button" className="simple-btn" onClick={p.onFiles} aria-label={t('Send files')} title={t('Send files')}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
            <path d="M12 16V4M7 9l5-5 5 5M4 16v4h16v-4" />
          </svg>
          <span>{t('Send files')}</span>
        </button>
      )}

      {p.touch && (
        <button type="button" className={`simple-btn${p.touch.keyboardOn ? ' active' : ''}`} onMouseDown={(e) => e.preventDefault() /* the focus stays in the field the keyboard types in */} onClick={p.touch.keyboard} aria-pressed={p.touch.keyboardOn} aria-label={t('Keyboard')} title={t('Keyboard')}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
            <rect x="2" y="4" width="20" height="16" rx="2" /><path d="M6 8h.01M10 8h.01M14 8h.01M18 8h.01M6 12h.01M18 12h.01M7 16h10" />
          </svg>
          <span>{t('Keyboard')}</span>
        </button>
      )}
      {p.touch && (
        <button type="button" className="simple-btn" onClick={p.touch.controls} aria-haspopup="dialog" aria-label={t('Touch control')} title={t('Touch control')}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
            <path d="M9 11V5a2 2 0 0 1 4 0v5l5 1a2 2 0 0 1 2 2v2a6 6 0 0 1-6 6h-1a6 6 0 0 1-5-3l-3-4a2 2 0 0 1 3-2l1 1" />
          </svg>
          <span>{t('Touch')}</span>
        </button>
      )}

      {p.combos.length > 0 && (
        <div className="stream-menu-wrap">
          <button type="button" className={`simple-btn${menu === 'keys' ? ' active' : ''}`} onClick={() => toggle('keys')} aria-haspopup="menu" aria-expanded={menu === 'keys'} aria-label={t('Special keys')} title={t('Special keys')}>
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
              <rect x="2" y="6" width="20" height="12" rx="2" /><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7 14h10" />
            </svg>
            <span>{t('Special keys')}</span>
            <Caret />
          </button>
          {menu === 'keys' && (
            <div className="stream-submenu simple-menu" role="menu" aria-label={t('Special keys')}>
              {p.combos.map((c) => (
                <button key={c.id} type="button" role="menuitem" className="stream-submenu-item" onClick={() => { p.onCombo(c.id); close(); }}>
                  <span className="stream-submenu-label">{c.id === 'win' ? t('Windows key (Super)') : c.label}</span>
                </button>
              ))}
            </div>
          )}
        </div>
      )}

      {screenMenu && (
        <div className="stream-menu-wrap">
          <button type="button" className={`simple-btn${menu === 'display' ? ' active' : ''}`} onClick={() => toggle('display')} aria-haspopup="menu" aria-expanded={menu === 'display'} aria-label={screenTitle} title={screenTitle}>
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
              <rect x="2" y="4" width="9" height="7" rx="1" /><rect x="13" y="4" width="9" height="7" rx="1" /><path d="M7 15v3M17 15v3M4 20h16" />
            </svg>
            <span>{screenTitle}</span>
            <Caret />
          </button>
          {menu === 'display' && (
            <div className="stream-submenu simple-menu" role="menu" aria-label={t('Screen')}>
              {virtualChoices() ?? screenItems()}
            </div>
          )}
        </div>
      )}

      <div className="stream-menu-wrap">
        <button type="button" className={`simple-btn${menu === 'mouse' || p.pointerLock.on || p.gameMouse?.on ? ' active' : ''}`} onClick={() => toggle('mouse')} aria-haspopup="menu" aria-expanded={menu === 'mouse'} aria-label={t('Mouse')} title={t('Mouse')}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
            <rect x="7" y="3" width="10" height="18" rx="5" /><path d="M12 7v3" />
          </svg>
          <span>{t('Mouse')}</span>
          <Caret />
        </button>
        {menu === 'mouse' && (
          <div className="stream-submenu simple-menu simple-settings" role="menu" aria-label={t('Mouse')}>
            {choiceList(p.mouse) ?? (
              <>
                <button type="button" role="menuitemcheckbox" aria-checked={p.pointerLock.on} className="stream-submenu-item" onClick={() => { close(); p.pointerLock.toggle(); }}>
                  <span className="stream-submenu-label">{t('Lock the pointer')}<small>{t('For games: hold Esc to release it')}</small></span>
                  <span className={`stream-submenu-switch ${p.pointerLock.on ? 'on' : ''}`} />
                </button>
                {p.gameMouse && (
                  <button type="button" role="menuitemcheckbox" aria-checked={p.gameMouse.on} className="stream-submenu-item" disabled={!p.gameMouse.available}
                    title={p.gameMouse.why} onClick={() => { if (!p.gameMouse!.on) close(); p.gameMouse!.toggle(); }}>
                    <span className="stream-submenu-label">{t('Game mouse')}<small>{p.gameMouse.why ?? t('For games with an anti-cheat')}</small></span>
                    <span className={`stream-submenu-switch ${p.gameMouse.on ? 'on' : ''}`} />
                  </button>
                )}
                <button type="button" role="menuitemcheckbox" aria-checked={p.localCursor.on} className="stream-submenu-item" onClick={p.localCursor.toggle}>
                  <span className="stream-submenu-label">{t('Local cursor')}</span>
                  <span className={`stream-submenu-switch ${p.localCursor.on ? 'on' : ''}`} />
                </button>
                {p.mouse.length > 0 && <div className="simple-menu-sep" role="separator" />}
                {p.mouse.length > 0 && settingLine(p.mouse[0])}
                {p.mouseSpeed && (
                  <div className="stream-submenu-item simple-slider" data-setting="mouseSpeed">
                    <span className="stream-submenu-label">
                      <span className="simple-slider-head">{t('Pointer speed in games')}<span className="simple-setting-value">{p.mouseSpeed.value}%</span></span>
                      <input
                        type="range" className="ssd-range"
                        min={p.mouseSpeed.min} max={p.mouseSpeed.max} step={5}
                        value={p.mouseSpeed.value}
                        onChange={(e) => p.mouseSpeed!.set(Number(e.target.value))}
                        aria-label={t('Pointer speed in games')}
                      />
                      <small>{t('While the pointer is locked (games). 100% moves as on this computer.')}</small>
                    </span>
                  </div>
                )}
                {p.mouse.slice(1).map(settingLine)}
              </>
            )}
          </div>
        )}
      </div>

      <div className="stream-menu-wrap">
        <button type="button" className={`simple-btn${menu === 'picture' ? ' active' : ''}`} onClick={() => toggle('picture')} aria-haspopup="menu" aria-expanded={menu === 'picture'} aria-label={t('Picture')} title={t('Picture')}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" aria-hidden="true">
            <line x1="18" y1="20" x2="18" y2="10" /><line x1="12" y1="20" x2="12" y2="4" /><line x1="6" y1="20" x2="6" y2="14" />
          </svg>
          <span>{t('Picture')}</span>
          <Caret />
        </button>
        {menu === 'picture' && (
          <div className="stream-submenu simple-menu simple-settings" role="menu" aria-label={t('Picture')}>
            {choiceList(pictureSettings) ?? (
              <>
                {settingLine(qualitySetting)}
                <div className="simple-menu-sep" role="separator" />
                {p.picture.map(settingLine)}
                <div className="simple-menu-sep" role="separator" />
                <button type="button" role="menuitemcheckbox" aria-checked={p.stats.on} className="stream-submenu-item" onClick={p.stats.toggle}>
                  <span className="stream-submenu-label">{t('Connection details')}</span>
                  <span className={`stream-submenu-switch ${p.stats.on ? 'on' : ''}`} />
                </button>
              </>
            )}
          </div>
        )}
      </div>

      <div className="stream-menu-wrap">
        <button type="button" className={`stream-action-btn simple-icon${menu === 'more' ? ' active' : ''}`} onClick={() => toggle('more')}
          title={t('More')} aria-label={t('More')} aria-haspopup="menu" aria-expanded={menu === 'more'}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><circle cx="5" cy="12" r="1.8" /><circle cx="12" cy="12" r="1.8" /><circle cx="19" cy="12" r="1.8" /></svg>
          <span className="simple-icon-label">{t('More')}</span>
          {floating && <Caret />}
        </button>
        {menu === 'more' && (
          <div className="stream-submenu simple-menu simple-more" role="menu" aria-label={t('More')}>
            {virtualChoices() ?? (<>
            {/* The screens here too: on a narrow bar the Screen button may not fit. */}
            {screenMenu && (
              <>
                <div className="simple-menu-title">{t('Screen')}</div>
                {screenItems()}
                <div className="simple-menu-sep" />
              </>
            )}
            <button type="button" role="menuitemcheckbox" aria-checked={p.sound.on} className="stream-submenu-item" onClick={p.sound.toggle}>
              <span className="stream-submenu-label">{t('Sound')}</span>
              <span className={`stream-submenu-switch ${p.sound.on ? 'on' : ''}`} />
            </button>
            {p.privacy && (
              <button type="button" role="menuitemcheckbox" aria-checked={p.privacy.on} className="stream-submenu-item" data-privacy-switch onClick={p.privacy.toggle}>
                <span className="stream-submenu-label">{t("Cover the computer's screens")}<small>{t('The people there see a picture; you still see the screen')}</small></span>
                <span className={`stream-submenu-switch ${p.privacy.on ? 'on' : ''}`} />
              </button>
            )}
            {!floating && (
              <button type="button" role="menuitemcheckbox" aria-checked={p.pinned.on} className="stream-submenu-item" onClick={p.pinned.toggle}>
                <span className="stream-submenu-label">{t('Keep this bar shown')}</span>
                <span className={`stream-submenu-switch ${p.pinned.on ? 'on' : ''}`} />
              </button>
            )}
            <div className="simple-place">
              <span className="simple-place-title" id="simple-place-title">{t('Bar position')}</span>
              <div className="simple-place-options" role="radiogroup" aria-labelledby="simple-place-title">
                {BAR_PLACES.map((pl) => (
                  <button key={pl} type="button" role="radio" aria-checked={p.place === pl} className={`simple-place-option${p.place === pl ? ' on' : ''}`}
                    title={placeName(pl)} aria-label={placeName(pl)} onClick={() => { close(); p.onPlace(pl); }}>
                    <PlaceIcon place={pl} />
                  </button>
                ))}
              </div>
            </div>
            <div className="simple-menu-sep" role="separator" />
            <button type="button" role="menuitem" className="stream-submenu-item" onClick={() => { close(); p.onDetails(); }}>
              <span className="stream-submenu-label">{t('Session settings…')}</span>
            </button>
            {p.restart && (
              <>
                <button type="button" role="menuitem" className="stream-submenu-item" disabled={p.restart.disabled} onClick={() => { close(); p.restart!.computer(); }}>
                  <span className="stream-submenu-label">{t('Restart the computer')}</span>
                </button>
                <button type="button" role="menuitem" className="stream-submenu-item" disabled={p.restart.disabled} onClick={() => { close(); p.restart!.agent(); }}>
                  <span className="stream-submenu-label">{t('Restart only the agent')}</span>
                </button>
              </>
            )}
            {!floating && (
              <button type="button" role="menuitem" className="stream-submenu-item" onClick={() => { close(); p.onCollapse(); }}>
                <span className="stream-submenu-label">{t('Hide this bar')}</span>
              </button>
            )}
            </>)}
          </div>
        )}
      </div>

      <span className="stream-menu-separator" />
      {/* The window's buttons, as a title bar has them. */}
      {p.fullscreen.can && (
        <button type="button" className="stream-action-btn simple-icon simple-caption" onClick={p.fullscreen.toggle}
          title={p.fullscreen.on ? t('Exit full screen') : t('Full screen')} aria-label={p.fullscreen.on ? t('Exit full screen') : t('Full screen')} aria-pressed={p.fullscreen.on}>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinejoin="round" aria-hidden="true">
            {p.fullscreen.on ? <path d="M8 8V5h11v11h-3M5 8h11v11H5z" /> : <path d="M5 5h14v14H5z" />}
          </svg>
          <span className="simple-icon-label">{p.fullscreen.on ? t('Exit full screen') : t('Full screen')}</span>
        </button>
      )}
      <button type="button" className="stream-action-btn simple-icon simple-caption simple-end" onClick={p.onEnd} title={t('End the session')} aria-label={t('End the session')}>
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg>
        <span className="simple-icon-label">{t('End the session')}</span>
      </button>
    </>
  );

  if (!floating) {
    return <div className={`simple-bar place-${p.place}${vertical ? ' vertical' : ''}`} ref={barRef}>{content}</div>;
  }

  // The round button, and the menu as a list beside it.
  const listStyle: CSSProperties = {
    ...(side.right ? { left: fabAt.left } : { right: Math.max(0, area.w - fabAt.left - FAB) }),
    ...(side.down ? { top: fabAt.top + FAB + 8, maxHeight: Math.max(160, area.h - fabAt.top - FAB - 8 - FAB_MARGIN) }
      : { bottom: Math.max(0, area.h - fabAt.top + 8), maxHeight: Math.max(160, fabAt.top - 8 - FAB_MARGIN) }),
  };
  const unread = p.chat?.unread ?? 0;
  return (
    <div className="simple-bar place-float" ref={barRef}>
      <button type="button" className={`simple-fab${panelOpen ? ' open' : ''}${dragAt ? ' dragging' : ''}`} style={{ left: fabAt.left, top: fabAt.top }}
        aria-label={unread ? t('Menu, %1 new messages', unread) : t('Menu')} title={t('Menu (drag to move)')}
        aria-haspopup="menu" aria-expanded={panelOpen}
        onPointerDown={onFabDown} onPointerMove={onFabMove} onPointerUp={onFabUp} onPointerCancel={onFabCancel}
        onKeyDown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); setMenu(null); setPanelOpen((o) => !o); } }}>
        <BrandMark size={30} />
        <span className={`simple-fab-dot ${p.streaming ? 'on' : ''}`} aria-hidden="true" />
        {unread > 0 && <span className="chat-badge" aria-hidden="true">{unread > 9 ? '9+' : unread}</span>}
      </button>
      {panelOpen && (
        <div className="simple-panel" style={listStyle} role="group" aria-label={t('Session menu')}>
          {content}
        </div>
      )}
    </div>
  );
}
