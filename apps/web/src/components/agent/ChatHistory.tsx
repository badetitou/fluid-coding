import { useEffect, useState } from 'react';
import type { ChatSessionSummary } from '@fluid-coding/contracts';
import { HistoryMenu, type HistoryMenuState } from './HistoryMenu';
import { historyBeamRuns, historyNeedsRefresh } from './historyModel';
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

/** Plain list of conversation titles; actions live in a hover "⋯" button and the right-click menu. */
export function ChatHistory({ sessions, activeId, activeRunning, onRefresh, onOpen, onRename, onDelete }: ChatHistoryProps) {
  const [editing, setEditing] = useState<string | null>(null);
  const [title, setTitle] = useState('');
  const [menu, setMenu] = useState<HistoryMenuState | null>(null);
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
      {sessions.length === 0 ? <p className="history-empty">No saved conversations yet.</p> : null}
      {sessions.map((session) => (
        <div key={session.id} className="history-row chat-beam" data-active={activeId === session.id}
          data-menu={menu?.id === session.id || undefined}
          data-running={historyBeamRuns(session, activeId, activeRunning)}
          onContextMenu={(event) => { event.preventDefault(); setMenu({ id: session.id, x: event.clientX, y: event.clientY }); }}>
          {editing === session.id ? (
            <form className="history-edit" onSubmit={(event) => {
              event.preventDefault();
              if (title.trim()) onRename(session.id, title);
              setEditing(null);
            }}>
              <input aria-label="Conversation title" autoFocus value={title} onChange={(event) => setTitle(event.target.value)}
                onBlur={() => setEditing(null)} onKeyDown={(event) => event.key === 'Escape' && setEditing(null)} />
            </form>
          ) : (
            <>
              <button type="button" className="history-open" title={session.title} onClick={() => onOpen(session.id)}>
                {session.title}
              </button>
              <button type="button" className="history-more" aria-label={`Actions for ${session.title}`} aria-haspopup="menu"
                onClick={(event) => {
                  const box = event.currentTarget.getBoundingClientRect();
                  setMenu({ id: session.id, x: box.right - 140, y: box.bottom + 2 });
                }}>⋯</button>
            </>
          )}
        </div>
      ))}
      {menu ? <HistoryMenu menu={menu} onRename={startRename} onDelete={onDelete} onClose={() => setMenu(null)} /> : null}
    </div>
  );
}
