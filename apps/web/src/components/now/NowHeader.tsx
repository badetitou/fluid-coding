import { LoaderCircle, Plus } from 'lucide-react';
import { Button } from '../ui/button';

interface NowHeaderProps {
  title: string;
  refreshing: boolean;
  /** Opens the agent panel with Create a task selected. */
  onNewTask(): void;
}

export function NowHeader({ title, refreshing, onNewTask }: NowHeaderProps) {
  return (
    <header className="flex min-w-0 flex-wrap items-end justify-between gap-4">
      <h1 className="mt-1 min-w-0 text-[length:var(--fs-h1)] leading-tight tracking-tight [overflow-wrap:anywhere] max-sm:text-xl" tabIndex={-1}>{title}</h1>
      <div className="flex flex-wrap items-center gap-2">
        {refreshing ? (
          <span className="inline-flex items-center gap-1.5 text-sm text-muted-foreground" role="status">
            <LoaderCircle className="size-3.5 animate-spin motion-reduce:animate-none" aria-hidden="true" />
            Refreshing
          </span>
        ) : null}
        <Button onClick={onNewTask}>
          <Plus /> New task
        </Button>
      </div>
    </header>
  );
}
