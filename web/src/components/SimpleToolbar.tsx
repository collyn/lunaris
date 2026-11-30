import { useEffect, useRef, useState } from 'react';
import { t } from '../i18n';
import { QUALITY_PRESETS, type QualityPreset } from '../quality';

// The stream bar of the Simple mode (uiMode.ts): fewer, labelled buttons.
// Everything the Advanced bar offers is still here: the rarer controls are
// in "More", and the stream settings dialog has every detail. The icons are
// the Advanced bar's own (StreamPlayer.tsx).

export type DisplayChoice = { id: string; name: string; is_primary: boolean };
export type KeyCombo = { id: string; label: string };

export interface SimpleToolbarProps {
  hostName: string;
  /** Round trip in ms (0: not known yet). */
  ping: number;
  streaming: boolean;
  chat?: { open: boolean; unread: number; toggle: () => void };
  /** Files on the remote computer (null: not offered here). */
  onFiles: (() => void) | null;
  combos: KeyCombo[];
  onCombo: (id: string) => void;
  displays: DisplayChoice[];
  activeDisplay: string;
  onDisplay: (id: string) => void;
  quality: QualityPreset | 'custom';
  onQuality: (p: QualityPreset) => void;
  onDetails: () => void;
  fullscreen: { can: boolean; on: boolean; toggle: () => void };
  sound: { on: boolean; toggle: () => void };
  pointerLock: { on: boolean; toggle: () => void };
  localCursor: { on: boolean; toggle: () => void };
  /** Windows computers only. */
  gameMouse?: { on: boolean; available: boolean; why?: string; toggle: () => void };
  stats: { on: boolean; toggle: () => void };
  pinned: { on: boolean; toggle: () => void };
  /** Administrators only (server/src/host_restart.rs). */
  restart?: { disabled: boolean; computer: () => void; agent: () => void };
  onCollapse: () => void;
  /** Switches to the Advanced bar (none: this page has one mode). */
  onAdvanced?: () => void;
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

type MenuId = 'keys' | 'display' | 'quality' | 'more' | null;

export function SimpleToolbar(p: SimpleToolbarProps) {
  const [menu, setMenu] = useState<MenuId>(null);
  const barRef = useRef<HTMLDivElement>(null);
  const toggle = (m: Exclude<MenuId, null>) => setMenu((cur) => (cur === m ? null : m));
  const close = () => setMenu(null);

  // A click elsewhere or Escape closes the open menu.
  useEffect(() => {
    if (!menu) return;
    const onDown = (e: MouseEvent) => {
      if (barRef.current && e.target instanceof Node && !barRef.current.contains(e.target)) setMenu(null);
    };
    const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape') setMenu(null); };
    document.addEventListener('mousedown', onDown);
    document.addEventListener('keydown', onKey, true);
    return () => {
      document.removeEventListener('mousedown', onDown);
      document.removeEventListener('keydown', onKey, true);
    };
  }, [menu]);

  const word = linkWord(p.ping);
  const displayIndex = Math.max(0, p.displays.findIndex((d) => d.id === p.activeDisplay || (p.activeDisplay === 'default' && d.is_primary)));

  return (
    <div className="simple-bar" ref={barRef}>
      <span className="simple-bar-host" title={p.hostName}>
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

      {p.displays.length > 1 && (
        <div className="stream-menu-wrap">
          <button type="button" className={`simple-btn${menu === 'display' ? ' active' : ''}`} onClick={() => toggle('display')} aria-haspopup="menu" aria-expanded={menu === 'display'} aria-label={t('Screen %1 / %2', displayIndex + 1, p.displays.length)} title={t('Screen %1 / %2', displayIndex + 1, p.displays.length)}>
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
              <rect x="2" y="4" width="9" height="7" rx="1" /><rect x="13" y="4" width="9" height="7" rx="1" /><path d="M7 15v3M17 15v3M4 20h16" />
            </svg>
            <span>{t('Screen %1 / %2', displayIndex + 1, p.displays.length)}</span>
            <Caret />
          </button>
          {menu === 'display' && (
            <div className="stream-submenu simple-menu" role="menu" aria-label={t('Screen')}>
              {p.displays.map((d, i) => (
                <button key={d.id} type="button" role="menuitemradio" aria-checked={i === displayIndex} className="stream-submenu-item" onClick={() => { p.onDisplay(d.id); close(); }}>
                  <span className="stream-submenu-label">{t('Screen %1', i + 1)}<small>{d.name}{d.is_primary ? ` · ${t('main')}` : ''}</small></span>
                  {i === displayIndex && <span className="simple-check" aria-hidden="true">✓</span>}
                </button>
              ))}
            </div>
          )}
        </div>
      )}

      <div className="stream-menu-wrap">
        <button type="button" className={`simple-btn${menu === 'quality' ? ' active' : ''}`} onClick={() => toggle('quality')} aria-haspopup="dialog" aria-expanded={menu === 'quality'} aria-label={t('Quality: %1', qualityName(p.quality))} title={t('Quality: %1', qualityName(p.quality))}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" aria-hidden="true">
            <line x1="18" y1="20" x2="18" y2="10" /><line x1="12" y1="20" x2="12" y2="4" /><line x1="6" y1="20" x2="6" y2="14" />
          </svg>
          <span>{t('Quality: %1', qualityName(p.quality))}</span>
          <Caret />
        </button>
        {menu === 'quality' && (
          <div className="stream-submenu simple-menu simple-quality" role="dialog" aria-label={t('Picture quality')}>
            <div className="simple-menu-title">{t('Picture quality')}</div>
            <div role="radiogroup" aria-label={t('Picture quality')} className="simple-quality-list">
              {QUALITY_PRESETS.map((q) => (
                <button key={q} type="button" role="radio" aria-checked={p.quality === q} className={`simple-quality-option${p.quality === q ? ' on' : ''}`}
                  onClick={() => { p.onQuality(q); close(); }}>
                  <span className="simple-radio" aria-hidden="true" />
                  <span className="stream-submenu-label">
                    <span className="simple-quality-name">{q === 'auto' ? t('Automatic (recommended)') : qualityName(q)}</span>
                    <small>{qualityHelp(q)}</small>
                  </span>
                </button>
              ))}
            </div>
            <button type="button" className="simple-link" onClick={() => { close(); p.onDetails(); }}>{t('Detailed settings (resolution, frame rate, codec…)')}</button>
          </div>
        )}
      </div>

      {p.fullscreen.can && (
        <button type="button" className={`stream-action-btn simple-icon${p.fullscreen.on ? ' active' : ''}`} onClick={p.fullscreen.toggle}
          title={p.fullscreen.on ? t('Exit full screen') : t('Full screen')} aria-label={p.fullscreen.on ? t('Exit full screen') : t('Full screen')}>
          {p.fullscreen.on ? (
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" aria-hidden="true">
              <rect x="4" y="4" width="16" height="16" rx="2" />
              <rect x="9" y="9" width="11" height="11" rx="2" fill="var(--bg-primary)" style={{ opacity: 0.8 }} />
            </svg>
          ) : (
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" aria-hidden="true">
              <rect x="3" y="3" width="18" height="18" rx="2" ry="2" />
            </svg>
          )}
        </button>
      )}

      <div className="stream-menu-wrap">
        <button type="button" className={`stream-action-btn simple-icon${menu === 'more' ? ' active' : ''}`} onClick={() => toggle('more')}
          title={t('More')} aria-label={t('More')} aria-haspopup="menu" aria-expanded={menu === 'more'}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><circle cx="5" cy="12" r="1.8" /><circle cx="12" cy="12" r="1.8" /><circle cx="19" cy="12" r="1.8" /></svg>
        </button>
        {menu === 'more' && (
          <div className="stream-submenu simple-menu simple-more" role="menu" aria-label={t('More')}>
            <button type="button" role="menuitemcheckbox" aria-checked={p.sound.on} className="stream-submenu-item" onClick={p.sound.toggle}>
              <span className="stream-submenu-label">{t('Sound')}</span>
              <span className={`stream-submenu-switch ${p.sound.on ? 'on' : ''}`} />
            </button>
            <button type="button" role="menuitemcheckbox" aria-checked={p.pointerLock.on} className="stream-submenu-item" onClick={() => { close(); p.pointerLock.toggle(); }}>
              <span className="stream-submenu-label">{t('Lock the pointer')}<small>{t('For games: hold Esc to release it')}</small></span>
              <span className={`stream-submenu-switch ${p.pointerLock.on ? 'on' : ''}`} />
            </button>
            <button type="button" role="menuitemcheckbox" aria-checked={p.localCursor.on} className="stream-submenu-item" onClick={p.localCursor.toggle}>
              <span className="stream-submenu-label">{t('Local cursor')}</span>
              <span className={`stream-submenu-switch ${p.localCursor.on ? 'on' : ''}`} />
            </button>
            {p.gameMouse && (
              <button type="button" role="menuitemcheckbox" aria-checked={p.gameMouse.on} className="stream-submenu-item" disabled={!p.gameMouse.available}
                title={p.gameMouse.why} onClick={p.gameMouse.toggle}>
                <span className="stream-submenu-label">{t('Game mouse')}{p.gameMouse.why && <small>{p.gameMouse.why}</small>}</span>
                <span className={`stream-submenu-switch ${p.gameMouse.on ? 'on' : ''}`} />
              </button>
            )}
            <button type="button" role="menuitemcheckbox" aria-checked={p.stats.on} className="stream-submenu-item" onClick={p.stats.toggle}>
              <span className="stream-submenu-label">{t('Connection details')}</span>
              <span className={`stream-submenu-switch ${p.stats.on ? 'on' : ''}`} />
            </button>
            <button type="button" role="menuitemcheckbox" aria-checked={p.pinned.on} className="stream-submenu-item" onClick={p.pinned.toggle}>
              <span className="stream-submenu-label">{t('Keep this bar shown')}</span>
              <span className={`stream-submenu-switch ${p.pinned.on ? 'on' : ''}`} />
            </button>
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
            <button type="button" role="menuitem" className="stream-submenu-item" onClick={() => { close(); p.onCollapse(); }}>
              <span className="stream-submenu-label">{t('Hide this bar')}</span>
            </button>
            {p.onAdvanced && (
              <>
                <div className="simple-menu-sep" role="separator" />
                <button type="button" role="menuitem" className="stream-submenu-item" onClick={() => { close(); p.onAdvanced?.(); }}>
                  <span className="stream-submenu-label">{t('Switch to Advanced')}<small>{t('Every control in the bar')}</small></span>
                </button>
              </>
            )}
          </div>
        )}
      </div>

      <span className="stream-menu-separator" />
      <button type="button" className="simple-btn simple-end" onClick={p.onEnd} aria-label={t('End the session')}>
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.8" strokeLinecap="round" aria-hidden="true"><path d="M18 6L6 18M6 6l12 12" /></svg>
        <span>{t('End')}</span>
      </button>
    </div>
  );
}
