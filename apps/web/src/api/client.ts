import {
  taskBriefSchema,
  taskDraftSchema,
  taskPath,
  taskProviderManifestSchema,
  taskQuery as taskQueryString,
  startTaskResponseSchema,
  taskSchema,
  taskWarningSchema,
  type StartTaskResponse,
  type Task,
  type TaskBrief,
  type TaskContext,
  type TaskDraft,
  type TaskPatch,
  type TaskProviderManifest,
  type TaskWarning,
} from '@fluid-coding/contracts';
import { tasks as seedTasks } from '../mock/tasks';
import { taskBrief as makeMockBrief } from '../lib/taskBrief';

// Typed seam between the web shell and the Rust workspace server.
// The prototype is mock-first: `VITE_API_MODE=server` flips these calls to /api.

export type ApiMode = 'mock' | 'server';

export type TaskQueryParams = Parameters<typeof taskQueryString>[0];

const mockTasks: Task[] = [...seedTasks];

export const generation = 'g-0128';
export const apiBase = '/api';

// Production bundles (the local .app and release builds) always talk to the Rust server; mock mode
// is only reachable from `pnpm dev` without VITE_API_MODE=server.
export const apiMode: ApiMode = import.meta.env.PROD
  ? 'server'
  : import.meta.env['VITE_API_MODE'] === 'server'
    ? 'server'
    : 'mock';

async function readError(response: Response, path: string): Promise<Error> {
  let detail = `${response.status} ${response.statusText}`;
  try {
    const body = await response.json();
    if (body && typeof body === 'object' && 'error' in body && typeof body.error === 'string') {
      detail = body.error;
    }
  } catch {
    // Keep the status text when the body is not JSON.
  }
  return new Error(`${path} failed: ${detail}`);
}

export async function sendJson<T>(
  path: string,
  method: 'POST' | 'PATCH',
  body: unknown,
): Promise<T> {
  const response = await fetch(`${apiBase}${path}`, {
    method,
    headers: { accept: 'application/json', 'content-type': 'application/json' },
    body: JSON.stringify(body),
  });
  if (!response.ok) {
    throw await readError(response, path);
  }
  return (await response.json()) as T;
}

export async function getJson<T>(path: string): Promise<T> {
  const response = await fetch(`${apiBase}${path}`, {
    headers: { accept: 'application/json' },
  });
  if (!response.ok) {
    throw await readError(response, path);
  }
  return (await response.json()) as T;
}

export async function deleteJson<T>(path: string): Promise<T> {
  const response = await fetch(`${apiBase}${path}`, {
    method: 'DELETE',
    headers: { accept: 'application/json' },
  });
  if (!response.ok) throw await readError(response, path);
  return (await response.json()) as T;
}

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
  startTask(key: string, context: TaskContext = { filesToRead: [], commands: [], rules: [] }): Promise<StartTaskResponse> {
    if (apiMode === 'mock') {
      return Promise.reject(new Error('Starting work needs the server: run with VITE_API_MODE=server.'));
    }
    return sendJson<unknown>(`/tasks/${taskPath(key)}/start${briefQuery(context)}`, 'POST', {}).then(
      (value) => startTaskResponseSchema.parse(value),
    );
  },
  tasks(query: TaskQueryParams = {}): Promise<Task[]> {
    if (apiMode === 'mock') {
      let result = [...mockTasks];
      if (query.source) result = result.filter((task) => task.source === query.source);
      if (query.statuses?.length) {
        result = result.filter((task) => query.statuses?.includes(task.status));
      }
      if (query.labels?.length) {
        result = result.filter((task) => query.labels?.some((label) => task.labels.includes(label)));
      }
      if (query.search) {
        const needle = query.search.toLowerCase();
        result = result.filter(
          (task) =>
            task.title.toLowerCase().includes(needle) || task.body.toLowerCase().includes(needle),
        );
      }
      return Promise.resolve(result);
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
      const number =
        Math.max(
          0,
          ...mockTasks
            .filter((task) => task.source === 'local' && task.number)
            .map((task) => task.number ?? 0),
        ) + 1;
      const now = new Date().toISOString();
      const task = taskSchema.parse({
        ...valid,
        // Mock mode has no forge accounts: `auto` always lands on the local kanban.
        source: 'local',
        version: 1,
        key: `local:${number}`,
        number,
        status: 'todo',
        children: [],
        assignees: [],
        createdAt: now,
        updatedAt: now,
        links: { symbols: [], cells: [], changes: [], pullRequests: [] },
      });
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
