import { useMemo, useState } from 'react';
import { announceNewTask } from '../lib/agentEvents';
import { Archive, ArrowLeft, CircleAlert, Columns3, Info, List, MousePointerClick, Plus } from 'lucide-react';
import { Alert, AlertDescription } from '../components/ui/alert';
import { Badge } from '../components/ui/badge';
import { Button } from '../components/ui/button';
import { Card } from '../components/ui/card';
import { ToggleGroup, ToggleGroupItem } from '../components/ui/toggle-group';
import type { BoardLayout } from '../components/BoardColumn';
import { TaskStatusStrip } from '../components/TaskStatusStrip';
import { TaskToolbar } from '../components/TaskToolbar';
import { PageHeader } from '../components/PageHeader';
import { ArchivedTasks } from '../components/ArchivedTasks';
import { ConfirmDialog } from '../components/ConfirmDialog';
import { ActionNotice } from '../components/ActionNotice';
import { TaskBoard } from '../components/TaskBoard';
import type { TaskCardActions } from '../components/TaskCard';
import { GitHubConnect } from '../components/GitHubConnect';
import { TaskDetail } from '../components/TaskDetail';
import { TaskRefreshButton, TaskRefreshStatus } from '../components/TaskRefresh';
import { TaskWarnings } from '../components/TaskWarnings';
import { useBoardTarget } from '../hooks/useBoardTarget';
import { useReviewTask } from '../hooks/useReviewTask';
import { useTaskChecks } from '../hooks/useTaskChecks';
import { useTaskDrop } from '../hooks/useTaskDrop';
import { useTaskNesting } from '../hooks/useTaskNesting';
import { useTaskRuns } from '../hooks/useTaskRuns';
import { useTasksBoard } from '../hooks/useTasksBoard';
import { deleteConfirmation } from '../lib/taskDelete';
import { nextStatus, openCount } from '../lib/tasks';

export function TasksPage() {
  const board = useTasksBoard();
  const [view, setView] = useState<BoardLayout>('board');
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
  useBoardTarget({ tasks: board.allTasks, loading: board.refreshState.loading, select, refresh: board.refresh });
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
    onOrchestration: board.setOrchestration,
  };
  return (
    <div className="mx-auto flex max-w-[1720px] flex-col gap-4.5">
      <PageHeader
        title="Board"
        actions={
          <>
            <Badge variant="outline">{openCount(board.tasks)} open</Badge>
            <ToggleGroup
              type="single"
              variant="outline"
              value={view}
              onValueChange={(next) => next && setView(next as BoardLayout)}
              aria-label="Board layout"
            >
              <ToggleGroupItem value="board" aria-label="Board"><Columns3 /> Board</ToggleGroupItem>
              <ToggleGroupItem value="list" aria-label="List"><List /> List</ToggleGroupItem>
            </ToggleGroup>
            <TaskRefreshButton state={board.refreshState} onRefresh={() => void board.refresh()} />
            <Button
              variant="outline"
              aria-pressed={archive.showArchived}
              onClick={() => archive.setShowArchived(!archive.showArchived)}
            >
              {archive.showArchived ? <ArrowLeft /> : <Archive />}
              {archive.showArchived ? 'Back to board' : 'Archived'}
            </Button>
            <Button onClick={announceNewTask}>
              <Plus /> New task
            </Button>
          </>
        }
      />
      <TaskToolbar search={board.search} onSearch={board.setSearch} source={board.source} onSource={board.setSource} />
      <div className="flex flex-wrap items-center gap-2.5">
        <GitHubConnect kind="github" onConnected={() => void board.refresh()} />
        <GitHubConnect kind="gitlab" onConnected={() => void board.refresh()} />
      </div>
      <TaskRefreshStatus state={board.refreshState} />
      <TaskStatusStrip
        checksError={checks.status === 'error' ? checks.message : null}
        runsError={runs.error ?? null}
      />
      <TaskWarnings warnings={board.warnings} />
      <ActionNotice
        message={failure}
        onDismiss={() => {
          drop.dismiss();
          board.dismissError();
        }}
      />
      {board.notice ? (
        <Alert className="border-primary/45 bg-primary/10 px-3 py-2 text-primary" role="status">
          <Info />
          <AlertDescription className="text-primary">{board.notice}</AlertDescription>
        </Alert>
      ) : null}
      {archive.pending ? (
        <ConfirmDialog
          confirmation={deleteConfirmation(archive.pending)}
          onConfirm={() => void archive.decide('confirm')}
          onCancel={() => void archive.decide('cancel')}
        />
      ) : null}
      {review.error ? (
        <Alert variant="destructive" className="px-3 py-2">
          <CircleAlert />
          <AlertDescription>{review.error}</AlertDescription>
        </Alert>
      ) : null}
      {archive.showArchived ? (
        <ArchivedTasks tasks={archive.archived} onRestore={(key) => void archive.restore(key)} />
      ) : (
        // The detail sits beside the board only when the content (dock excluded) is wide enough for Running to stay visible.
        <div className="@container">
          <div className="grid grid-cols-1 items-start gap-4 @[1240px]:grid-cols-[minmax(0,1fr)_minmax(280px,320px)]">
          <TaskBoard
            tasks={board.tasks}
            selectedKey={board.selected?.key ?? null}
            onSelect={select}
            onDrop={(key, status) => void drop.drop(key, status)}
            actions={actions}
            signals={{ checks: checks.status === 'ready' ? checks.checks : {}, runs: runs.runs }}
            display={{ view, loading: board.refreshState.loading }}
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
            <Card role="complementary" aria-label="Task brief" className="items-center gap-2 border-dashed px-4 py-8 text-center text-sm text-muted-foreground">
              <MousePointerClick className="size-5" aria-hidden="true" />
              <p>Select a card to see its brief and agent handoff.</p>
            </Card>
          )}
          </div>
        </div>
      )}
    </div>
  );
}
