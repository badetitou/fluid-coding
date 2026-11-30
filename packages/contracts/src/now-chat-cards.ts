import { z } from 'zod';
import { taskChatStatusSchema } from './task-chats';

/** A chat sent back to Now, shown as a card under the task bar. Mirrors `NowChatCard` in `fluid-core`. */
export const nowChatCardSchema = z.object({
  id: z.string().min(1),
  title: z.string(),
  summary: z.string(),
  status: taskChatStatusSchema,
  taskKey: z.string(),
  agent: z.string(),
  updatedAt: z.string(),
  parkedAt: z.string(),
});
export type NowChatCard = z.infer<typeof nowChatCardSchema>;

/** `GET /api/chat/back-to-now`, most recently parked first. No card is an empty list, not an error. */
export const nowChatCardsSchema = z.object({ cards: z.array(nowChatCardSchema).default([]) });
export type NowChatCards = z.infer<typeof nowChatCardsSchema>;
