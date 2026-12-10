import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import { clean } from './model';
import type { Notice } from './useFindingsLedger';

/** The technical text of a failure, one click away; the plain-English line stays the message. */
export function Details({ text }: { text: string | null | undefined }) {
  if (!text) return null;
  return (
    <details className="mt-1 text-sm">
      <summary className="cursor-pointer text-muted-foreground">Details</summary>
      <code className="mt-1 block [overflow-wrap:anywhere]">{clean(text)}</code>
    </details>
  );
}

export const NOTICE =
  'm-0 flex flex-wrap items-center justify-between gap-x-3 gap-y-2 rounded-lg border bg-card px-3 py-2 text-sm text-foreground/80 [overflow-wrap:anywhere]';
export const NOTICE_ERROR = 'border-destructive text-foreground';

interface LedgerNoticeProps {
  notice: Notice | null;
  onDismiss: () => void;
  onRefresh: () => void;
}

/** The outcome of the last ledger write: an error is an alert, the rest a polite status. */
export function LedgerNotice({ notice, onDismiss, onRefresh }: LedgerNoticeProps) {
  // The live region exists before it has text, so a screen reader announces the change.
  return (
    <div role={notice?.tone === 'error' ? 'alert' : 'status'} className="sticky bottom-3 z-10 min-w-0 empty:hidden">
      {notice ? (
        <div className={cn(NOTICE, notice.tone === 'error' && NOTICE_ERROR)}>
          <span className="min-w-0 flex-[1_1_220px]">
            {notice.text}
            <Details text={notice.details} />
          </span>
          {notice.refresh ? <Button type="button" variant="outline" size="xs" onClick={onRefresh}>Refresh the list</Button> : null}
          <Button type="button" variant="outline" size="xs" onClick={onDismiss}>Dismiss</Button>
        </div>
      ) : null}
    </div>
  );
}
