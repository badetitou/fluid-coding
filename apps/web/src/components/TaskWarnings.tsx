import type { TaskWarning } from '@fluid-coding/contracts';
import { ChevronDown, TriangleAlert } from 'lucide-react';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from './ui/collapsible';
import { summarizeWarnings } from '../lib/taskWarnings';

interface TaskWarningsProps {
  warnings: TaskWarning[];
}

/** Strip above the board listing local issue files the server could not read cleanly. */
export function TaskWarnings({ warnings }: TaskWarningsProps) {
  const summary = summarizeWarnings(warnings);
  if (summary.count === 0) return null;
  return (
    <Collapsible asChild>
      <div role="status" className="group/warn rounded-md border border-warning/45 bg-warning/10 px-3 py-2 text-sm text-warning">
        <CollapsibleTrigger className="flex w-full cursor-pointer items-center gap-2 rounded-sm text-left outline-none focus-visible:ring-2 focus-visible:ring-ring">
          <TriangleAlert className="size-4 shrink-0" aria-hidden="true" />
          {summary.headline}
          <ChevronDown className="ml-auto size-4 transition-transform group-data-[state=open]/warn:rotate-180 motion-reduce:transition-none" aria-hidden="true" />
        </CollapsibleTrigger>
        <CollapsibleContent>
          <ul className="mt-1.5 list-disc pl-[18px]">
            {summary.rows.map((row) => (
              <li key={row.id} className="[overflow-wrap:anywhere]">
                <code className="font-mono" title={row.path}>{row.file}</code> {row.message}
              </li>
            ))}
          </ul>
        </CollapsibleContent>
      </div>
    </Collapsible>
  );
}
