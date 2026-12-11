import { useRef, useState, type KeyboardEvent, type MouseEvent } from 'react';
import type { ChecksState, Task } from '@fluid-coding/contracts';
import { cardChildLimit, expansionForKey, toggleLabel } from '../lib/taskNesting';
import { placeTask } from '../lib/boardColumns';
import { taskDescription } from '../lib/tasks';
import type { TaskRun } from '../lib/taskRun';
import { TaskCardButtons, type TaskCardActions } from './TaskCardButtons';
import { ChevronRight, Sparkle } from 'lucide-react';
import { cn } from '@/lib/utils';
import { Badge } from './ui/badge';
import { Button } from './ui/button';
import { TaskCardHeader } from './TaskCardHeader';
import { TaskChildList } from './TaskChildList';
import { TaskRunActivity } from './TaskRunActivity';
import { TaskRunFooter } from './TaskRunFooter';
import { runTone } from './TaskRunPill';
import { TaskParentChip } from './TaskParentChip';
import { OrchestrationSwitch } from './OrchestrationSwitch';
import { TaskProgress } from './TaskProgress';
import { ChainProgress } from './ChainProgress';

export type { TaskCardActions };

/** What the board read once for every card: CI state and agent run. Undefined means none to show. */
export interface TaskCardSignals {
  checks?: ChecksState;
  run?: TaskRun;
}

interface TaskCardProps {
  task: Task;
  selected: boolean;
  onSelect: (key: string) => void;
  actions: TaskCardActions;
  signals?: TaskCardSignals;
  panels?: TaskCardPanels;
}

/** Disclosure state the board keeps per task, so a card that changes column keeps it. */
export interface TaskCardPanels {
  /** Whether a parent's child list is open. */
  expanded?: boolean;
  onToggleExpand?: (key: string) => void;
  /** Whether the agent activity panel is open. */
  activityOpen?: boolean;
  onActivityOpenChange?: (key: string, open: boolean) => void;
}

export function TaskCard({ task, selected, onSelect, actions, signals = {}, panels = {} }: TaskCardProps) {
  const { expanded = false, onToggleExpand, activityOpen = false, onActivityOpenChange } = panels;
  const description = taskDescription(task.body);
  const chevron = useRef<HTMLButtonElement>(null);
  // A press on a child row must not start a drag of the parent card: the card is not draggable until release.
  const [childPress, setChildPress] = useState(false);
  const onPressChild = (event: MouseEvent<HTMLLIElement>) => {
    if (!(event.target instanceof Element) || !event.target.closest('[data-slot="task-children"]')) return;
    setChildPress(true);
    window.addEventListener('mouseup', () => setChildPress(false), { once: true });
  };
  const total = task.childCounts?.total ?? 0;
  const toggle = onToggleExpand && total > 0 ? () => onToggleExpand(task.key) : null;

  // Right and Left work on the card's main button only, so they never fight a child row or a field.
  const onKeyDown = (event: KeyboardEvent<HTMLLIElement>) => {
    if (!toggle || !(event.target instanceof HTMLElement) || event.target.dataset.slot !== 'task-card-main') return;
    const next = expansionForKey(event.key, expanded);
    if (next === null) return;
    event.preventDefault();
    toggle();
  };

  return (
    <li
      className={cn(
        'grid min-w-0 gap-2 rounded-md border border-l-[3px] border-l-primary bg-secondary/40 p-3 transition-[border-color,box-shadow] data-[source=gitlab]:border-l-warning motion-reduce:transition-none [&[draggable=true]]:cursor-grab',
        selected && 'border-primary ring-1 ring-primary/40',
      )}
      data-flip-key={task.key}
      data-source={task.source}
      data-parent={total > 0}
      aria-current={selected ? 'true' : undefined}
      draggable={!childPress}
      onMouseDown={onPressChild}
      onKeyDown={onKeyDown}
      onDragStart={(event) => {
        event.dataTransfer.effectAllowed = 'move';
        event.dataTransfer.setData('text/plain', task.key);
      }}
    >
      <TaskCardHeader task={task} checks={signals.checks} />
      <button
        type="button"
        data-slot="task-card-main"
        className="grid w-full min-w-0 gap-1.5 rounded-sm text-left outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background"
        onClick={() => onSelect(task.key)}
      >
        <span className="flex min-w-0 items-start gap-1.5">
          <Sparkle className={cn('mt-1 size-3.5 shrink-0', signals.run ? runTone[signals.run.state] : 'text-muted-foreground')} aria-hidden="true" />
          <span className="line-clamp-2 text-base leading-snug font-semibold [overflow-wrap:anywhere]" title={task.title}>{task.title}</span>
        </span>
        {description ? (
          <span className="line-clamp-2 text-sm leading-normal text-muted-foreground [overflow-wrap:anywhere]">{description}</span>
        ) : null}
        <span className="flex min-w-0 flex-wrap gap-1">
          {task.labels.map((label) => (
            <Badge key={label} variant="outline" className="max-w-full truncate font-normal">
              {label}
            </Badge>
          ))}
        </span>
      </button>
      {signals.run ? (
        <>
          <TaskRunFooter run={signals.run} taskTitle={task.title} />
          <TaskRunActivity run={signals.run} open={activityOpen} onOpenChange={(open) => onActivityOpenChange?.(task.key, open)} />
        </>
      ) : null}
      <TaskParentChip task={task} onOpenParent={onSelect} />
      {task.childCounts && total > 0 ? (
        <>
          <TaskProgress counts={task.childCounts} />
          <ChainProgress task={task} />
          {actions.onOrchestration ? <OrchestrationSwitch task={task} onSave={actions.onOrchestration} /> : null}
          <Button
            type="button"
            ref={chevron}
            variant="outline"
            size="icon-xs"
            className="justify-self-start text-muted-foreground hover:border-primary hover:text-primary"
            aria-expanded={expanded}
            aria-label={toggleLabel(total, expanded)}
            onClick={toggle ?? undefined}
          >
            <ChevronRight className={cn('transition-transform motion-reduce:transition-none', expanded && 'rotate-90')} />
          </Button>
          {expanded ? (
            <TaskChildList
              items={task.childItems ?? []}
              total={total}
              limit={cardChildLimit}
              onOpen={onSelect}
              onEscape={() => chevron.current?.focus()}
            />
          ) : null}
        </>
      ) : null}
      <TaskCardButtons task={task} actions={actions} column={placeTask(task, signals.run)} />
    </li>
  );
}
