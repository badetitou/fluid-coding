import { Link } from 'react-router-dom';
import { analysisHref } from '../lib/analysisUrl';
import type { Session } from '../mock/data';
import type { PillTone } from './Pill';
import { Pill } from './Pill';
import { cn } from '@/lib/utils';
import { Button } from './ui/button';
import { Checkbox } from './ui/checkbox';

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

const statusEdge: Record<Session['status'], string> = {
  review: 'border-l-info',
  applied: 'border-l-primary',
  watching: 'border-l-warning',
  idle: 'border-l-muted-foreground',
};

export function SessionList({
  sessions,
  compact = false,
  selectedIds = [],
  onToggle,
  onDelete,
}: SessionListProps) {
  const selected = new Set(selectedIds);
  return (
    <ul className="grid gap-2" data-compact={compact}>
      {sessions.map((session) => (
        <li
          key={session.id}
          data-status={session.status}
          className={cn('grid min-w-0 gap-1.5 rounded-md border border-l-[3px] bg-card px-3 py-2.5', statusEdge[session.status])}
        >
          <div className="flex flex-wrap items-center gap-2">
            {onToggle ? (
              <Checkbox
                checked={selected.has(session.id)}
                onCheckedChange={() => onToggle(session.id)}
                aria-label={`Select ${session.title} for analysis`}
              />
            ) : null}
            <Pill tone={providerTone(session.provider)}>{session.provider}</Pill>
            <span className="ml-auto text-sm text-muted-foreground">{session.model ?? '—'}</span>
            <Pill tone={statusTone[session.status]}>{session.status}</Pill>
          </div>
          <Link
            className="rounded-sm text-base font-semibold outline-none hover:text-primary focus-visible:ring-2 focus-visible:ring-ring [overflow-wrap:anywhere]"
            to="/changes"
            title="Review this session's working tree"
          >
            {session.title}
          </Link>
          {!compact ? <p className="text-sm text-muted-foreground">{session.note}</p> : null}
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-sm text-muted-foreground">
            <span>{session.files} files</span>
            <span className="text-success">+{session.additions ?? '—'}</span>
            <span className="text-destructive">−{session.deletions ?? '—'}</span>
            <span className="ml-auto flex items-center gap-1">
              {onToggle ? (
                <Button asChild variant="link" size="xs">
                  <Link to={analysisHref([session.id])}>Analyze</Link>
                </Button>
              ) : null}
              {onDelete ? (
                <Button
                  variant="ghost"
                  size="xs"
                  className="text-muted-foreground hover:text-destructive"
                  onClick={() => onDelete(session.id)}
                  aria-label={`Delete ${session.title} from agent memory`}
                >
                  Delete
                </Button>
              ) : null}
            </span>
          </div>
        </li>
      ))}
    </ul>
  );
}
