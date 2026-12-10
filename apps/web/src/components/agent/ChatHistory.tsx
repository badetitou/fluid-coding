import { useEffect, useState } from 'react';
import type { ChatSessionSummary } from '@fluid-coding/contracts';
import { HistoryMenu } from './HistoryMenu';
import { historyBeamRuns, historyNeedsRefresh } from './historyModel';
import { PENDING_POLL_MS } from '../../hooks/usePendingTurnPolling';
import { Input } from '@/components/ui/input';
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

/** Plain list of conversation titles; actions live in a hover "⋯" button and the right-click menu. */
export function ChatHistory({ sessions, activeId, activeRunning, onRefresh, onOpen, onRename, onDelete }: ChatHistoryProps) {
  const [editing, setEditing] = useState<string | null>(null);
  const [title, setTitle] = useState('');
  const [menuId, setMenuId] = useState<string | null>(null);
  const startRename = (id: string) => {
    setEditing(id);
    setTitle(sessions.find((session) => session.id === id)?.title ?? '');
  };
  const refreshing = historyNeedsRefresh(sessions, activeRunning);
  useEffect(() => {
    if (!refreshing) return undefined;
    const timer = window.setInterval(onRefresh, PENDING_POLL_MS);
    return () => window.clearInterval(timer);
  }, [refreshing, onRefresh]);
  return (
    <div className="dock-scroll history-view">
      {sessions.length === 0 ? <p className="text-sm text-muted-foreground">No saved conversations yet.</p> : null}
      {sessions.map((session) => (
        <div key={session.id} className="history-row chat-beam group" data-active={activeId === session.id}
          data-menu={menuId === session.id || undefined}
          data-running={historyBeamRuns(session, activeId, activeRunning)}
          onContextMenu={(event) => { event.preventDefault(); setMenuId(session.id); }}>
          {editing === session.id ? (
            <form className="flex flex-1 py-1" onSubmit={(event) => {
              event.preventDefault();
              if (title.trim()) onRename(session.id, title);
              setEditing(null);
            }}>
              <Input aria-label="Conversation title" autoFocus value={title} className="h-8 text-sm"
                onChange={(event) => setTitle(event.target.value)}
                onBlur={() => setEditing(null)} onKeyDown={(event) => event.key === 'Escape' && setEditing(null)} />
            </form>
          ) : (
            <>
              <button type="button" title={session.title} onClick={() => onOpen(session.id)}
                className="min-w-0 flex-1 truncate bg-transparent py-1.5 text-left text-sm text-inherit outline-none focus-visible:underline">
                {session.title}
              </button>
              <HistoryMenu id={session.id} open={menuId === session.id}
                onOpenChange={(open) => setMenuId(open ? session.id : null)}
                onRename={startRename} onDelete={onDelete}
                trigger={
                  <button type="button" aria-label={`Actions for ${session.title}`}
                    className="rounded-sm px-1.5 py-0.5 text-muted-foreground opacity-0 hover:bg-card hover:text-foreground focus-visible:opacity-100 group-hover:opacity-100 group-focus-within:opacity-100 data-[state=open]:opacity-100">
                    ⋯
                  </button>
                } />
            </>
          )}
        </div>
      ))}
    </div>
  );
}
