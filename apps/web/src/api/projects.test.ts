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

  it('sends a validated PATCH and parses the rewritten project', async () => {
    const patch = {
      settings: {
        defaultTrust: 'edit' as const,
        plugins: ['ts-static'],
        tags: ['core', 'frontend'],
        taskProviders: ['local'],
      },
    };
    transport.sendJson.mockResolvedValueOnce({ ...project, ...patch });
    const updated = await projectsApi.update('atlas', patch);
    expect(updated.settings.tags).toEqual(['core', 'frontend']);
    expect(transport.sendJson).toHaveBeenCalledWith('/projects/atlas', 'PATCH', patch);
  });

  it('refuses an invalid patch before reaching the server', () => {
    expect(() =>
      projectsApi.update('atlas', { settings: { defaultTrust: 'read-only' } } as never),
    ).toThrow();
    expect(transport.sendJson).not.toHaveBeenCalled();
  });
});
