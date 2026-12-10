import { useMemo, useState } from 'react';
import { t } from '../i18n';
import { filterSuggestions, safeIcon, type AppConfig, type AppSuggestion } from '../hostApps';

/** An application's icon, or its first letter on a tile of its own. */
export function AppIcon({ icon, name, size = 40 }: { icon?: string | null; name: string; size?: number }) {
  const src = safeIcon(icon);
  if (src) return <img className="app-icon" src={src} alt="" width={size} height={size} draggable={false} />;
  const letter = (name.trim()[0] ?? '?').toUpperCase();
  return (
    <span className="app-icon app-icon-letter" style={{ width: size, height: size, fontSize: size * 0.45 }} aria-hidden="true">
      {letter}
    </span>
  );
}

type Props = {
  suggestions: AppSuggestion[];
  /** Already listed: not offered again. */
  apps: AppConfig[];
  busy?: boolean;
  onPick: (s: AppSuggestion) => void;
};

/**
 * The programs of a computer to add as applications, as a grid of icons to
 * click: those with a window open now, then those of its Start Menu; a box
 * to find one by name.
 */
export default function AppPicker({ suggestions, apps, busy, onPick }: Props) {
  const [query, setQuery] = useState('');
  const shown = useMemo(() => filterSuggestions(suggestions, apps, query), [suggestions, apps, query]);
  const running = shown.filter(s => s.running);
  const installed = shown.filter(s => !s.running);

  const tile = (s: AppSuggestion) => (
    <button
      key={`${s.path}|${(s.args ?? []).join(' ')}`}
      type="button"
      className="app-tile"
      disabled={busy}
      title={[s.path, ...(s.args ?? [])].join(' ')}
      onClick={() => onPick(s)}
    >
      <AppIcon icon={s.icon} name={s.name} />
      <span className="app-tile-name">{s.name}</span>
    </button>
  );

  return (
    <div className="app-picker">
      <input
        className="csd-input app-picker-search"
        type="search"
        value={query}
        placeholder={t('Find a program…')}
        aria-label={t('Find a program')}
        autoFocus
        onChange={(e) => setQuery(e.target.value)}
      />
      {shown.length === 0 && (
        <p className="app-picker-empty">{query ? t('No program matches that.') : t('No programs to add were found there.')}</p>
      )}
      {running.length > 0 && (
        <>
          <div className="app-picker-heading">{t('Open now')}</div>
          <div className="app-grid">{running.map(tile)}</div>
        </>
      )}
      {installed.length > 0 && (
        <>
          <div className="app-picker-heading">{t('Installed')}</div>
          <div className="app-grid">{installed.map(tile)}</div>
        </>
      )}
    </div>
  );
}
