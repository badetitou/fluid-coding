import { useMemo } from 'react';
import { useSearchParams } from 'react-router-dom';
import { EmptyState } from '../../../components/EmptyState';
import { ViewShell } from '../../../components/view/ViewShell';
import { Badge } from '@/components/ui/badge';
import { ScrollArea } from '@/components/ui/scroll-area';
import { Skeleton } from '@/components/ui/skeleton';
import { ActivityRow } from './ActivityRow';
import { activityGroups, noTiming, sessionIdFromParams, sessionState, timeLabel } from './model';
import { useActivitySession } from './useActivitySession';

/** Lazy AI view: what the agents of one chat session did, per turn, with a rail for sub-agents. */
export default function ActivityPage() {
  const [params] = useSearchParams();
  const id = sessionIdFromParams(params);
  const { trace, pending, loading, error } = useActivitySession(id);
  const title = trace?.sessions[0]?.title ?? null;
  const groups = useMemo(() => (trace ? activityGroups(trace) : []), [trace]);
  const railWidth = Math.max(1, ...groups.flatMap((group) => group.rows.map((row) => row.depth + 1)));
  const state = sessionState(groups, pending);

  let body;
  if (!id) body = <EmptyState title="No session selected" detail="Open a chat session (ids in the address) to see its activity." />;
  else if (loading) body = <div role="status" aria-label="Loading activity" className="grid gap-2"><Skeleton className="h-6 w-2/3" /><Skeleton className="h-6 w-1/2" /><Skeleton className="h-6 w-3/4" /></div>;
  else if (error && !trace) body = <EmptyState role="alert" title="Activity could not load" detail={error} />;
  else if (groups.length === 0) body = <EmptyState title="No activity yet" detail="This session recorded no tool calls." />;
  else {
    body = (
      <ScrollArea className="max-h-[70vh]">
        <div className="grid gap-5 pr-3">
          {groups.map((group) => (
            <section key={group.id} aria-label={group.prompt || 'Turn'} className="min-w-0">
              <h3 className="m-0 mb-1 flex items-baseline justify-between gap-3 text-xs font-medium text-muted-foreground">
                <span className="line-clamp-2 min-w-0 [overflow-wrap:anywhere]">{group.prompt || 'Turn'}</span>
                {timeLabel(group.startMs) ? <span className="shrink-0 tabular-nums">{timeLabel(group.startMs)}</span> : null}
              </h3>
              <ol className="m-0 list-none p-0">
                {group.rows.map((row) => <ActivityRow key={row.id} row={row} railWidth={railWidth} />)}
              </ol>
            </section>
          ))}
        </div>
      </ScrollArea>
    );
  }

  return (
    <ViewShell
      busy={loading}
      summary={trace ? <><strong className="text-foreground">Activity</strong> {title}{noTiming(groups) ? <span className="ml-2 italic">· no timing recorded for this run</span> : null}</> : 'Activity'}
      actions={trace ? <Badge variant={state === 'Failed' ? 'destructive' : 'secondary'}>{state}</Badge> : null}
    >
      {error && trace ? <p role="alert" className="m-0 text-sm text-destructive">Refresh failed: {error}</p> : null}
      {body}
    </ViewShell>
  );
}
