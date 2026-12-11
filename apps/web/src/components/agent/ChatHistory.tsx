import { useEffect } from 'react';
import type { ChatSessionSummary } from '@fluid-coding/contracts';
import { HistoryRow } from './HistoryRow';
import { historyBeamRuns, historyNeedsRefresh, isLiveRun } from './historyModel';
import { PENDING_POLL_MS } from '../../hooks/usePendingTurnPolling';
import '../../styles/chat-beam.css';

interface ChatHistoryProps {
  sessions: ChatSessionSummary[];
  activeId: string | null;
  /** The open conversation has a turn in flight (busy or still pending); other rows use their own flag. */
  activeRunning: boolean;
  /** Re-reads the list while a run writes: a background conversation stops beaming once it settles. */
  onRefresh(): void;
  onOpen(id: string): void;
  onRename(id: string, title: string): void;
  onDelete(id: string): void;
}

/** Runs still writing first, as cards; then the settled conversations, one line each. */
export function ChatHistory({ sessions, activeId, activeRunning, onRefresh, onOpen, onRename, onDelete }: ChatHistoryProps) {
  const refreshing = historyNeedsRefresh(sessions, activeRunning);
  useEffect(() => {
    if (!refreshing) return undefined;
    const timer = window.setInterval(onRefresh, PENDING_POLL_MS);
    return () => window.clearInterval(timer);
  }, [refreshing, onRefresh]);

  const live = sessions.filter((session) => isLiveRun(session.runState));
  const settled = sessions.filter((session) => !isLiveRun(session.runState));
  const row = (session: ChatSessionSummary) => (
    <HistoryRow key={session.id} session={session} active={activeId === session.id}
      beaming={historyBeamRuns(session, activeId, activeRunning)}
      onOpen={onOpen} onRename={onRename} onDelete={onDelete} />
  );

  return (
    <div className="dock-scroll history-view">
      {sessions.length === 0 ? <p className="text-sm text-muted-foreground">No saved conversations yet.</p> : null}
      {live.length > 0 ? <h3 className="m-0 px-2 pt-2 text-xs font-medium uppercase tracking-wide text-muted-foreground">Running</h3> : null}
      {live.map(row)}
      {settled.length > 0 && live.length > 0 ? <h3 className="m-0 px-2 pt-2 text-xs font-medium uppercase tracking-wide text-muted-foreground">Recent</h3> : null}
      {settled.map(row)}
    </div>
  );
}
