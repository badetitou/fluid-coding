import {
  projectListSchema,
  projectPatchSchema,
  projectSchema,
  type Project,
  type ProjectPatch,
} from '@fluid-coding/contracts';
import { apiMode, getJson, sendJson } from './client';

const needsServer = 'Saving project settings needs the server: run with VITE_API_MODE=server.';

const demoProject = projectSchema.parse({
  id: 'fluid-coding-demo',
  name: 'fluid-coding',
  workspaceRoot: '/',
  repos: [{ key: 'fluid-coding', path: '.' }],
  activeRepo: 'fluid-coding',
});

/** Validated seam for listing and activating the projects owned by fluid-server. */
export const projectsApi = {
  list(): Promise<Project[]> {
    if (apiMode === 'mock') return Promise.resolve([demoProject]);
    return getJson<unknown>('/projects').then((value) => projectListSchema.parse(value));
  },

  activate(id: string): Promise<Project> {
    if (apiMode === 'mock') return Promise.resolve(demoProject);
    return sendJson<unknown>(`/projects/${encodeURIComponent(id)}/activate`, 'POST', {}).then(
      (value) => projectSchema.parse(value),
    );
  },

  /** PATCHes the Rust project patch contract. The mock cannot rewrite a real manifest. */
  update(id: string, patch: ProjectPatch): Promise<Project> {
    const body = projectPatchSchema.parse(patch);
    if (apiMode === 'mock') return Promise.reject(new Error(needsServer));
    return sendJson<unknown>(`/projects/${encodeURIComponent(id)}`, 'PATCH', body).then((value) =>
      projectSchema.parse(value),
    );
  },
};
