import { ExternalLink } from 'lucide-react';
import type { Task, TaskBrief } from '@fluid-coding/contracts';
import { takesReviewComment } from '../lib/taskComment';
import { Card } from './ui/card';
import { Skeleton } from './ui/skeleton';
import { TaskBreadcrumb } from './TaskBreadcrumb';
import { TaskBriefView } from './TaskBriefView';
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
    <Card role="complementary" aria-label="Task brief" className="gap-0 py-0 lg:sticky lg:top-0">
        <TaskBreadcrumb task={task} canBack={nesting.canBack} onOpen={nesting.onOpen} onBack={nesting.onBack} />
        <header className="flex items-start justify-between gap-3 border-b px-3.5 py-3">
          <div className="min-w-0">
            <p className="text-sm text-muted-foreground">Task brief · {task.source}</p>
            <h2 className="text-lg font-semibold [overflow-wrap:anywhere]" title={task.title}>{task.title}</h2>
          </div>
          <span className="font-mono text-lg text-primary">#{task.number ?? '?'}</span>
        </header>
        <div className="grid gap-0 px-3.5 py-3">
          {brief ? (
            <TaskBriefView brief={brief} />
          ) : (
            <div className="grid gap-2" role="status" aria-label="Building the brief">
              <Skeleton className="h-4 w-4/5" />
              <Skeleton className="h-4 w-3/5" />
              <span className="text-sm text-muted-foreground">Building the brief…</span>
            </div>
          )}
          <TaskNestingPanel task={task} nesting={nesting} />
          <TaskChats taskKey={task.key} />
          {task.source === 'github' || (task.source === 'local' && task.links.pullRequests.length > 0) ? <TaskPullRequests taskKey={task.key} /> : null}
          {takesReviewComment(task) ? <TaskReviewComment onSend={(text) => handlers.onComment(task.key, text)} /> : null}
          {task.links.pullRequests.map((url) => (
            <a key={url} className="mt-3 inline-flex items-center gap-1 text-sm font-semibold text-primary hover:underline" href={url} target="_blank" rel="noreferrer">
              Open pull request <ExternalLink className="size-3.5" aria-hidden="true" />
            </a>
          ))}
        </div>
        <TaskDetailActions task={task} brief={brief} handlers={handlers} />
    </Card>
  );
}
