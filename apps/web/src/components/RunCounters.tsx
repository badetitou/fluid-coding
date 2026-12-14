import { Search, Wrench, type LucideIcon } from 'lucide-react';
import type { ToolCounts } from '@fluid-coding/contracts';
import { Tooltip, TooltipContent, TooltipTrigger } from './ui/tooltip';

interface CounterProps {
  icon: LucideIcon;
  count: number;
  noun: string;
  plural: string;
  hint: string;
}

const number = new Intl.NumberFormat();

function Counter({ icon: Icon, count, noun, plural, hint }: CounterProps) {
  const shown = number.format(count);
  const label = `${shown} ${count === 1 ? noun : plural}`;
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span
          tabIndex={0}
          role="img"
          aria-label={label}
          data-slot="run-counter"
          className="inline-flex items-center gap-1 rounded-sm text-xs text-muted-foreground tabular-nums outline-none focus-visible:ring-2 focus-visible:ring-ring"
        >
          <Icon className="size-3" aria-hidden="true" />
          {shown}
        </span>
      </TooltipTrigger>
      <TooltipContent>{label}: {hint}</TooltipContent>
    </Tooltip>
  );
}

/** The two compact counters of a run: searches and tool calls. A zero counter is not shown. */
export function RunCounters({ tools }: { tools: ToolCounts }) {
  if (tools.searches === 0 && tools.total === 0) return null;
  return (
    <span className="flex shrink-0 items-center gap-2" data-slot="run-counters">
      {tools.searches > 0 ? <Counter icon={Search} count={tools.searches} noun="search" plural="searches" hint="reads and lookups in the last run" /> : null}
      {tools.total > 0 ? <Counter icon={Wrench} count={tools.total} noun="tool call" plural="tool calls" hint="all tool calls of the last run, edits and commands included" /> : null}
    </span>
  );
}
