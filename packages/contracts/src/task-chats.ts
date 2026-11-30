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
  /** True while the chat is a Now card that is not archived (Back to now). Mirrors `on_now` in Rust. */
  onNow: z.boolean().default(false),
});
export type TaskChat = z.infer<typeof taskChatSchema>;

/** `GET /api/tasks/{key}/chats`, newest first. No chat is an empty list, not an error. */
export const taskChatsSchema = z.object({ chats: z.array(taskChatSchema).default([]) });
export type TaskChats = z.infer<typeof taskChatsSchema>;
