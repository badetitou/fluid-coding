import { projectListSchema, projectSchema, type Project } from '@fluid-coding/contracts';
import { apiMode, getJson, sendJson } from './client';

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
};
