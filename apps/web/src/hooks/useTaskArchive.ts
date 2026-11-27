import { useCallback, useEffect, useState } from 'react';
import type { Task } from '@fluid-coding/contracts';
import { api } from '../api/tasks';
import { resolveDelete } from '../lib/taskDelete';

interface ArchiveOptions {
  tasks: Task[];
  refresh: () => Promise<void>;
  onError: (message: string | null) => void;
  onNotice: (message: string | null) => void;
}

/** Delete (archive or forge close) with confirmation, plus the archived view and restore. */
export function useTaskArchive({ tasks, refresh, onError, onNotice }: ArchiveOptions) {
  const [pending, setPending] = useState<Task | null>(null);
  const [showArchived, setShowArchived] = useState(false);
  const [archived, setArchived] = useState<Task[]>([]);

  const loadArchived = useCallback(async () => {
    try {
      setArchived(await api.tasks({ statuses: ['archived'] }));
    } catch (cause) {
      onError(cause instanceof Error ? cause.message : 'failed to load archived tasks');
    }
  }, [onError]);

  useEffect(() => {
    if (showArchived) void loadArchived();
  }, [showArchived, loadArchived]);

  const request = useCallback(
    (key: string) => setPending(tasks.find((task) => task.key === key) ?? null),
    [tasks],
  );

  const decide = useCallback(
    async (decision: 'confirm' | 'cancel') => {
      const key = resolveDelete(pending, decision);
      setPending(null);
      if (!key) return;
      onError(null);
      try {
        const done = await api.archiveTask(key);
        onNotice(
          done.source === 'local' ? `Archived ${done.key}.` : `Closed ${done.key} on ${done.source}.`,
        );
      } catch (cause) {
        // The server leaves the task untouched on a forge failure: say so instead of failing quietly.
        onError(cause instanceof Error ? cause.message : 'failed to delete task');
      }
      await refresh();
    },
    [pending, refresh, onError, onNotice],
  );

  /** Archives a local task (or closes a forge issue) straight from the done column, without asking. */
  const archiveNow = useCallback(
    async (key: string) => {
      onError(null);
      try {
        const done = await api.archiveTask(key);
        onNotice(
          done.source === 'local' ? `Archived ${done.key}.` : `Closed ${done.key} on ${done.source}.`,
        );
      } catch (cause) {
        onError(cause instanceof Error ? cause.message : 'failed to archive task');
      }
      await refresh();
    },
    [refresh, onError, onNotice],
  );

  const restore = useCallback(
    async (key: string) => {
      onError(null);
      try {
        await api.restoreTask(key);
        onNotice(`Restored ${key}.`);
      } catch (cause) {
        onError(cause instanceof Error ? cause.message : 'failed to restore task');
      }
      await Promise.all([refresh(), loadArchived()]);
    },
    [refresh, loadArchived, onError, onNotice],
  );

  return { pending, showArchived, archived, setShowArchived, request, decide, archiveNow, restore };
}
