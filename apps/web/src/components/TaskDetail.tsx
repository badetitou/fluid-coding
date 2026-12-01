import type { Task, TaskBrief } from '@fluid-coding/contracts';
import { acceptanceProgress } from '../lib/tasks';
import { takesReviewComment } from '../lib/taskComment';
import { Disclosure } from './Disclosure';
import { TaskBreadcrumb } from './TaskBreadcrumb';
import { TaskDetailActions, type TaskDetailHandlers } from './TaskDetailActions';
import { TaskNestingPanel, type TaskNesting } from './TaskNestingPanel';
import { TaskChats } from './TaskChats';
import { TaskPullRequests } from './TaskPullRequests';
import { TaskReviewComment } from './TaskReviewComment';

interface TaskDetailProps {
  task: Task;
  brief: TaskBrief | null;
  handlers: TaskDetailHandlers;
  nesting: TaskNesting;
}

export function TaskDetail({ task, brief, handlers, nesting }: TaskDetailProps) {
  return (
    <aside className="task-detail panel">
      <TaskBreadcrumb task={task} canBack={nesting.canBack} onOpen={nesting.onOpen} onBack={nesting.onBack} />
      <div className="panel-head">
        <div className="panel-heading">
          <p className="eyebrow">Task brief · {task.source}</p>
          <h2 className="panel-title" title={task.title}>{task.title}</h2>
        </div>
        <span className="task-detail-id">#{task.number ?? '?'}</span>
      </div>
      <div className="panel-body">
        {brief ? (
          <>
            <p className="task-brief-context">{brief.context || 'No context yet.'}</p>
            <div className="task-brief-meta">
              <span className="chip">{brief.branch}</span>
              <span className="chip">{brief.commitFooter}</span>
              <span className="chip">{acceptanceProgress(brief)} criteria</span>
            </div>
            <h3 className="task-detail-subtitle">Acceptance criteria</h3>
            <ul className="task-criteria">
              {brief.acceptance.map((item) => (
                <li key={item.text} data-done={item.done}>
                  {item.done ? '✓' : '□'} {item.text}
                </li>
              ))}
            </ul>
            <Disclosure className="task-handoff" note="what the agent reads and checks">
            <div className="kv-list">
              <div className="kv">
                <span>Read</span>
                <code>{brief.filesToRead.join(', ') || '—'}</code>
              </div>
              <div className="kv">
                <span>Check</span>
                <code>{brief.commands.join(' · ') || '—'}</code>
              </div>
              <div className="kv">
                <span>Rules</span>
                <code>{brief.rules.join(' · ') || '—'}</code>
              </div>
            </div>
            </Disclosure>
          </>
        ) : (
          <p className="muted">Building the brief…</p>
        )}
        <TaskNestingPanel task={task} nesting={nesting} />
        <TaskChats taskKey={task.key} />
        {task.source === 'github' || (task.source === 'local' && task.links.pullRequests.length > 0) ? <TaskPullRequests taskKey={task.key} /> : null}
        {takesReviewComment(task) ? <TaskReviewComment onSend={(text) => handlers.onComment(task.key, text)} /> : null}
        {task.links.pullRequests.map((url) => (
          <a key={url} className="brief-link" href={url} target="_blank" rel="noreferrer">
            Open pull request ↗
          </a>
        ))}
      </div>
      <TaskDetailActions task={task} brief={brief} handlers={handlers} />
    </aside>
  );
}
