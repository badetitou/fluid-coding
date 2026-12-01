import type { NowChatCard } from '@fluid-coding/contracts';
import { cardArchiveLabel, cardOpenLabel, cardStatusLabel, beamRuns } from '../../pages/now/chatCards';
import { chatStatusTone } from '../../lib/taskChats';

interface NowChatCardItemProps {
  card: NowChatCard;
  onOpen(id: string): void;
  onArchive(id: string): void;
}

/** One chat parked on Now. A running chat turns a beam around its border; archiving hides the card only. */
export function NowChatCardItem({ card, onOpen, onArchive }: NowChatCardItemProps) {
  return (
    <div className="now-chat-card chat-beam" data-running={beamRuns(card)}>
      <div className="now-chat-card-body">
        <button type="button" className="now-chat-card-open" aria-label={cardOpenLabel(card)}
          onClick={() => onOpen(card.id)}>
          <span className="now-chat-card-title">{card.title}</span>
          <span className="now-chat-card-summary">{card.summary}</span>
          <span className="now-chat-card-meta">
            <span className="chip" data-tone={chatStatusTone(card.status)}>{cardStatusLabel(card)}</span>
            <code>{card.taskKey}</code>
          </span>
        </button>
        <button type="button" className="btn btn-small now-chat-card-archive" aria-label={cardArchiveLabel(card)}
          onClick={() => onArchive(card.id)}>
          Archive
        </button>
      </div>
    </div>
  );
}
