import { clean } from './model';
import type { Notice } from './useFindingsLedger';

/** The technical text of a failure, one click away; the plain-English line stays the message. */
export function Details({ text }: { text: string | null | undefined }) {
  if (!text) return null;
  return (
    <details className="fl-details">
      <summary>Details</summary>
      <code>{clean(text)}</code>
    </details>
  );
}

interface LedgerNoticeProps {
  notice: Notice | null;
  onDismiss: () => void;
  onRefresh: () => void;
}

/** The outcome of the last ledger write: an error is an alert, the rest a polite status. */
export function LedgerNotice({ notice, onDismiss, onRefresh }: LedgerNoticeProps) {
  // The live region exists before it has text, so a screen reader announces the change.
  return (
    <div role={notice?.tone === 'error' ? 'alert' : 'status'} className="fl-live">
      {notice ? (
        <div className={notice.tone === 'error' ? 'fl-notice is-error' : 'fl-notice'}>
          <span>
            {notice.text}
            <Details text={notice.details} />
          </span>
          {notice.refresh ? <button type="button" className="btn btn-small" onClick={onRefresh}>Refresh the list</button> : null}
          <button type="button" className="btn btn-small" onClick={onDismiss}>Dismiss</button>
        </div>
      ) : null}
    </div>
  );
}
