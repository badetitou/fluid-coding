import { useEffect, useState } from 'react';
import type { ChatSessionSummary } from '@fluid-coding/contracts';
import { cn } from '@/lib/utils';
import { formatRunTime, runSeconds } from './historyModel';

interface HistoryStatusProps {
  session: ChatSessionSummary;
  live: boolean;
}

/** Seconds from the run's start to now while live (redrawn each second), else to its end. */
function useElapsed(startedAt: string | undefined, endedAt: string, live: boolean): number | null {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!live) return undefined;
    const timer = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, [live]);
  return runSeconds(startedAt, live ? new Date(now).toISOString() : endedAt);
}

/** The run's clock while live, or its outcome and duration once settled. One short line for a row. */
export function HistoryStatus({ session, live }: HistoryStatusProps) {
  const seconds = useElapsed(session.lastRunStartedAt, session.updatedAt, live);
  if (live) {
    return (
      <span className="shrink-0 font-mono text-xs text-primary" role="timer">
        ● {seconds === null ? '…' : formatRunTime(seconds)}
      </span>
    );
  }
  const failed = session.runState === 'failed';
  return (
    <span className={cn('shrink-0 font-mono text-xs', failed ? 'text-destructive' : 'text-muted-foreground')}>
      {failed ? '✕ failed' : `✓ ${seconds === null ? 'done' : formatRunTime(seconds)}`}
    </span>
  );
}
