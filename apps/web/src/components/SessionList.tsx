import { Link } from 'react-router-dom';
import { analysisHref } from '../lib/analysisUrl';
import type { Session } from '../mock/data';
import type { PillTone } from './Pill';
import { Pill } from './Pill';

const statusTone: Record<Session['status'], PillTone> = {
  review: 'violet',
  applied: 'accent',
  watching: 'warn',
  idle: 'muted',
};

const providerTone = (provider: string): PillTone => {
  if (provider === 'claude-code') return 'violet';
  if (provider === 'opencode') return 'accent';
  return 'muted';
};

interface SessionListProps {
  sessions: Session[];
  compact?: boolean;
  selectedIds?: readonly string[];
  onToggle?(id: string): void;
  onDelete?(id: string): void;
}

export function SessionList({
  sessions,
  compact = false,
  selectedIds = [],
  onToggle,
  onDelete,
}: SessionListProps) {
  const selected = new Set(selectedIds);
  return (
    <ul className={`session-list${compact ? ' is-compact' : ''}`}>
      {sessions.map((session) => (
        <li key={session.id} className="session" data-status={session.status}>
          {onToggle ? (
            <label className="session-select">
              <input
                type="checkbox"
                checked={selected.has(session.id)}
                onChange={() => onToggle(session.id)}
                aria-label={`Select ${session.title} for analysis`}
              />
            </label>
          ) : null}
          <div className="session-top">
            <Pill tone={providerTone(session.provider)}>{session.provider}</Pill>
            <span className="session-model">{session.model ?? '—'}</span>
            <Pill tone={statusTone[session.status]}>{session.status}</Pill>
          </div>
          <Link className="session-title" to="/changes" title="Review this session's working tree">
            {session.title}
          </Link>
          {onToggle ? (
            <Link
              className="session-analyse text-link"
              to={analysisHref([session.id])}
            >
              Analyser
            </Link>
          ) : null}
          {onDelete ? (
            <button
              type="button"
              className="session-delete text-link"
              onClick={() => onDelete(session.id)}
              aria-label={`Delete ${session.title} from agent memory`}
            >
              Delete
            </button>
          ) : null}
          {!compact ? <p className="session-note">{session.note}</p> : null}
          <div className="session-stats">
            <span>{session.files} files</span>
            <span className="diff-add">+{session.additions ?? '—'}</span>
            <span className="diff-del">−{session.deletions ?? '—'}</span>
          </div>
        </li>
      ))}
    </ul>
  );
}
