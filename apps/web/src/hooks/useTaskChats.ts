import { useEffect, useState } from 'react';
import type { TaskChat } from '@fluid-coding/contracts';
import { taskChats } from '../api/taskChats';
import { chatsPollMs } from '../lib/taskChats';

export type TaskChatsState =
  | { status: 'loading' }
  | { status: 'ready'; chats: TaskChat[] }
  | { status: 'error'; message: string };

/**
 * Reads the chats linked to one task and keeps them current: it re-reads on a timer (fast while a chat
 * runs), so a status change shows without a reload. A failed re-read keeps the last list on screen.
 */
export function useTaskChats(taskKey: string): TaskChatsState {
  const [state, setState] = useState<TaskChatsState>({ status: 'loading' });
  useEffect(() => {
    let active = true;
    let timer: number | undefined;
    setState({ status: 'loading' });
    const read = (): void => {
      taskChats(taskKey).then(
        (result) => {
          if (!active) return;
          setState({ status: 'ready', chats: result.chats });
          timer = window.setTimeout(read, chatsPollMs(result.chats.map((chat) => chat.status)));
        },
        (reason: unknown) => {
          if (!active) return;
          const message = reason instanceof Error ? reason.message : 'the chats could not be read';
          setState((current) => (current.status === 'ready' ? current : { status: 'error', message }));
          timer = window.setTimeout(read, chatsPollMs([]));
        },
      );
    };
    read();
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [taskKey]);
  return state;
}
