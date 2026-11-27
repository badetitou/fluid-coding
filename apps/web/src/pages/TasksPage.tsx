import type { TaskSource } from '@fluid-coding/contracts';
import { PageHeader } from '../components/PageHeader';
import { ArchivedTasks } from '../components/ArchivedTasks';
import { ConfirmDialog } from '../components/ConfirmDialog';
import { TaskBoard } from '../components/TaskBoard';
import { TaskCreateForm } from '../components/TaskCreateForm';
import { GitHubConnect } from '../components/GitHubConnect';
import { TaskDetail } from '../components/TaskDetail';
import { TaskRefreshButton, TaskRefreshStatus } from '../components/TaskRefresh';
import { TaskWarnings } from '../components/TaskWarnings';
import { useReviewTask } from '../hooks/useReviewTask';
import { useTasksBoard } from '../hooks/useTasksBoard';
import { deleteConfirmation } from '../lib/taskDelete';
import { openCount } from '../lib/tasks';

const sources: Array<TaskSource | 'all'> = ['all', 'local', 'github', 'gitlab'];

export function TasksPage() {
  const board = useTasksBoard();
  const { archive } = board;
  const review = useReviewTask();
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
              {archive.showArchived ? 'Back to board' : 'Archivées'}
            </button>
            <button type="button" className="btn btn-primary" onClick={() => board.setShowForm(true)}>
              New issue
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
              {source}
            </button>
          ))}
        </div>
      </div>
      <div className="task-connect">
        <GitHubConnect kind="github" onConnected={() => void board.refresh()} />
        <GitHubConnect kind="gitlab" onConnected={() => void board.refresh()} />
      </div>
      <TaskRefreshStatus state={board.refreshState} />
      <TaskWarnings warnings={board.warnings} />
      {board.error ? <p className="task-error">{board.error}</p> : null}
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
          onSelect={board.setSelectedKey}
          onMove={board.move}
          onDelete={archive.request}
          onReview={(task) => void review.review(task)}
          onMerge={(key) => void board.merge(key)}
        />
        {board.selected ? (
          <TaskDetail
            task={board.selected}
            brief={board.brief}
            onMove={board.move}
            onStart={board.start}
            onReview={(task) => void review.review(task)}
            onAnalyse={(task) => void review.analyse(task)}
            onComment={(key, text) => void board.comment(key, text)}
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
