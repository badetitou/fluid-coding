import { afterEach, describe, expect, it, vi } from 'vitest';

// The seam only talks to the server outside mock mode, so force it for this file.
vi.mock('./client', async (importOriginal) => ({ ...(await importOriginal<typeof import('./client')>()), apiMode: 'server' }));

const started = {
  taskKey: 'local:12', branch: 'b', worktree: '/w', created: true, reused: false,
  agent: 'a', conversationId: 'c1', prompt: 'p',
};

afterEach(() => vi.unstubAllGlobals());

describe('Start Work with a team', () => {
  it('sends the team as a query on start, and leaves it off otherwise', async () => {
    const fetchMock = vi.fn(async () => new Response(JSON.stringify(started)));
    vi.stubGlobal('fetch', fetchMock);
    const { api } = await import('./tasks');
    await api.startTask('local:12', undefined, 'core').catch(() => undefined);
    await api.startTask('local:12').catch(() => undefined);
    const urls = fetchMock.mock.calls.map((call) => String((call as unknown[])[0]));
    expect(urls[0]).toContain('/start?team=core');
    expect(urls[1]).not.toContain('team=');
  });

  it('sends the team in the drop body', async () => {
    const fetchMock = vi.fn(async () => new Response('{}'));
    vi.stubGlobal('fetch', fetchMock);
    const { api } = await import('./tasks');
    const context = { filesToRead: [], commands: [], rules: [] };
    await api.dropTask('local:12', 'doing', context, 'core').catch(() => undefined);
    const init = (fetchMock.mock.calls[0] as unknown[])[1] as { body: string };
    expect(JSON.parse(init.body).team).toBe('core');
  });
});
