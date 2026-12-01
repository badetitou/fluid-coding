import { useRef, useState, type KeyboardEvent, type MouseEvent } from 'react';
import type { ChecksState, Task } from '@fluid-coding/contracts';
import { cardChildLimit, expansionForKey, toggleLabel } from '../lib/taskNesting';
import { sourceMark, taskDescription, taskOpenUrl } from '../lib/tasks';
import type { TaskRun } from '../lib/taskRun';
import { TaskCardButtons, type TaskCardActions } from './TaskCardButtons';
import { Icon } from './Icon';
import { TaskChecksIcon } from './TaskChecksIcon';
import { TaskChildList } from './TaskChildList';
import { TaskRunPill } from './TaskRunPill';
import { TaskParentChip } from './TaskParentChip';
import { TaskProgress } from './TaskProgress';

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
  /** Whether a parent's child list is open; kept per parent by the board. */
  expanded?: boolean;
  onToggleExpand?: (key: string) => void;
}

export function TaskCard({ task, selected, onSelect, actions, signals = {}, expanded = false, onToggleExpand }: TaskCardProps) {
  const description = taskDescription(task.body);
  const openUrl = taskOpenUrl(task.remoteUrl);
  const openLabel = `Open issue on ${task.source}`;
  const chevron = useRef<HTMLButtonElement>(null);
  // A press on a child row must not start a drag of the parent card: the card is not draggable until release.
  const [childPress, setChildPress] = useState(false);
  const onPressChild = (event: MouseEvent<HTMLLIElement>) => {
    if (!(event.target instanceof Element) || !event.target.closest('.task-children')) return;
    setChildPress(true);
    window.addEventListener('mouseup', () => setChildPress(false), { once: true });
  };
  const total = task.childCounts?.total ?? 0;
  const toggle = onToggleExpand && total > 0 ? () => onToggleExpand(task.key) : null;

  // Right and Left work on the card's main button only, so they never fight a child row or a field.
  const onKeyDown = (event: KeyboardEvent<HTMLLIElement>) => {
    if (!toggle || !(event.target instanceof HTMLElement) || !event.target.classList.contains('task-card-main')) return;
    const next = expansionForKey(event.key, expanded);
    if (next === null) return;
    event.preventDefault();
    toggle();
  };

  return (
    <li
      className={`task-card${selected ? ' is-selected' : ''}`}
      data-source={task.source}
      data-parent={total > 0}
      draggable={!childPress}
      onMouseDown={onPressChild}
      onKeyDown={onKeyDown}
      onDragStart={(event) => {
        event.dataTransfer.effectAllowed = 'move';
        event.dataTransfer.setData('text/plain', task.key);
      }}
    >
      <div className="task-card-top">
        <span className="task-card-id">
          <span className="task-source-mark" title={task.source}>
            {sourceMark(task.source)}
          </span>
          #{task.number ?? '?'}
          {task.autowork && task.status === 'todo' ? <span className="task-sub" title="Autowork queued">auto</span> : null}
        </span>
        {task.source === 'github' ? <TaskChecksIcon state={signals.checks} /> : null}
        {openUrl ? (
          <a className="task-card-open" href={openUrl} target="_blank" rel="noreferrer" aria-label={openLabel} title={openLabel}>
            <svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">
              <path d="M15 3h6v6" />
              <path d="M10 14 21 3" />
              <path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6" />
            </svg>
          </a>
        ) : null}
      </div>
      <button type="button" className="task-card-main" onClick={() => onSelect(task.key)}>
        <span className="task-card-title" title={task.title}>{task.title}</span>
        {description ? <span className="task-card-desc">{description}</span> : null}
        <span className="task-card-labels">
          {task.labels.map((label) => (
            <span key={label} className="chip">
              {label}
            </span>
          ))}
        </span>
      </button>
      {signals.run ? <TaskRunPill run={signals.run} taskTitle={task.title} /> : null}
      <TaskParentChip task={task} onOpenParent={onSelect} />
      {task.childCounts && total > 0 ? (
        <>
          <TaskProgress counts={task.childCounts} />
          <button
            type="button"
            ref={chevron}
            className="task-card-expand"
            aria-expanded={expanded}
            aria-label={toggleLabel(total, expanded)}
            onClick={toggle ?? undefined}
          >
            <Icon name={expanded ? 'chevron-down' : 'chevron-right'} size={12} />
          </button>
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
      <TaskCardButtons task={task} actions={actions} />
    </li>
  );
}
