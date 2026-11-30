import type { LinkedPullRequest } from '@fluid-coding/contracts';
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
  return (
    <li className="task-pr">
      <div className="task-pr-head">
        <a className="brief-link task-pr-title" href={pr.url} target="_blank" rel="noreferrer">
          #{pr.number} {pr.title} ↗
        </a>
        <span className="chip" data-tone={requestStateTone(pr)}>
          {requestStateLabel(pr)}
        </span>
      </div>
      <p className="task-pr-checks" data-tone={checksTone(checks.state)}>
        {checksLabel(checks.state)}
      </p>
      {checks.items.length > 0 ? (
        <ul className="task-check-list">
          {checks.items.map((item, index) => (
            <li key={`${index}:${item.name}`} data-tone={checkStatusTone(item.status)}>
              {item.url ? (
                <a className="text-link" href={item.url} target="_blank" rel="noreferrer">
                  {item.name}
                </a>
              ) : (
                <span>{item.name}</span>
              )}
              <span className="task-check-status">{checkStatusLabel(item.status)}</span>
            </li>
          ))}
        </ul>
      ) : null}
      {pr.conflicting ? <MergeConflictFixButton taskKey={taskKey} /> : null}
    </li>
  );
}
