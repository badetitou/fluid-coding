import { Badge } from '@/components/ui/badge';
import { ActivityRail } from './ActivityRail';
import type { ActivityRow as Row } from './model';
import { timeLabel } from './model';
import { cn } from '@/lib/utils';

interface ActivityRowProps {
  row: Row;
  railWidth: number;
}

/** One event: rail, agent name, verb sentence, object chip, and the quoted output when it failed. */
export function ActivityRow({ row, railWidth }: ActivityRowProps) {
  const failed = row.status === 'failed';
  return (
    <li className="flex min-w-0 gap-3">
      <ActivityRail lanes={row.lanes} width={railWidth} status={row.status} />
      <div className="min-w-0 flex-1 py-1.5 text-sm leading-6">
        <span className="font-semibold text-foreground [overflow-wrap:anywhere]">{row.agent}</span>{' '}
        <span className={cn('text-muted-foreground', failed && 'text-destructive')}>
          {row.verb}
          {failed ? ' (failed)' : row.status === 'running' ? ' (running)' : ''}
        </span>{' '}
        {row.object ? (
          <Badge variant="secondary" title={row.object} className="inline-block max-w-full truncate rounded-md align-middle font-mono">
            {row.object}
          </Badge>
        ) : null}
        {row.failure ? (
          <blockquote className="mt-1 mb-0 max-h-32 overflow-auto whitespace-pre-wrap border-l-2 border-destructive pl-3 text-xs text-destructive [overflow-wrap:anywhere]">
            {row.failure}
          </blockquote>
        ) : null}
      </div>
      {timeLabel(row.startMs) ? (
        <span className="shrink-0 py-1.5 text-xs leading-6 tabular-nums text-muted-foreground">{timeLabel(row.startMs)}</span>
      ) : null}
    </li>
  );
}
