import type { TaskSource } from '@fluid-coding/contracts';
import { PageHeader } from '../components/PageHeader';
import { TaskBoard } from '../components/TaskBoard';
import { TaskCreateForm } from '../components/TaskCreateForm';
import { GitHubConnect } from '../components/GitHubConnect';
import { TaskDetail } from '../components/TaskDetail';
import { useTasksBoard } from '../hooks/useTasksBoard';
import { openCount } from '../lib/tasks';

const sources: Array<TaskSource | 'all'> = ['all', 'local', 'github', 'gitlab'];

export function TasksPage() {
  const board = useTasksBoard();
  return (
    <div className="page page-tasks">
      <PageHeader
        eyebrow="Workbench / Tasks"
        title="Board"
        description="One board for local issues, GitHub issues and GitLab work items. Each card links to code and becomes a short brief for an agent."
        actions={
          <>
            <span className="pill">{openCount(board.tasks)} open</span>
            <button type="button" className="btn btn-primary" onClick={() => board.setShowForm(true)}>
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
              {source}
            </button>
          ))}
        </div>
      </div>
      <div className="task-connect">
        <GitHubConnect kind="github" onConnected={() => void board.refresh()} />
        <GitHubConnect kind="gitlab" onConnected={() => void board.refresh()} />
      </div>
      {board.error ? <p className="task-error">{board.error}</p> : null}
      {board.notice ? <p className="dock-notice">{board.notice}</p> : null}
      {board.showForm ? (
        <TaskCreateForm onSubmit={board.create} onCancel={() => board.setShowForm(false)} />
      ) : null}
      <div className="tasks-layout">
        <TaskBoard
          tasks={board.tasks}
          selectedKey={board.selected?.key ?? null}
          onSelect={board.setSelectedKey}
          onMove={board.move}
        />
        {board.selected ? (
          <TaskDetail
            task={board.selected}
            brief={board.brief}
            onMove={board.move}
            onStart={board.start}
          />
        ) : (
          <aside className="task-detail panel">
            <div className="panel-body">
              <p className="muted">Select a card to see its brief and agent handoff.</p>
            </div>
          </aside>
        )}
      </div>
    </div>
  );
}
