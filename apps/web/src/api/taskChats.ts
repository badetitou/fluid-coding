import { taskChatsSchema, taskPath, type TaskChats } from '@fluid-coding/contracts';
import { apiMode, getJson } from './client';

/** Chats linked to a task with their status. Mock mode keeps no linked chat. */
export function taskChats(key: string): Promise<TaskChats> {
  if (apiMode === 'mock') return Promise.resolve({ chats: [] });
  return getJson<unknown>(`/tasks/${taskPath(key)}/chats`).then((value) => taskChatsSchema.parse(value));
}
