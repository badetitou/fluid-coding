import { useTaskChats, type TaskChatsState } from '../hooks/useTaskChats';
import { chatStatusLabel, chatStatusTone } from '../lib/taskChats';

interface TaskChatsProps {
  taskKey: string;
}

/** The task panel's chat section: reads the chats through the server, renders their status. */
export function TaskChats({ taskKey }: TaskChatsProps) {
  return <ChatsSection state={useTaskChats(taskKey)} />;
}

interface ChatsSectionProps {
  state: TaskChatsState;
}

/** Pure rendering of the states. No chat is said plainly, so the user knows nothing worked on it. */
export function ChatsSection({ state }: ChatsSectionProps) {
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
          {state.chats.map((chat) => (
            <li key={chat.id} className="task-chat">
              <span className="task-chat-title" title={chat.title}>{chat.title}</span>
              <span className="chip" data-tone={chatStatusTone(chat.status)}>
                {chatStatusLabel(chat.status)}
              </span>
            </li>
          ))}
        </ul>
      ) : null}
    </section>
  );
}
