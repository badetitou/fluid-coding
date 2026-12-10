import { useTaskPullRequests, type PullRequestsState } from '../hooks/useTaskPullRequests';
import { CircleAlert } from 'lucide-react';
import { PullRequestRow } from './PullRequestRow';
import { Alert, AlertDescription } from './ui/alert';
import { Skeleton } from './ui/skeleton';
import { TaskSectionTitle } from './TaskSectionTitle';

interface TaskPullRequestsProps {
  taskKey: string;
}

/** The task panel's linked-request section: reads the forge through the server, renders its answer. */
export function TaskPullRequests({ taskKey }: TaskPullRequestsProps) {
  return <PullRequestsSection taskKey={taskKey} state={useTaskPullRequests(taskKey)} />;
}

interface PullRequestsSectionProps {
  taskKey: string;
  state: PullRequestsState;
}

/** Pure rendering of the three states. No linked request renders nothing: it is not an error. */
export function PullRequestsSection({ taskKey, state }: PullRequestsSectionProps) {
  if (state.status === 'loading') {
    return (
      <div className="mt-3.5 grid gap-1.5" role="status" aria-label="Reading linked pull requests">
        <Skeleton className="h-12" />
        <span className="text-sm text-muted-foreground">Reading linked pull requests…</span>
      </div>
    );
  }
  if (state.status === 'error') {
    return (
      <Alert variant="destructive" className="mt-2.5 px-3 py-2">
        <CircleAlert />
        <AlertDescription>Linked pull requests unavailable: {state.message}</AlertDescription>
      </Alert>
    );
  }
  if (state.pullRequests.length === 0) return null;
  return (
    <section aria-label="Linked pull requests">
      <TaskSectionTitle>Pull requests</TaskSectionTitle>
      <ul className="grid gap-1.5">
        {state.pullRequests.map((pr) => (
          <PullRequestRow key={pr.number} taskKey={taskKey} pr={pr} />
        ))}
      </ul>
    </section>
  );
}
