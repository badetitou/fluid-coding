import { useCallback, useEffect, useMemo, useReducer, useState } from 'react';
import type { Task, TaskBrief, TaskDraft, TaskPatch, TaskSource, TaskWarning } from '@fluid-coding/contracts';
import { api } from '../api/tasks';
import { useReloadWorkspace } from '../app/WorkspaceDataProvider';
import { createTaskWithSubtasks, SubtaskCreationError } from '../lib/taskCreation';
import { creationNotice } from '../lib/tasks';
import { boardTaskContext } from '../lib/taskDrop';
import { useTeamChoice } from './useTeamChoice';
import { useTaskArchive } from './useTaskArchive';
import { announceTaskWorkStarted, taskCreatedEvent } from '../lib/agentEvents';
import { initialTaskRefreshState, reduceTaskRefresh } from '../pages/tasks/model';

export function useTasksBoard() {
  const [tasks, setTasks] = useState<Task[]>([]);
  const [warnings, setWarnings] = useState<TaskWarning[]>([]);
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [brief, setBrief] = useState<TaskBrief | null>(null);
  const [search, setSearch] = useState('');
  const [source, setSource] = useState<TaskSource | 'all'>('all');
  const [showForm, setShowForm] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [checksRevision, setChecksRevision] = useState(0);
  const reloadWorkspace = useReloadWorkspace();
  const { choice: team } = useTeamChoice();

  const [refreshState, dispatchRefresh] = useReducer(reduceTaskRefresh, initialTaskRefreshState);

  /** The grouped CI read follows a board refresh or a card action, never a card render. */
  const bumpChecks = useCallback(() => setChecksRevision((revision) => revision + 1), []);

  // A failed reload keeps the last loaded tasks; only the refresh state records the error.
  const refresh = useCallback(async () => {
    dispatchRefresh({ type: 'started' });
    bumpChecks();
    try {
      const [loaded, found] = await Promise.all([api.tasks(), api.taskWarnings().catch((): TaskWarning[] => [])]);
      setTasks(loaded);
      setWarnings(found);
      dispatchRefresh({ type: 'succeeded' });
    } catch (cause) {
      dispatchRefresh({ type: 'failed', message: cause instanceof Error ? cause.message : 'failed to load tasks' });
    }
  }, [bumpChecks]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  // The agent panel created an issue (Create a task): list it without a manual refresh.
  useEffect(() => {
    const onCreated = () => void refresh();
    window.addEventListener(taskCreatedEvent, onCreated);
    return () => window.removeEventListener(taskCreatedEvent, onCreated);
  }, [refresh]);

  useEffect(() => {
    if (!selectedKey) {
      setBrief(null);
      return;
    }
    void api
      .taskBrief(selectedKey, boardTaskContext)
      .then(setBrief)
      .catch((cause: unknown) => setError(cause instanceof Error ? cause.message : 'failed to load brief'));
  }, [selectedKey, tasks]);

  const visible = useMemo(() => {
    const needle = search.trim().toLowerCase();
    return tasks.filter((task) => {
      if (source !== 'all' && task.source !== source) return false;
      return (
        !needle ||
        task.title.toLowerCase().includes(needle) ||
        task.body.toLowerCase().includes(needle) ||
        task.labels.some((label) => label.toLowerCase().includes(needle))
      );
    });
  }, [tasks, search, source]);

  const move = useCallback(
    async (key: string, patch: TaskPatch) => {
      try {
        const updated = await api.patchTask(key, patch);
        setTasks((current) => current.map((task) => (task.key === key ? updated : task)));
      } catch (cause) {
        setError(cause instanceof Error ? cause.message : 'failed to update task');
      }
    },
    [],
  );

  const merge = useCallback(
    async (key: string) => {
      setError(null);
      setNotice(null);
      try {
        const merged = await api.mergeTask(key);
        setTasks((current) => current.map((task) => (task.key === key ? merged : task)));
        setNotice(`Merged ${merged.branch ?? key} into the main checkout and closed ${key}.`);
        bumpChecks();
        await reloadWorkspace();
      } catch (cause) {
        setError(cause instanceof Error ? cause.message : 'failed to merge task');
      }
    },
    [bumpChecks, reloadWorkspace],
  );

  const create = useCallback(
    async (draft: TaskDraft, subtasks: string[] = []) => {
      try {
        const created = await createTaskWithSubtasks(api, draft, subtasks);
        await refresh();
        setSelectedKey(created.key);
        setNotice(creationNotice(created));
        setShowForm(false);
      } catch (cause) {
        // A failed sub-task still leaves the parent issue behind: list it before reporting the error.
        if (cause instanceof SubtaskCreationError) {
          await refresh();
          setSelectedKey(cause.parent.key);
        }
        setError(cause instanceof Error ? cause.message : 'failed to create task');
      }
    },
    [refresh],
  );

  const start = useCallback(
    async (key: string) => {
      setError(null);
      setNotice(null);
      try {
        const started = await api.startTask(key, boardTaskContext, team);
        setNotice(
          `Agent run started on ${started.branch} in an isolated worktree` +
            `${started.created ? ' (branch created)' : started.reused ? ' (worktree reused)' : ''}.`,
        );
        announceTaskWorkStarted({
          taskKey: key,
          conversationId: started.conversationId,
          branch: started.branch,
          worktree: started.worktree,
          agent: started.agent,
        });
        bumpChecks();
        await reloadWorkspace();
      } catch (cause) {
        setError(cause instanceof Error ? cause.message : 'failed to start work');
      }
    },
    [bumpChecks, reloadWorkspace, team],
  );

  const comment = useCallback(
    async (key: string, text: string) => {
      setError(null);
      setNotice(null);
      try {
        const sent = await api.commentTask(key, text);
        setNotice(`Comment sent to the agent on ${sent.branch}; the task is back in progress.`);
        announceTaskWorkStarted({
          taskKey: key,
          conversationId: sent.conversationId,
          branch: sent.branch,
          worktree: sent.worktree,
          agent: sent.agent,
        });
        await refresh();
        await reloadWorkspace();
      } catch (cause) {
        setError(cause instanceof Error ? cause.message : 'failed to send the comment');
      }
    },
    [refresh, reloadWorkspace],
  );

  const archive = useTaskArchive({ tasks, refresh, onError: setError, onNotice: setNotice });

  return {
    archive,
    tasks: visible,
    allTasks: tasks,
    selected: tasks.find((task) => task.key === selectedKey) ?? null,
    brief,
    warnings,
    search,
    source,
    showForm,
    error,
    notice,
    refresh,
    setNotice,
    dismissError: () => setError(null),
    refreshState,
    checksRevision,
    setSearch,
    setSource,
    setSelectedKey,
    setShowForm,
    move,
    merge,
    create,
    start,
    comment,
  };
}
