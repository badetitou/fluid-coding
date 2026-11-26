import { Panel } from '../../components/Panel';
import { Pill } from '../../components/Pill';
import { useChatHistory } from './useChatHistory';

/** Stored chat conversations, each one forgettable, and a clear-all for the whole store. */
export function ChatHistoryPanel() {
  const history = useChatHistory();
  return (
    <Panel
      title="Conversations"
      subtitle=".fluid-coding/sessions · stored on disk"
      actions={
        history.conversations.length > 0 ? (
          <button type="button" className="text-link session-clear" onClick={() => void history.clear()}>
            Clear all
          </button>
        ) : null
      }
      flush
    >
      {history.error ? <p className="task-error">{history.error}</p> : null}
      {history.loading ? <p className="panel-note">Loading conversations…</p> : null}
      {!history.loading && history.conversations.length === 0 ? (
        <p className="panel-note">No stored conversation.</p>
      ) : null}
      <ul className="session-list">
        {history.conversations.map((conversation) => (
          <li key={conversation.id} className="session">
            <div className="session-top">
              <Pill tone="muted">{conversation.agent}</Pill>
              <span className="session-model">{conversation.turnCount} turns</span>
            </div>
            <span className="session-title">{conversation.title}</span>
            <button
              type="button"
              className="session-delete text-link"
              onClick={() => void history.remove(conversation.id)}
              aria-label={`Delete conversation ${conversation.title}`}
            >
              Delete
            </button>
          </li>
        ))}
      </ul>
    </Panel>
  );
}
