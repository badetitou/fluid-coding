import { ChatHistoryPanelView } from './ChatHistoryPanelView';
import { useChatHistory } from './useChatHistory';

/** Stored chat conversations, each one forgettable, and a clear-all for the whole store. */
export function ChatHistoryPanel() {
  const history = useChatHistory();
  return (
    <ChatHistoryPanelView
      conversations={history.conversations}
      loading={history.loading}
      error={history.error}
      onDelete={(id) => void history.remove(id)}
      onClear={() => void history.clear()}
    />
  );
}
