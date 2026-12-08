import { useEffect, useRef, useState } from 'react';
import { t } from '../i18n';
import { describeCheck, runConnectionCheck, type CheckResult } from '../connectionCheck';

interface Props {
  hostId: string;
  name: string;
  wsUrl: string;
  onClose: () => void;
}

const ICON_CHECK = (
  <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <path d="M2 12h3l3-8 4 16 3-8h7" />
  </svg>
);

/** "Check the connection" of a computer: run once on opening, again on asking. */
export default function ConnectionCheckDialog({ hostId, name, wsUrl, onClose }: Props) {
  const [step, setStep] = useState('');
  const [result, setResult] = useState<CheckResult | null>(null);
  const [run, setRun] = useState(0);
  const running = useRef<AbortController | null>(null);

  useEffect(() => {
    const stop = new AbortController();
    running.current = stop;
    let live = true;
    void runConnectionCheck({ wsUrl, hostId, signal: stop.signal, onStep: (s) => { if (live) setStep(s); } }).then((r) => {
      if (live) setResult(r);
    });
    return () => { live = false; stop.abort(); };
  }, [hostId, wsUrl, run]);

  const again = () => { setResult(null); setStep(''); setRun((n) => n + 1); };
  const told = result ? describeCheck(result) : null;
  return (
    <div className="host-confirm-overlay" onMouseDown={(e) => { if (e.target === e.currentTarget) onClose(); }}>
      <div className="host-confirm-card agent-update-card connection-check-card" role="dialog" aria-modal="true" aria-labelledby="connectionCheckTitle">
        <div className={`host-confirm-icon connection-check-icon ${told?.verdict ?? 'running'}`} aria-hidden="true">{ICON_CHECK}</div>
        <div className="host-confirm-content" aria-live="polite">
          <h2 id="connectionCheckTitle">{t('Connection to %1', name)}</h2>
          {!told && <p className="agent-update-progress"><span className="source-setup-spinner" aria-hidden="true" />{step || t('Asking the computer…')}</p>}
          {told && (
            <>
              <p className={`connection-check-summary ${told.verdict}`}>{told.summary}</p>
              <dl className="agent-update-info connection-check-lines">
                {told.lines.map((line) => (
                  <div key={line.label}>
                    <dt>{line.label}</dt>
                    <dd className={`connection-check-${line.level}`}>{line.text}</dd>
                  </div>
                ))}
              </dl>
              {told.advice.map((a) => <p key={a} className="install-hint">{a}</p>)}
              <p className="install-hint connection-check-note">{t('Checked from this device with the same servers and choice of path as a stream. Nothing was shown or changed on the computer.')}</p>
            </>
          )}
        </div>
        <div className="host-confirm-actions">
          {told && <button className="btn-secondary" onClick={again}>{t('Check again')}</button>}
          <button className="btn-secondary" autoFocus onClick={onClose}>{t('Close')}</button>
        </div>
      </div>
    </div>
  );
}
