import type { NowChatCard } from '@fluid-coding/contracts';
import { chatStatusLabel } from '../../lib/taskChats';

// Pure labels and rules for the chat cards parked on Now. The card's facts come from the server.

/** The beam frames a card only while its chat is writing its answer. */
export const beamRuns = (card: NowChatCard): boolean => card.status === 'running';

export const cardsHeading = (count: number): string =>
  count === 1 ? '1 chat on Now' : `${count} chats on Now`;

export const cardStatusLabel = (card: NowChatCard): string => chatStatusLabel(card.status);

/** Assistive names carry the title and the state; the summary is read as the card's text. */
export const cardOpenLabel = (card: NowChatCard): string =>
  `Open chat: ${card.title} (${chatStatusLabel(card.status)})`;

export const cardArchiveLabel = (card: NowChatCard): string => `Archive card: ${card.title}`;
