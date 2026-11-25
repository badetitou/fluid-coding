import { beforeEach, describe, expect, it, vi } from 'vitest';

const transport = vi.hoisted(() => ({ getJson: vi.fn(), sendJson: vi.fn() }));
vi.mock('./client', () => ({
  apiMode: 'server',
  getJson: transport.getJson,
  sendJson: transport.sendJson,
}));

import { projectsApi } from './projects';

const project = {
  id: 'atlas',
  name: 'Atlas',
  workspaceRoot: '/work/atlas',
  repos: [{ key: 'atlas', path: '.' }],
  activeRepo: 'atlas',
};

describe('projects API seam', () => {
  beforeEach(() => {
    transport.getJson.mockReset();
    transport.sendJson.mockReset();
  });

  it('lists validated configured projects', async () => {
    transport.getJson.mockResolvedValue([project]);
    await expect(projectsApi.list()).resolves.toMatchObject([{ id: 'atlas' }]);
    expect(transport.getJson).toHaveBeenCalledWith('/projects');
  });

  it('activates a project through the typed endpoint', async () => {
    transport.sendJson.mockResolvedValue(project);
    await expect(projectsApi.activate('atlas')).resolves.toMatchObject({ name: 'Atlas' });
    expect(transport.sendJson).toHaveBeenCalledWith('/projects/atlas/activate', 'POST', {});
  });

  it('rejects invalid project payloads', async () => {
    transport.getJson.mockResolvedValue([{ ...project, activeRepo: 'missing' }]);
    await expect(projectsApi.list()).rejects.toThrow();
  });
});
