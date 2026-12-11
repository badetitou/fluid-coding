import type { Task } from '@fluid-coding/contracts';
import { chainProgress } from '../lib/chainProgress';

interface ChainProgressProps {
  task: Pick<Task, 'childCounts' | 'childItems'>;
}

/** One plain-text line under the progress bar: where the chain stands, and which sub-task runs. Nothing without children. */
export function ChainProgress({ task }: ChainProgressProps) {
  const chain = chainProgress(task);
  if (!chain) return null;
  return (
    <p className="grid min-w-0 gap-0.5 text-xs text-muted-foreground" data-slot="chain-progress" data-state={chain.state} aria-label={chain.ariaLabel}>
      <span className="[overflow-wrap:anywhere]">{chain.label}</span>
      {chain.current ? (
        <span className="truncate" title={chain.current.title}>
          Now: {chain.current.number ? `#${chain.current.number} ` : ''}
          {chain.current.title}
        </span>
      ) : null}
    </p>
  );
}
