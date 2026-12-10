import type { ReactNode } from 'react';
import { Link } from 'react-router-dom';
import type { Now } from '@fluid-coding/contracts';
import { reviewHref } from '../../layout/reviewScope';
import { ArrowRight, ChevronRight } from 'lucide-react';
import { Button } from '../ui/button';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '../ui/collapsible';

type Queue = Now['reviewQueue'];
type TaskItem = Queue['inReviewTasks']['items'][number];

interface QueueRowsProps {
  queue: Queue;
}

/** "+N more" when the server capped the list below the full count. */
function MoreLine({ count, shown }: { count: number; shown: number }) {
  return count > shown ? <li className="pt-1 text-sm text-muted-foreground">+{count - shown} more</li> : null;
}

function QueueRow({
  label,
  count,
  to,
  linkLabel,
  children,
}: {
  label: string;
  count: number;
  to: string;
  linkLabel: string;
  children: ReactNode;
}) {
  return (
    <li className="grid min-w-0 grid-cols-[minmax(0,1fr)_auto] items-start gap-x-3 gap-y-1">
      <Collapsible className="group/queue min-w-0">
        <CollapsibleTrigger className="flex w-full cursor-pointer items-center justify-between gap-2.5 rounded-sm py-1.5 text-base font-semibold outline-none focus-visible:ring-2 focus-visible:ring-ring">
          <span>{label}</span>
          <span className="ml-auto text-sm font-normal text-muted-foreground">{count}</span>
          <ChevronRight className="size-4 text-muted-foreground transition-transform group-data-[state=open]/queue:rotate-90 motion-reduce:transition-none" aria-hidden="true" />
        </CollapsibleTrigger>
        <CollapsibleContent>{children}</CollapsibleContent>
      </Collapsible>
      <Button asChild variant="link" size="sm">
        <Link to={to}>
          {linkLabel} <ArrowRight />
        </Link>
      </Button>
    </li>
  );
}

function TaskRow({ task }: { task: TaskItem }) {
  return (
    <li className="flex min-w-0 items-center justify-between gap-2.5 border-t border-line-soft py-1.5 text-sm">
      <span className="font-mono [overflow-wrap:anywhere]">{task.key}</span>
      <span className="min-w-0 flex-1 [overflow-wrap:anywhere]">{task.title}</span>
      <Button asChild variant="outline" size="sm">
        <Link to={reviewHref({ kind: 'task', value: task.key })}>Review</Link>
      </Button>
    </li>
  );
}

/** Tasks in review as counted, expandable rows. Zero-count rows are left out. */
export function QueueRows({ queue }: QueueRowsProps) {
  const { inReviewTasks } = queue;
  if (inReviewTasks.count === 0) return null;
  return (
    <ul className="flex flex-col gap-1.5">
      {inReviewTasks.count > 0 ? (
        <QueueRow label="Tasks in review" count={inReviewTasks.count} to="/tasks" linkLabel="Open tasks">
          <ul className="flex flex-col pb-1.5">
            {inReviewTasks.items.map((task) => (
              <TaskRow key={task.key} task={task} />
            ))}
            <MoreLine count={inReviewTasks.count} shown={inReviewTasks.items.length} />
          </ul>
        </QueueRow>
      ) : null}
    </ul>
  );
}
