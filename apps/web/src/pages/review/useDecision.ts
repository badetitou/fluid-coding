import { useCallback, useRef, useState } from 'react';
import type { Task } from '@fluid-coding/contracts';
import { ApiRequestError } from '../../api/client';
import { api } from '../../api/tasks';
import { openPullRequest } from '../../api/taskPullRequests';
import { useReloadWorkspace } from '../../app/WorkspaceDataProvider';
import { refusalMessage, type DecisionAction } from './model';

interface DecisionOptions {
  task: Task | null;
  /** Leaves the review (back to the main checkout) once the task is merged or discarded. */
  leave: () => Promise<void>;
  /** Re-reads the task after the agent was sent back to work. */
  refreshTask: () => void;
}

/** Runs the review decisions on the task under review; a refusal stays inline with its reason. */
export function useDecision({ task, leave, refreshTask }: DecisionOptions) {
  const [busy, setBusy] = useState<DecisionAction | null>(null);
  const [refusal, setRefusal] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  /** Files that block a merge because main has uncommitted changes; the task stays In review. */
  const [dirtyFiles, setDirtyFiles] = useState<string[] | null>(null);
  const reload = useReloadWorkspace();
  const running = useRef(false);

  const run = useCallback(
    async (action: DecisionAction, work: () => Promise<void>) => {
      if (running.current) return;
      running.current = true;
      setBusy(action);
      setRefusal(null);
      setNotice(null);
      setDirtyFiles(null);
      try {
        await work();
      } catch (cause) {
        if (cause instanceof ApiRequestError && cause.code === 'main_dirty') {
          setDirtyFiles(cause.files);
          return;
        }
        setRefusal(refusalMessage(action, cause instanceof Error ? cause.message : ''));
      } finally {
        running.current = false;
        setBusy(null);
      }
    },
    [],
  );

  const comment = useCallback(
    (text: string) =>
      task
        ? run('comment', async () => {
            await api.commentTask(task.key, text);
            setNotice('Sent. The agent is running again in this worktree and the task is back In Progress.');
            refreshTask();
          })
        : Promise.resolve(),
    [task, run, refreshTask],
  );

  const merge = useCallback(
    (blocked: string | null) => {
      if (blocked) {
        setNotice(null);
        setRefusal(blocked);
        return Promise.resolve();
      }
      return task
        ? run('merge', async () => {
            await api.mergeTask(task.key);
            await reload();
            await leave();
          })
        : Promise.resolve();
    },
    [task, run, reload, leave],
  );

  const openRequest = useCallback(
    (blocked: string | null) => {
      if (blocked) {
        setNotice(null);
        setRefusal(blocked);
        return Promise.resolve();
      }
      return task
        ? run('pull-request', async () => {
            const opened = await openPullRequest(task.key);
            setNotice(`Pull request #${opened.number} opened. The task stays In Review.`);
            refreshTask();
            await reload();
          })
        : Promise.resolve();
    },
    [task, run, reload, refreshTask],
  );

  const discard = useCallback(
    () =>
      task
        ? run('discard', async () => {
            await (task.source === 'local' ? api.discardTask(task.key) : api.archiveTask(task.key));
            await leave();
          })
        : Promise.resolve(),
    [task, run, leave],
  );

  return { busy, refusal, notice, dirtyFiles, comment, merge, openRequest, discard };
}
