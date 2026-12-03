import type { ReactNode } from 'react';

/**
 * Categories on the left, the chosen one's sections on the right: the
 * layout of Stream settings (StreamSettingsDialog), for admin pages too
 * (the Server page). The same CSS (.ssd-*); `.settings-page` frames it on a
 * page instead of in a dialog.
 */
export type SettingsCategory<K extends string> = { key: K; label: string; icon: ReactNode };

export const SettingsIcon = ({ children }: { children: ReactNode }) => (
  <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">{children}</svg>
);

export function SettingsLayout<K extends string>({ categories, active, onSelect, children, label }: {
  categories: SettingsCategory<K>[];
  active: K;
  onSelect: (key: K) => void;
  children: ReactNode;
  /** What the menu is (for screen readers). */
  label: string;
}) {
  return (
    <div className="settings-page">
      <div className="ssd-body">
        <nav className="ssd-nav" aria-label={label}>
          {categories.map(c => (
            <button
              key={c.key}
              type="button"
              className={`ssd-nav-item${active === c.key ? ' active' : ''}`}
              aria-current={active === c.key ? 'page' : undefined}
              onClick={() => onSelect(c.key)}
            >
              <SettingsIcon>{c.icon}</SettingsIcon>
              <span>{c.label}</span>
            </button>
          ))}
        </nav>
        <div className="ssd-content">{children}</div>
      </div>
    </div>
  );
}
