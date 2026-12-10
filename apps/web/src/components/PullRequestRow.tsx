import type { LinkedPullRequest } from '@fluid-coding/contracts';
import { ExternalLink } from 'lucide-react';
import { cn } from '@/lib/utils';
import { Badge } from './ui/badge';
import { toneText } from './taskTone';
import { MergeConflictFixButton } from './MergeConflictFixButton';
import {
  checkStatusLabel,
  checkStatusTone,
  checksLabel,
  checksTone,
  requestStateLabel,
  requestStateTone,
} from '../lib/taskPullRequests';

interface PullRequestRowProps {
  taskKey: string;
  pr: LinkedPullRequest;
}

/** One linked request: its number, title and state, the aggregated checks, then each check. */
export function PullRequestRow({ taskKey, pr }: PullRequestRowProps) {
  const { checks } = pr;
  const requestTone = requestStateTone(pr);
  return (
    <li className="grid gap-1.5 rounded-sm bg-background/60 px-2.5 py-2">
      <div className="flex min-w-0 items-center justify-between gap-2">
        <a className="inline-flex min-w-0 items-center gap-1 text-sm font-semibold text-primary hover:underline" href={pr.url} target="_blank" rel="noreferrer">
          <span className="truncate">#{pr.number} {pr.title}</span>
          <ExternalLink className="size-3 shrink-0" aria-hidden="true" />
        </a>
        <Badge variant="outline" className={cn('font-normal', toneText[requestTone])} data-tone={requestTone}>
          {requestStateLabel(pr)}
        </Badge>
      </div>
      <p className={cn('text-sm', toneText[checksTone(checks.state)])} data-tone={checksTone(checks.state)}>
        {checksLabel(checks.state)}
      </p>
      {checks.items.length > 0 ? (
        <ul className="grid gap-0.5 text-sm">
          {checks.items.map((item, index) => (
            <li key={`${index}:${item.name}`} className="flex min-w-0 items-center justify-between gap-2" data-tone={checkStatusTone(item.status)}>
              {item.url ? (
                <a className="min-w-0 truncate font-semibold text-primary hover:underline" href={item.url} target="_blank" rel="noreferrer">
                  {item.name}
                </a>
              ) : (
                <span className="min-w-0 truncate">{item.name}</span>
              )}
              <span className={cn('shrink-0', toneText[checkStatusTone(item.status)])}>{checkStatusLabel(item.status)}</span>
            </li>
          ))}
        </ul>
      ) : null}
      {pr.conflicting ? <MergeConflictFixButton taskKey={taskKey} /> : null}
    </li>
  );
}
