import type { ButtonHTMLAttributes, ReactElement } from 'react';
import type { TaskChat } from '@fluid-coding/contracts';
import { useTaskChats, type TaskChatsState } from '../hooks/useTaskChats';
import { announceConversationHandoff } from '../lib/agentEvents';
import { chatStatusLabel, chatStatusTone } from '../lib/taskChats';
import { CircleAlert } from 'lucide-react';
import { Alert, AlertDescription } from './ui/alert';
import { Badge } from './ui/badge';
import { Button } from './ui/button';
import { Skeleton } from './ui/skeleton';
import { TaskSectionTitle } from './TaskSectionTitle';
import { toneText } from './taskTone';

interface TaskChatsProps {
  taskKey: string;
}

/** The task panel's chat section: reads the chats through the server and offers to open each. */
export function TaskChats({ taskKey }: TaskChatsProps) {
  const { state } = useTaskChats(taskKey);
  return <ChatsSection state={state} onOpen={(id) => announceConversationHandoff({ conversationId: id })} />;
}

interface ChatsSectionProps {
  state: TaskChatsState;
  onOpen(id: string): void;
}

/** Pure rendering of the states. No chat is said plainly, so the user knows nothing worked on it. */
export function ChatsSection({ state, onOpen }: ChatsSectionProps) {
  return (
    <section aria-label="Linked chats">
      <TaskSectionTitle>Chats</TaskSectionTitle>
      {state.status === 'loading' ? (
        <div className="grid gap-1" role="status" aria-label="Reading chats">
          <Skeleton className="h-7" />
          <Skeleton className="h-7 w-2/3" />
          <span className="text-sm text-muted-foreground">Reading chats…</span>
        </div>
      ) : null}
      {state.status === 'error' ? (
        <Alert variant="destructive" className="px-3 py-2">
          <CircleAlert />
          <AlertDescription>Chats unavailable: {state.message}</AlertDescription>
        </Alert>
      ) : null}
      {state.status === 'ready' && state.chats.length === 0 ? (
        <p className="text-sm text-muted-foreground">No chat has worked on this issue yet.</p>
      ) : null}
      {state.status === 'ready' && state.chats.length > 0 ? (
        <ul className="grid max-h-60 gap-1 overflow-y-auto" aria-live="polite" aria-label="Chats of this issue">
          {state.chats.map((chat) => <ChatRow key={chat.id} chat={chat} onOpen={onOpen} />)}
        </ul>
      ) : null}
    </section>
  );
}

interface ChatRowProps {
  chat: TaskChat;
  onOpen(id: string): void;
}

/** One chat is a button: its accessible name carries the title, its status stays visible as is. */
export function ChatRow({ chat, onOpen }: ChatRowProps): ReactElement<ButtonHTMLAttributes<HTMLButtonElement>> {
  return (
    <li className="flex min-w-0 items-center">
      <Button
        variant="secondary"
        className="h-auto min-w-0 flex-1 justify-between gap-2 px-2.5 py-1.5 text-left text-sm font-normal"
        aria-label={`Open chat: ${chat.title}`}
        title={chat.title}
        onClick={() => onOpen(chat.id)}
      >
        <span className="min-w-0 truncate">{chat.title}</span>
        <Badge variant="outline" className={toneText[chatStatusTone(chat.status)]} data-tone={chatStatusTone(chat.status)}>
          {chatStatusLabel(chat.status)}
        </Badge>
      </Button>
    </li>
  );
}
