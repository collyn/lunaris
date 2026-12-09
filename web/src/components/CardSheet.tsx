import { useEffect, useState, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { t } from '../i18n';

// Phones: narrow screens, where a list dropping down from a card runs off the
// bottom and has to be scrolled to.
const PHONE = '(max-width: 640px)';

function usePhone(): boolean {
  const [phone, setPhone] = useState(() => typeof window !== 'undefined' && !!window.matchMedia?.(PHONE).matches);
  useEffect(() => {
    const mq = window.matchMedia?.(PHONE);
    if (!mq) return;
    const on = () => setPhone(mq.matches);
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  }, []);
  return phone;
}

/** A card's menu: where it is on a wide screen, and on a phone a sheet from
 *  the bottom of the screen that scrolls when it is long. */
export function CardSheet({ title, onClose, children }: { title: string; onClose: () => void; children: ReactNode }) {
  const phone = usePhone();
  useEffect(() => {
    if (!phone) return;
    const was = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    return () => { document.body.style.overflow = was; };
  }, [phone]);
  if (!phone) return <>{children}</>;
  return createPortal(
    <div className="card-sheet-backdrop" onClick={(e) => { e.stopPropagation(); onClose(); }}>
      <div className="card-sheet" role="dialog" aria-modal="true" aria-label={title} onClick={(e) => e.stopPropagation()}>
        <div className="mobile-sheet-handle" aria-hidden="true" />
        <div className="card-sheet-header">
          <h4>{title}</h4>
          <button type="button" className="mobile-sheet-close" aria-label={t('Close')} onClick={onClose}>
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg>
          </button>
        </div>
        <div className="card-sheet-body">{children}</div>
      </div>
    </div>,
    document.body,
  );
}
