import { useState } from 'react';
import { Link } from 'react-router-dom';
import type { ChatSessionSummary } from '@fluid-coding/contracts';
import { analysisHref } from '../../lib/analysisUrl';
import { Icon } from '../Icon';
import { historyBeamRuns } from './historyModel';
import '../../styles/chat-beam.css';

interface ChatHistoryProps {
  sessions: ChatSessionSummary[];
  activeId: string | null;
  /** The active conversation has a turn in flight (busy or still pending). */
  running: boolean;
  onOpen(id: string): void;
  onRename(id: string, title: string): void;
  onDelete(id: string): void;
}

export function ChatHistory({ sessions, activeId, running, onOpen, onRename, onDelete }: ChatHistoryProps) {
  const [editing, setEditing] = useState<string | null>(null);
  const [title, setTitle] = useState('');
  const [confirmDelete, setConfirmDelete] = useState<string | null>(null);
  return (
    <div className="dock-scroll history-view">
      <div className="history-head"><strong>Conversations</strong><span>{sessions.length} saved locally</span></div>
      {sessions.length === 0 ? <p className="history-empty">No saved conversations yet.</p> : null}
      {sessions.map((session) => (
        <article key={session.id} className="history-item chat-beam" data-active={activeId === session.id}
          data-running={historyBeamRuns(session.id, activeId, running)}>
          <button type="button" className="history-open" onClick={() => onOpen(session.id)}>
            <span className="history-icon"><Icon name="sparkle" size={14} /></span><span><strong>{session.title}</strong>
              <small>{session.turnCount} turn{session.turnCount === 1 ? '' : 's'} · {session.agent}</small></span>
          </button>
          {editing === session.id ? <form className="history-edit" onSubmit={(event) => {
            event.preventDefault(); onRename(session.id, title); setEditing(null);
          }}><input aria-label="Conversation title" value={title} onChange={(event) => setTitle(event.target.value)} />
            <button type="submit" disabled={!title.trim()}>Save</button></form> : null}
          <div className="history-actions">
            <Link className="history-analyse" to={analysisHref([session.id])}>Analyze</Link>
            <button type="button" onClick={() => { setEditing(session.id); setTitle(session.title); }}>Rename</button>
            {confirmDelete === session.id ? <><span>Delete?</span>
              <button type="button" className="is-danger" onClick={() => { onDelete(session.id); setConfirmDelete(null); }}>Confirm</button>
              <button type="button" onClick={() => setConfirmDelete(null)}>Cancel</button></> :
              <button type="button" onClick={() => setConfirmDelete(session.id)}>Delete</button>}
          </div>
        </article>
      ))}
    </div>
  );
}
