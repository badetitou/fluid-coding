import { useTaskPullRequests, type PullRequestsState } from '../hooks/useTaskPullRequests';
import { PullRequestRow } from './PullRequestRow';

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
    return <p className="muted task-prs-status">Reading linked pull requests…</p>;
  }
  if (state.status === 'error') {
    return (
      <p className="task-prs-error" role="alert">
        Linked pull requests unavailable: {state.message}
      </p>
    );
  }
  if (state.pullRequests.length === 0) return null;
  return (
    <section className="task-prs" aria-label="Linked pull requests">
      <h3 className="task-detail-subtitle">Pull requests</h3>
      <ul className="task-prs-list">
        {state.pullRequests.map((pr) => (
          <PullRequestRow key={pr.number} taskKey={taskKey} pr={pr} />
        ))}
      </ul>
    </section>
  );
}
