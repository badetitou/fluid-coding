import { useCallback, useEffect, useState } from 'react';
import type { NowChatCard } from '@fluid-coding/contracts';
import { archiveNowChatCard, nowChatCards } from '../api/nowChatCards';
import { chatsPollMs } from '../lib/taskChats';

export interface NowChatCardsState {
  cards: NowChatCard[];
  error: string | null;
  archive(id: string): void;
}

/**
 * The chats parked on Now, re-read on a timer (fast while one runs). Archiving hides a card at once and
 * re-reads, so a refused archive brings the card back with the error. A failed read keeps the last cards.
 */
export function useNowChatCards(): NowChatCardsState {
  const [cards, setCards] = useState<NowChatCard[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [revision, setRevision] = useState(0);

  useEffect(() => {
    let active = true;
    let timer: number | undefined;
    const read = (): void => {
      nowChatCards().then(
        (result) => {
          if (!active) return;
          setCards(result.cards);
          setError(null);
          timer = window.setTimeout(read, chatsPollMs(result.cards.map((card) => card.status)));
        },
        (reason: unknown) => {
          if (!active) return;
          setError(reason instanceof Error ? reason.message : 'the cards could not be read');
          timer = window.setTimeout(read, chatsPollMs([]));
        },
      );
    };
    read();
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [revision]);

  const archive = useCallback((id: string): void => {
    setCards((current) => current.filter((card) => card.id !== id));
    archiveNowChatCard(id).then(
      () => setRevision((value) => value + 1),
      (reason: unknown) => {
        setError(reason instanceof Error ? reason.message : 'the card could not be archived');
        setRevision((value) => value + 1);
      },
    );
  }, []);

  return { cards, error, archive };
}
