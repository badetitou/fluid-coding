import type { NowChatCard } from '@fluid-coding/contracts';
import { cardsHeading } from '../../pages/now/chatCards';
import { NowChatCardItem } from './NowChatCard';
import '../../styles/chat-beam.css';
import '../../styles/now-chat-cards.css';

interface NowChatCardsProps {
  cards: NowChatCard[];
  error: string | null;
  onOpen(id: string): void;
  onArchive(id: string): void;
}

/** The cards of the chats sent back to Now, stacked under the task bar. Nothing renders when there are none. */
export function NowChatCards({ cards, error, onOpen, onArchive }: NowChatCardsProps) {
  if (cards.length === 0 && error === null) return null;
  return (
    <section className="now-chat-cards" aria-label="Chats parked on Now">
      {error ? <p className="now-chat-cards-error" role="alert">Chats on Now: {error}</p> : null}
      {cards.length > 0 ? (
        <>
          <h3 className="now-chat-cards-heading">{cardsHeading(cards.length)}</h3>
          <ul className="now-chat-card-list">
            {cards.map((card) => (
              <li key={card.id}>
                <NowChatCardItem card={card} onOpen={onOpen} onArchive={onArchive} />
              </li>
            ))}
          </ul>
        </>
      ) : null}
    </section>
  );
}
