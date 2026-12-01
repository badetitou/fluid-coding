import type { ReactNode } from 'react';
import { Link } from 'react-router-dom';
import type { Now } from '@fluid-coding/contracts';
import { reviewHref } from '../../layout/reviewScope';
import { confidencePercent } from '../../pages/now/model';
import { Panel } from '../Panel';
import { Icon } from '../Icon';

type Queue = Now['reviewQueue'];
type TagItem = Queue['proposedTags']['items'][number];
type TaskItem = Queue['inReviewTasks']['items'][number];

interface ReviewQueueCardProps {
  queue: Queue;
}

function plural(count: number, one: string, many: string): string {
  return `${count} ${count === 1 ? one : many}`;
}

/** "+N more" when the server capped the list below the full count. */
function MoreLine({ count, shown }: { count: number; shown: number }) {
  return count > shown ? <li className="now-more">+{count - shown} more</li> : null;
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
    <li className="now-queue-group">
      <details>
        <summary className="now-queue-summary">
          <span>{label}</span>
          <span className="now-queue-count">{count}</span>
        </summary>
        {children}
      </details>
      <Link className="text-link" to={to}>
        {linkLabel} <Icon name="arrow-right" size={12} />
      </Link>
    </li>
  );
}

function TagRow({ tag }: { tag: TagItem }) {
  const percent = confidencePercent(tag.confidence);
  return (
    <li className="now-queue-item">
      <span className="now-queue-target">{tag.targetName || tag.targetKey}</span>
      {percent === null ? null : (
        <span className="now-confidence">
          {percent}%
          <span className="now-bar" aria-hidden="true">
            <i style={{ width: `${percent}%` }} />
          </span>
        </span>
      )}
    </li>
  );
}

function TaskRow({ task }: { task: TaskItem }) {
  return (
    <li className="now-queue-item">
      <span className="now-queue-target">{task.key}</span>
      <span>{task.title}</span>
      <Link className="btn btn-small" to={reviewHref({ kind: 'task', value: task.key })}>
        Review
      </Link>
    </li>
  );
}

export function ReviewQueueCard({ queue }: ReviewQueueCardProps) {
  const { proposedTags, inReviewTasks } = queue;
  const title = (
    <>
      <span className="now-marker" aria-hidden="true">
        5
      </span>
      Review queue
    </>
  );

  if (proposedTags.count === 0 && inReviewTasks.count === 0) {
    return (
      <Panel className="now-queue" title={title}>
        <p className="now-queue-empty">Queue empty</p>
      </Panel>
    );
  }

  return (
    <Panel
      className="now-queue"
      title={title}
      subtitle={`${plural(proposedTags.count, 'proposed tag', 'proposed tags')} · ${inReviewTasks.count} in review`}
    >
      <ul className="now-queue-groups">
        <QueueRow label="Proposed tags" count={proposedTags.count} to="/tags" linkLabel="Open tags">
          <ul className="now-queue-list">
            {proposedTags.items.map((tag) => (
              <TagRow key={tag.id} tag={tag} />
            ))}
            <MoreLine count={proposedTags.count} shown={proposedTags.items.length} />
          </ul>
        </QueueRow>
        <QueueRow label="Tasks in review" count={inReviewTasks.count} to="/board" linkLabel="Open board">
          <ul className="now-queue-list">
            {inReviewTasks.items.map((task) => (
              <TaskRow key={task.key} task={task} />
            ))}
            <MoreLine count={inReviewTasks.count} shown={inReviewTasks.items.length} />
          </ul>
        </QueueRow>
      </ul>
    </Panel>
  );
}
