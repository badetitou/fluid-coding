import type { ButtonHTMLAttributes, ReactElement } from 'react';
import type { TaskChat } from '@fluid-coding/contracts';
import { useTaskChats, type TaskChatsState } from '../hooks/useTaskChats';
import { announceConversationHandoff } from '../lib/agentEvents';
import { chatStatusLabel, chatStatusTone } from '../lib/taskChats';

interface TaskChatsProps {
  taskKey: string;
}

/** The task panel's chat section: reads the chats through the server, offers to open each in the dock. */
export function TaskChats({ taskKey }: TaskChatsProps) {
  return (
    <ChatsSection
      state={useTaskChats(taskKey)}
      onOpen={(id) => announceConversationHandoff({ conversationId: id })}
    />
  );
}

interface ChatsSectionProps {
  state: TaskChatsState;
  onOpen(id: string): void;
}

/** Pure rendering of the states. No chat is said plainly, so the user knows nothing worked on it. */
export function ChatsSection({ state, onOpen }: ChatsSectionProps) {
  return (
    <section className="task-chats" aria-label="Linked chats">
      <h3 className="task-detail-subtitle">Chats</h3>
      {state.status === 'loading' ? <p className="muted task-chats-note">Reading chats…</p> : null}
      {state.status === 'error' ? (
        <p className="task-chats-error" role="alert">Chats unavailable: {state.message}</p>
      ) : null}
      {state.status === 'ready' && state.chats.length === 0 ? (
        <p className="muted task-chats-note">No chat has worked on this issue yet.</p>
      ) : null}
      {state.status === 'ready' && state.chats.length > 0 ? (
        <ul className="task-chats-list" aria-live="polite" aria-label="Chats of this issue" tabIndex={0}>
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
    <li className="task-chat">
      <button type="button" className="task-chat-open" aria-label={`Open chat: ${chat.title}`}
        title={chat.title} onClick={() => onOpen(chat.id)}>
        <span className="task-chat-title">{chat.title}</span>
        <span className="chip" data-tone={chatStatusTone(chat.status)}>
          {chatStatusLabel(chat.status)}
        </span>
      </button>
    </li>
  );
}
