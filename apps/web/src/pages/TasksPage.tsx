import { useMemo } from 'react';
import { announceNewTask } from '../lib/agentEvents';
import type { TaskSource } from '@fluid-coding/contracts';
import { PageHeader } from '../components/PageHeader';
import { ArchivedTasks } from '../components/ArchivedTasks';
import { ConfirmDialog } from '../components/ConfirmDialog';
import { ActionNotice } from '../components/ActionNotice';
import { TaskBoard } from '../components/TaskBoard';
import type { TaskCardActions } from '../components/TaskCard';
import { TaskCreateForm } from '../components/TaskCreateForm';
import { GitHubConnect } from '../components/GitHubConnect';
import { TaskDetail } from '../components/TaskDetail';
import { TaskRefreshButton, TaskRefreshStatus } from '../components/TaskRefresh';
import { TaskWarnings } from '../components/TaskWarnings';
import { useReviewTask } from '../hooks/useReviewTask';
import { useTaskChecks } from '../hooks/useTaskChecks';
import { useTaskDrop } from '../hooks/useTaskDrop';
import { useTaskNesting } from '../hooks/useTaskNesting';
import { useTaskRuns } from '../hooks/useTaskRuns';
import { useTasksBoard } from '../hooks/useTasksBoard';
import { deleteConfirmation } from '../lib/taskDelete';
import { nextStatus, openCount } from '../lib/tasks';

const sources: Array<TaskSource | 'all'> = ['all', 'local', 'github', 'gitlab'];
const sourceLabels: Record<TaskSource | 'all', string> = { all: 'All', local: 'Local', github: 'GitHub', gitlab: 'GitLab' };

export function TasksPage() {
  const board = useTasksBoard();
  const { archive } = board;
  const review = useReviewTask();
  const drop = useTaskDrop({ refresh: board.refresh, onNotice: board.setNotice });
  const githubKeys = useMemo(
    () => board.tasks.filter((task) => task.source === 'github').map((task) => task.key),
    [board.tasks],
  );
  const checks = useTaskChecks(githubKeys, board.checksRevision);
  const runs = useTaskRuns(board.checksRevision);
  const { nesting, select } = useTaskNesting({
    tasks: board.allTasks,
    selected: board.selected,
    setSelectedKey: board.setSelectedKey,
    refreshState: board.refreshState,
    refresh: board.refresh,
  });
  const failure = drop.error ?? board.error;
  // Each card button runs the same action as dropping the card on that column (#98).
  const actions: TaskCardActions = {
    onAdvance: (task) => {
      const next = nextStatus(task.status);
      if (next !== 'archived') void drop.drop(task.key, next);
    },
    onDelete: archive.request,
    onArchive: (key) => void archive.archiveNow(key),
    onReview: (task) => void review.review(task),
  };
  return (
    <div className="page page-tasks">
      <PageHeader
        title="Board"
        actions={
          <>
            <span className="pill">{openCount(board.tasks)} open</span>
            <TaskRefreshButton state={board.refreshState} onRefresh={() => void board.refresh()} />
            <button
              type="button"
              className="btn"
              aria-pressed={archive.showArchived}
              onClick={() => archive.setShowArchived(!archive.showArchived)}
            >
              {archive.showArchived ? 'Back to board' : 'Archived'}
            </button>
            <button type="button" className="btn" onClick={() => board.setShowForm(true)}>
              Write an issue
            </button>
            <button type="button" className="btn btn-primary" onClick={announceNewTask}>
              New task
            </button>
          </>
        }
      />
      <div className="task-toolbar">
        <input
          className="search-input"
          type="search"
          value={board.search}
          onChange={(event) => board.setSearch(event.target.value)}
          placeholder="Search title, body or label"
          aria-label="Search tasks"
        />
        <div className="segmented" role="group" aria-label="Filter by source">
          {sources.map((source) => (
            <button
              type="button"
              className="filter-btn"
              data-active={board.source === source}
              key={source}
              onClick={() => board.setSource(source)}
            >
              {sourceLabels[source]}
            </button>
          ))}
        </div>
      </div>
      <div className="task-connect">
        <GitHubConnect kind="github" onConnected={() => void board.refresh()} />
        <GitHubConnect kind="gitlab" onConnected={() => void board.refresh()} />
      </div>
      <TaskRefreshStatus state={board.refreshState} />
      {checks.status === 'error' ? (
        <p className="task-ci-error" role="alert">
          CI status unavailable: {checks.message}
        </p>
      ) : null}
      {runs.error ? (
        <p className="task-ci-error" role="alert">
          Agent states may be stale: {runs.error}
        </p>
      ) : null}
      <TaskWarnings warnings={board.warnings} />
      <ActionNotice
        message={failure}
        onDismiss={() => {
          drop.dismiss();
          board.dismissError();
        }}
      />
      {board.notice ? <p className="dock-notice">{board.notice}</p> : null}
      {board.showForm ? (
        <TaskCreateForm onSubmit={board.create} onCancel={() => board.setShowForm(false)} />
      ) : null}
      {archive.pending ? (
        <ConfirmDialog
          confirmation={deleteConfirmation(archive.pending)}
          onConfirm={() => void archive.decide('confirm')}
          onCancel={() => void archive.decide('cancel')}
        />
      ) : null}
      {review.error ? <p className="project-menu-error" role="alert">{review.error}</p> : null}
      {archive.showArchived ? (
        <ArchivedTasks tasks={archive.archived} onRestore={(key) => void archive.restore(key)} />
      ) : (
      <div className="tasks-layout">
        <TaskBoard
          tasks={board.tasks}
          selectedKey={board.selected?.key ?? null}
          onSelect={select}
          onDrop={(key, status) => void drop.drop(key, status)}
          actions={actions}
          checks={checks.status === 'ready' ? checks.checks : {}}
          runs={runs.runs}
        />
        {board.selected && nesting ? (
          <TaskDetail
            task={board.selected}
            brief={board.brief}
            nesting={nesting}
            handlers={{
              onMove: board.move,
              onStart: board.start,
              onReview: (task) => void review.review(task),
              onAnalyse: (task) => void review.analyse(task),
              onComment: (key, text) => void board.comment(key, text),
            }}
          />
        ) : (
          <aside className="task-detail panel">
            <div className="panel-body">
              <p className="muted">Select a card to see its brief and agent handoff.</p>
            </div>
          </aside>
        )}
      </div>
      )}
    </div>
  );
}
