import { Link } from 'react-router-dom';
import type { Now } from '@fluid-coding/contracts';
import { Panel } from '../Panel';
import { Pill } from '../Pill';
import { ArrowRight, Loader2, Play } from 'lucide-react';
import { Button } from '../ui/button';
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
          <Button asChild variant="link" size="sm">
            <Link to="/tasks">New task</Link>
          </Button>
        }
      />
    );
  }
  const disabled = starting || startDisabledReason !== null;
  return (
    <Panel title="Next" className="min-w-0" actions={<Pill>todo</Pill>}>
      <div className="flex flex-col gap-3.5">
        <div className="flex min-w-0 flex-col gap-2.5">
          <code className="text-primary [overflow-wrap:anywhere]">{task.key}</code>
          <p className="text-lg font-bold [overflow-wrap:anywhere]">{task.title}</p>
        </div>
        <div className="flex min-w-0 flex-wrap items-center gap-1.5">
          {task.milestone ? <span className="text-sm text-muted-foreground">milestone {task.milestone}</span> : null}
          {task.labels.map((label) => (
            <Pill key={label}>{label}</Pill>
          ))}
        </div>
        {task.bodyExcerpt ? <p className="text-muted-foreground [overflow-wrap:anywhere]">{task.bodyExcerpt}</p> : null}
        {task.moreTodo > 0 ? <p className="text-sm text-muted-foreground">{task.moreTodo} more todo</p> : null}
        <div className="flex min-w-0 flex-wrap items-center gap-2">
          <Button
            variant={promote ? 'default' : 'outline'}
            disabled={disabled}
            title={startDisabledReason ?? undefined}
            onClick={() => onStart(task.key)}
          >
            {starting ? <Loader2 className="animate-spin motion-reduce:animate-none" /> : <Play />}
            {starting ? 'Starting…' : 'Start work'}
          </Button>
          <Button asChild variant="link">
            <Link to="/tasks">
              Open in board <ArrowRight />
            </Link>
          </Button>
        </div>
      </div>
    </Panel>
  );
}
