import type { ChatSessionSummary } from '@fluid-coding/contracts';
import { Panel } from '../../components/Panel';
import { Pill } from '../../components/Pill';
import { activeRunningConversationId } from './chatHistoryModel';
import '../../styles/chat-beam.css';

export interface ChatHistoryPanelViewProps {
  conversations: ChatSessionSummary[];
  loading: boolean;
  error: string | null;
  onDelete(id: string): void;
  onClear(): void;
}

/** Management-only view: Delete and Clear all, with a beam around the one conversation still writing. */
export function ChatHistoryPanelView({
  conversations,
  loading,
  error,
  onDelete,
  onClear,
}: ChatHistoryPanelViewProps) {
  const runningId = activeRunningConversationId(conversations);
  return (
    <Panel
      title="Conversations"
      subtitle=".fluid-coding/sessions · stored on disk"
      actions={
        conversations.length > 0 ? (
          <button type="button" className="text-link session-clear" onClick={onClear}>
            Clear all
          </button>
        ) : null
      }
      flush
    >
      {error ? <p className="task-error">{error}</p> : null}
      {loading ? <p className="panel-note">Loading conversations…</p> : null}
      {!loading && conversations.length === 0 ? (
        <p className="panel-note">No stored conversation.</p>
      ) : null}
      <ul className="session-list">
        {conversations.map((conversation) => {
          const running = conversation.id === runningId;
          return (
            <li
              key={conversation.id}
              className={running ? 'session chat-beam' : 'session'}
              data-running={running ? 'true' : undefined}
            >
              <div className="session-body">
                <div className="session-top">
                  <Pill tone="muted">{conversation.agent}</Pill>
                  <span className="session-model">{conversation.turnCount} turns</span>
                </div>
                <span className="session-title">{conversation.title}</span>
                <button
                  type="button"
                  className="session-delete text-link"
                  onClick={() => onDelete(conversation.id)}
                  aria-label={`Delete conversation ${conversation.title}`}
                >
                  Delete
                </button>
              </div>
            </li>
          );
        })}
      </ul>
    </Panel>
  );
}
