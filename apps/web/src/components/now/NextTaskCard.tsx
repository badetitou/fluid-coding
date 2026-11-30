import { Link } from 'react-router-dom';
import type { Now } from '@fluid-coding/contracts';
import { Panel } from '../Panel';
import { Pill } from '../Pill';
import { Icon } from '../Icon';

type NextTask = NonNullable<Now['nextTask']>;

interface NextTaskCardProps {
  task: NextTask | null;
  /** True when no task is in progress: the start action becomes the primary one. */
  promote: boolean;
  starting: boolean;
  startDisabledReason: string | null;
  onStart: (key: string) => void;
}

const TITLE = (
  <>
    <span className="now-marker">3</span>
    Next task
  </>
);

export function NextTaskCard({
  task,
  promote,
  starting,
  startDisabledReason,
  onStart,
}: NextTaskCardProps) {
  if (!task) {
    return (
      <Panel title={TITLE} className="now-next-task now-empty">
        <p className="now-empty-text">Nothing in todo.</p>
        <div className="now-actions">
          <Link to="/tasks" className="btn btn-small">
            New task
          </Link>
        </div>
      </Panel>
    );
  }

  const disabled = starting || startDisabledReason !== null;

  return (
    <Panel
      title={TITLE}
      className="now-next-task"
      actions={<Pill>todo</Pill>}
    >
      <div className="now-task-head">
        <code className="now-task-key">{task.key}</code>
        <p className="now-task-title">{task.title}</p>
      </div>
      <div className="now-task-meta">
        {task.milestone ? <span className="muted">milestone {task.milestone}</span> : null}
        {task.labels.map((label) => (
          <Pill key={label}>{label}</Pill>
        ))}
      </div>
      {task.bodyExcerpt ? <p className="now-excerpt muted">{task.bodyExcerpt}</p> : null}
      {task.moreTodo > 0 ? (
        <p className="now-more muted">{task.moreTodo} more todo</p>
      ) : null}
      <div className="now-actions">
        <button
          type="button"
          className={promote ? 'btn btn-primary' : 'btn'}
          disabled={disabled}
          title={startDisabledReason ?? undefined}
          onClick={() => onStart(task.key)}
        >
          {starting ? 'Starting…' : 'Start work'}
        </button>
        <Link to="/tasks" className="text-link">
          Open in board <Icon name="arrow-right" size={12} />
        </Link>
      </div>
    </Panel>
  );
}
