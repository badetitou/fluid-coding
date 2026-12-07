import type { Notice } from './useFindingsLedger';

/** The outcome of the last ledger write: an error is an alert (rolled back), the rest a polite status. */
export function LedgerNotice({ notice, onDismiss }: { notice: Notice | null; onDismiss: () => void }) {
  // The live region exists before it has text, so a screen reader announces the change.
  return (
    <div role={notice?.tone === 'error' ? 'alert' : 'status'} className="fl-live">
      {notice ? (
        <p className={notice.tone === 'error' ? 'fl-notice is-error' : 'fl-notice'}>
          <span>{notice.text}</span>
          <button type="button" className="btn btn-small" onClick={onDismiss}>Dismiss</button>
        </p>
      ) : null}
    </div>
  );
}
