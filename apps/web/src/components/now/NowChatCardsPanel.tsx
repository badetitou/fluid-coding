import { useNowChatCards } from '../../hooks/useNowChatCards';
import { NowChatCards } from './NowChatCards';

interface NowChatCardsPanelProps {
  onOpen(id: string): void;
}

/** Reads the parked chats and renders their cards under the Home task bar. */
export function NowChatCardsPanel({ onOpen }: NowChatCardsPanelProps) {
  const { cards, error, archive } = useNowChatCards();
  return <NowChatCards cards={cards} error={error} onOpen={onOpen} onArchive={archive} />;
}
