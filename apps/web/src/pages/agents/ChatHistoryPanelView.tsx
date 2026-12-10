import type { ChatSessionSummary } from '@fluid-coding/contracts';
import { Button } from '@/components/ui/button';
import { Skeleton } from '@/components/ui/skeleton';
import { cn } from '@/lib/utils';
import { Panel } from '../../components/Panel';
import { Pill } from '../../components/Pill';
import '../../styles/chat-beam.css';

interface ChatHistoryPanelViewProps {
  conversations: ChatSessionSummary[];
  loading: boolean;
  error: string | null;
  onDelete(id: string): void;
  onClear(): void;
}

/** Management-only view: Delete and Clear all, with a beam around every conversation still writing. */
export function ChatHistoryPanelView({
  conversations,
  loading,
  error,
  onDelete,
  onClear,
}: ChatHistoryPanelViewProps) {
  return (
    <Panel
      title="Conversations"
      subtitle=".fluid-coding/sessions · stored on disk"
      actions={
        conversations.length > 0 ? (
          <Button type="button" variant="link" size="sm" onClick={onClear}>
            Clear all
          </Button>
        ) : null
      }
      flush
    >
      {error ? <p className="m-0 px-3.5 py-2 text-sm text-destructive" role="alert">{error}</p> : null}
      {loading ? <div className="grid gap-2 p-3" role="status">
          <span className="sr-only">Loading conversations…</span>
          <Skeleton className="h-12 w-full" />
        </div> : null}
      {!loading && conversations.length === 0 ? (
        <p className="m-0 px-3.5 py-3 text-sm text-muted-foreground">No stored conversation.</p>
      ) : null}
      <ul className="m-0 grid list-none gap-2 p-3">
        {conversations.map((conversation) => {
          const running = conversation.running;
          return (
            <li
              key={conversation.id}
              className={cn(
                'rounded-lg border bg-card',
                running && 'chat-beam border-transparent p-0.5',
              )}
              data-running={running ? 'true' : undefined}
            >
              <div
                className={cn(
                  'grid min-w-0 gap-1.5 px-2.5 py-2',
                  running && 'rounded-md border-l-[3px] border-l-primary bg-card',
                )}
              >
                <div className="flex items-center gap-2">
                  <Pill tone="muted">{conversation.agent}</Pill>
                  <span className="text-xs text-muted-foreground">{conversation.turnCount} turns</span>
                </div>
                <span className="break-words font-medium">{conversation.title}</span>
                <Button
                  type="button"
                  variant="link"
                  size="xs"
                  className="justify-self-start px-0"
                  onClick={() => onDelete(conversation.id)}
                  aria-label={`Delete conversation ${conversation.title}`}
                >
                  Delete
                </Button>
              </div>
            </li>
          );
        })}
      </ul>
    </Panel>
  );
}
