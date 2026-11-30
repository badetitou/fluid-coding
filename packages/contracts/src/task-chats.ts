import { z } from 'zod';

/** Mirrors `TaskChatStatus` in `fluid-core`: computed by the backend from the chat's last turn. */
export const taskChatStatusSchema = z.enum(['running', 'finished', 'failed']);
export type TaskChatStatus = z.infer<typeof taskChatStatusSchema>;

export const taskChatSchema = z.object({
  id: z.string().min(1),
  title: z.string(),
  status: taskChatStatusSchema,
  updatedAt: z.string(),
  agent: z.string(),
  turnCount: z.number().int().nonnegative(),
});
export type TaskChat = z.infer<typeof taskChatSchema>;

/** `GET /api/tasks/{key}/chats`, newest first. No chat is an empty list, not an error. */
export const taskChatsSchema = z.object({ chats: z.array(taskChatSchema).default([]) });
export type TaskChats = z.infer<typeof taskChatsSchema>;
