import { nowChatCardsSchema, type NowChatCards } from '@fluid-coding/contracts';
import { apiMode, getJson, sendJson } from './client';

/** Chats sent back to Now, most recently parked first. Mock mode keeps none. */
export function nowChatCards(): Promise<NowChatCards> {
  if (apiMode === 'mock') return Promise.resolve({ cards: [] });
  return getJson<unknown>('/chat/back-to-now').then((value) => nowChatCardsSchema.parse(value));
}

/** Sends a chat back to Now. Parking an archived chat shows its card again. */
export function parkChatOnNow(id: string): Promise<unknown> {
  if (apiMode === 'mock') return Promise.resolve({});
  return sendJson<unknown>(`/chat/sessions/${encodeURIComponent(id)}/back-to-now`, 'POST', {});
}

/** Hides a Now card. The chat itself stays stored and reachable from its task. */
export function archiveNowChatCard(id: string): Promise<unknown> {
  if (apiMode === 'mock') return Promise.resolve({});
  return sendJson<unknown>(`/chat/sessions/${encodeURIComponent(id)}/back-to-now/archive`, 'POST', {});
}
