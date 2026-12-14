import {
  taskBriefSchema,
  taskDraftSchema,
  taskDropRequestSchema,
  taskDropResponseSchema,
  taskIntakeReplySchema,
  taskCommentRequestSchema,
  taskIntakeRequestSchema,
  taskIntakeStartSchema,
  taskPath,
  taskProviderManifestSchema,
  taskQuery as taskQueryString,
  startTaskResponseSchema,
  archiveTaskResponseSchema,
  taskSchema,
  taskWarningSchema,
  type ArchiveTaskResponse,
  type StartTaskResponse,
  type Task,
  type TaskBrief,
  type TaskContext,
  type TaskDraft,
  type TaskDropColumn,
  type TaskDropResponse,
  type TaskIntakeMessage,
  type TaskIntakeReply,
  type TaskIntakeSetItem,
  type TaskIntakeStart,
  type TaskPatch,
  type TaskProviderManifest,
  type TaskWarning,
} from '@fluid-coding/contracts';
import { tasks as seedTasks } from '../mock/tasks';
import { buildLocalTask, filterTasks, type TaskQueryParams } from '../lib/tasksMock';
import { taskBrief as makeMockBrief } from '../lib/taskBrief';
import { apiMode, getJson, sendJson } from './client';

// Task seam: mock-first, /api/tasks when VITE_API_MODE=server. Responses are zod-validated.

const mockTasks: Task[] = [...seedTasks];

function briefQuery(context: TaskContext): string {
  const params = new URLSearchParams();
  if (context.filesToRead.length) params.set('files', context.filesToRead.join(','));
  if (context.commands.length) params.set('commands', context.commands.join(','));
  if (context.rules.length) params.set('rules', context.rules.join(','));
  const query = params.toString();
  return query ? `?${query}` : '';
}

export const api = {
  mode: apiMode,
  startTask(
    key: string,
    context: TaskContext = { filesToRead: [], commands: [], rules: [] },
  ): Promise<StartTaskResponse> {
    if (apiMode === 'mock') {
      return Promise.reject(new Error('Starting work needs the server: run with VITE_API_MODE=server.'));
    }
    return sendJson<unknown>(`/tasks/${taskPath(key)}/start${briefQuery(context)}`, 'POST', {}).then(
      (value) => startTaskResponseSchema.parse(value),
    );
  },
  /** Sends a reviewer's comment to the agent in the task worktree; the task returns to In Progress. */
  fixMergeConflict(key: string): Promise<StartTaskResponse> {
    if (apiMode === 'mock') {
      return Promise.reject(new Error('Merge conflict fixes need the server: run with VITE_API_MODE=server.'));
    }
    return sendJson<unknown>(`/tasks/${taskPath(key)}/fix-conflict`, 'POST', {}).then((value) =>
      startTaskResponseSchema.parse(value),
    );
  },
  commentTask(key: string, comment: string): Promise<StartTaskResponse> {
    if (apiMode === 'mock') {
      return Promise.reject(new Error('Review comments need the server: run with VITE_API_MODE=server.'));
    }
    const valid = taskCommentRequestSchema.parse({ comment });
    return sendJson<unknown>(`/tasks/${taskPath(key)}/comment`, 'POST', valid).then((value) =>
      startTaskResponseSchema.parse(value),
    );
  },
  /**
   * Runs the action of the column a card was dropped on (#98). The server decides the action and
   * refuses with the reason; the handoff context is only used when the drop starts work.
   */
  dropTask(
    key: string,
    column: TaskDropColumn,
    context: TaskContext,
  ): Promise<TaskDropResponse> {
    if (apiMode === 'mock') {
      return Promise.reject(new Error('Board actions need the server: run with VITE_API_MODE=server.'));
    }
    const body = taskDropRequestSchema.parse({
      column,
      files: context.filesToRead,
      commands: context.commands,
      rules: context.rules,
    });
    return sendJson<unknown>(`/tasks/${taskPath(key)}/drop`, 'POST', body).then((value) =>
      taskDropResponseSchema.parse(value),
    );
  },
  /** Starts the intake run; its progress is read from the conversation until the turn settles. */
  intakeTask(
    messages: TaskIntakeMessage[],
    conversationId?: string,
    currentSet: TaskIntakeSetItem[] = [],
    attachments: import('@fluid-coding/contracts').AttachmentRef[] = [],
  ): Promise<TaskIntakeStart> {
    if (apiMode === 'mock') {
      return Promise.reject(new Error('The task intake needs the server: run with VITE_API_MODE=server.'));
    }
    const valid = taskIntakeRequestSchema.parse({ messages, conversationId, currentSet, attachments });
    return sendJson<unknown>('/tasks/intake', 'POST', valid).then((value) =>
      taskIntakeStartSchema.parse(value),
    );
  },
  /** The settled answer, parsed by the server so `parse_reply` stays in one place. */
  intakeResult(conversationId: string): Promise<TaskIntakeReply> {
    if (apiMode === 'mock') {
      return Promise.reject(new Error('The task intake needs the server: run with VITE_API_MODE=server.'));
    }
    const id = encodeURIComponent(conversationId);
    return getJson<unknown>(`/tasks/intake/${id}`).then((value) => taskIntakeReplySchema.parse(value));
  },
  tasks(query: TaskQueryParams = {}): Promise<Task[]> {
    if (apiMode === 'mock') {
      return Promise.resolve(filterTasks(mockTasks, query));
    }
    return getJson<unknown>(`/tasks${taskQueryString(query)}`).then((value) =>
      taskSchema.array().parse(value),
    );
  },
  taskWarnings(): Promise<TaskWarning[]> {
    if (apiMode === 'mock') return Promise.resolve([]);
    return getJson<unknown>('/tasks/warnings').then((value) => taskWarningSchema.array().parse(value));
  },
  createTask(draft: TaskDraft): Promise<Task> {
    const valid = taskDraftSchema.parse(draft);
    if (apiMode === 'mock') {
      const task = buildLocalTask(valid, mockTasks, new Date().toISOString());
      mockTasks.push(task);
      return Promise.resolve(task);
    }
    return sendJson<Task>('/tasks', 'POST', valid).then((value) => taskSchema.parse(value));
  },
  patchTask(key: string, patch: TaskPatch): Promise<Task> {
    if (apiMode === 'mock') {
      const task = mockTasks.find((item) => item.key === key);
      if (!task) return Promise.reject(new Error(`unknown task ${key}`));
      Object.assign(task, patch, { updatedAt: new Date().toISOString() });
      return Promise.resolve(taskSchema.parse(task));
    }
    return sendJson<Task>(`/tasks/${taskPath(key)}`, 'PATCH', patch).then((value) =>
      taskSchema.parse(value),
    );
  },
  /** Local tasks are archived, forge issues are closed on the forge; failures reject. */
  archiveTask(key: string): Promise<ArchiveTaskResponse> {
    if (apiMode === 'mock') {
      const task = mockTasks.find((item) => item.key === key);
      if (!task) return Promise.reject(new Error(`unknown task ${key}`));
      task.status = task.source === 'local' ? 'archived' : 'done';
      return Promise.resolve({ task: taskSchema.parse(task), branchCleanup: null });
    }
    return sendJson<ArchiveTaskResponse>(`/tasks/${taskPath(key)}/archive`, 'POST', {}).then(
      (value) => archiveTaskResponseSchema.parse(value),
    );
  },
  restoreTask(key: string): Promise<Task> {
    if (apiMode === 'mock') {
      const task = mockTasks.find((item) => item.key === key);
      if (!task) return Promise.reject(new Error(`unknown task ${key}`));
      task.status = 'todo';
      return Promise.resolve(taskSchema.parse(task));
    }
    return sendJson<Task>(`/tasks/${taskPath(key)}/restore`, 'POST', {}).then((value) =>
      taskSchema.parse(value),
    );
  },
  /** Removes a local task's worktree and branch and archives the task; failures reject. */
  discardTask(key: string): Promise<Task> {
    if (apiMode === 'mock') return api.archiveTask(key).then((done) => done.task);
    return sendJson<Task>(`/tasks/${taskPath(key)}/discard`, 'POST', {}).then((value) =>
      taskSchema.parse(value),
    );
  },
  /** Merges an in-review local task's branch into the main checkout and marks it done; failures reject. */
  mergeTask(key: string): Promise<Task> {
    if (apiMode === 'mock') {
      const task = mockTasks.find((item) => item.key === key);
      if (!task) return Promise.reject(new Error(`unknown task ${key}`));
      task.status = 'done';
      return Promise.resolve(taskSchema.parse(task));
    }
    return sendJson<Task>(`/tasks/${taskPath(key)}/merge`, 'POST', {}).then((value) =>
      taskSchema.parse(value),
    );
  },
  taskBrief(key: string, context: TaskContext): Promise<TaskBrief> {
    if (apiMode === 'mock') {
      const task = mockTasks.find((item) => item.key === key);
      if (!task) return Promise.reject(new Error(`unknown task ${key}`));
      return Promise.resolve(makeMockBrief(task, context));
    }
    return getJson<unknown>(`/tasks/${taskPath(key)}/brief${briefQuery(context)}`).then((value) =>
      taskBriefSchema.parse(value),
    );
  },
  taskProviders(): Promise<TaskProviderManifest[]> {
    if (apiMode === 'mock') {
      return Promise.resolve(
        taskProviderManifestSchema.array().parse([
          { id: 'local', label: 'Local board', kind: 'local', capabilities: { read: true, create: true, update: true, moveStatus: true, subTasks: true, board: true, milestone: true, pullRequests: false } },
          { id: 'github', label: 'GitHub', kind: 'github', capabilities: { read: true, create: true, update: true, moveStatus: true, subTasks: true, board: true, milestone: true, pullRequests: true } },
          { id: 'gitlab', label: 'GitLab', kind: 'gitlab', capabilities: { read: true, create: true, update: true, moveStatus: true, subTasks: true, board: true, milestone: true, pullRequests: true } },
        ]),
      );
    }
    return getJson<unknown>('/tasks/providers').then((value) =>
      taskProviderManifestSchema.array().parse(value),
    );
  },
};
