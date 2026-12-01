import { Link } from 'react-router-dom';
import type { Now } from '@fluid-coding/contracts';
import { Panel } from '../Panel';
import { Pill } from '../Pill';
import { Icon } from '../Icon';
import { Fold } from './Fold';

type NextTask = NonNullable<Now['nextTask']>;

interface NextBlockProps {
  task: NextTask | null;
  /** True when no task is in progress: the start action becomes the primary one. */
  promote: boolean;
  starting: boolean;
  startDisabledReason: string | null;
  onStart: (key: string) => void;
}

/** Block 3: the next todo task with Start work; folds to a line with New task when todo is empty. */
export function NextBlock({ task, promote, starting, startDisabledReason, onStart }: NextBlockProps) {
  if (!task) {
    return (
      <Fold
        title="Next"
        text="Nothing in todo."
        action={
          <Link to="/tasks" className="text-link">
            New task
          </Link>
        }
      />
    );
  }
  const disabled = starting || startDisabledReason !== null;
  return (
    <Panel title="Next" className="now-block now-next-task" actions={<Pill>todo</Pill>}>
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
      {task.moreTodo > 0 ? <p className="now-more">{task.moreTodo} more todo</p> : null}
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
