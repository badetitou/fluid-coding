import { Check, ChevronRight, Square } from 'lucide-react';
import type { TaskBrief } from '@fluid-coding/contracts';
import { acceptanceProgress } from '../lib/tasks';
import { cn } from '@/lib/utils';
import { Badge } from './ui/badge';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from './ui/collapsible';
import { TaskSectionTitle } from './TaskSectionTitle';

interface TaskBriefViewProps {
  brief: TaskBrief;
}

function Row({ label, value }: { label: string; value: string }) {
  return (
    <div className="grid grid-cols-[minmax(60px,90px)_minmax(0,1fr)] gap-2.5 border-b border-line-soft pb-2 text-sm">
      <span className="text-muted-foreground">{label}</span>
      <code className="min-w-0 [overflow-wrap:anywhere]">{value}</code>
    </div>
  );
}

/** The brief: context, branch and footer, acceptance criteria, and what the agent reads and checks. */
export function TaskBriefView({ brief }: TaskBriefViewProps) {
  return (
    <>
      <p className="text-sm leading-relaxed whitespace-pre-wrap text-muted-foreground [overflow-wrap:anywhere]">
        {brief.context || 'No context yet.'}
      </p>
      <div className="flex flex-wrap gap-1.5 border-b border-line-soft py-2.5">
        <Badge variant="outline" className="max-w-full truncate font-normal">{brief.branch}</Badge>
        <Badge variant="outline" className="max-w-full truncate font-normal">{brief.commitFooter}</Badge>
        <Badge variant="outline" className="font-normal">{acceptanceProgress(brief)} criteria</Badge>
      </div>
      <TaskSectionTitle>Acceptance criteria</TaskSectionTitle>
      <ul className="grid gap-1.5">
        {brief.acceptance.map((item) => (
          <li
            key={item.text}
            data-done={item.done}
            className={cn(
              'flex items-start gap-2 rounded-sm bg-background/60 px-2 py-1.5 text-sm text-muted-foreground',
              item.done && 'text-success line-through',
            )}
          >
            {item.done ? <Check className="mt-0.5 size-3.5 shrink-0" aria-label="Done" /> : <Square className="mt-0.5 size-3.5 shrink-0" aria-label="Open" />}
            <span className="min-w-0 [overflow-wrap:anywhere]">{item.text}</span>
          </li>
        ))}
      </ul>
      <Collapsible className="mt-3.5 group/handoff">
        <CollapsibleTrigger className="flex w-full items-center gap-1.5 rounded-sm text-sm font-medium outline-none focus-visible:ring-2 focus-visible:ring-ring">
          <ChevronRight className="size-3.5 transition-transform group-data-[state=open]/handoff:rotate-90 motion-reduce:transition-none" aria-hidden="true" />
          Details
          <span className="text-muted-foreground max-sm:hidden">what the agent reads and checks</span>
        </CollapsibleTrigger>
        <CollapsibleContent className="mt-2 grid gap-2">
          <Row label="Read" value={brief.filesToRead.join(', ') || '—'} />
          <Row label="Check" value={brief.commands.join(' · ') || '—'} />
          <Row label="Rules" value={brief.rules.join(' · ') || '—'} />
        </CollapsibleContent>
      </Collapsible>
    </>
  );
}
