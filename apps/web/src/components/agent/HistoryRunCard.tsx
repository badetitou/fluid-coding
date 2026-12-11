import type { ChatSessionSummary } from '@fluid-coding/contracts';
import { Progress } from '@/components/ui/progress';
import { cn } from '@/lib/utils';

interface HistoryRunCardProps {
  session: ChatSessionSummary;
  /** A live run clips its message from the top, so the newest words stay visible, and shows a progress line. */
  live: boolean;
}

/** The body of an expanded row: the end of the last message. The title and status live on the row line. */
export function HistoryRunCard({ session, live }: HistoryRunCardProps) {
  if (!session.lastMessageTail) return null;
  return (
    <div className="grid min-w-0 gap-1.5 px-2.5 pb-2" data-live={live || undefined}>
      <div className={cn('overflow-hidden', live && 'flex max-h-10 flex-col justify-end')}>
        <p className="m-0 text-sm text-muted-foreground">{session.lastMessageTail}</p>
      </div>
      {live ? <Progress value={100} className="h-0.5 animate-pulse" aria-label="Run in progress" /> : null}
    </div>
  );
}
