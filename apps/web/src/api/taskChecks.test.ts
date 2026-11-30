import { beforeEach, describe, expect, it, vi } from 'vitest';

const transport = vi.hoisted(() => ({ getJson: vi.fn(), sendJson: vi.fn(), deleteJson: vi.fn() }));
vi.mock('./client', () => ({
  apiMode: 'server',
  apiBase: '/api',
  getJson: transport.getJson,
  sendJson: transport.sendJson,
  deleteJson: transport.deleteJson,
}));

import { taskChecks } from './taskChecks';

describe('task checks API seam in server mode', () => {
  beforeEach(() => {
    transport.getJson.mockReset();
  });

  it('reads every visible key in one grouped request', async () => {
    const checks = { 'github:o/r#1': 'success', 'github:o/r#2': 'failure' };
    transport.getJson.mockResolvedValue({ checks });
    await expect(taskChecks(['github:o/r#1', 'github:o/r#2'])).resolves.toEqual(checks);
    expect(transport.getJson).toHaveBeenCalledTimes(1);
    expect(transport.getJson).toHaveBeenCalledWith(
      '/tasks/checks?keys=github%3Ao%2Fr%231%2Cgithub%3Ao%2Fr%232',
    );
  });

  it('does not call the server with an empty key set', async () => {
    await expect(taskChecks([])).resolves.toEqual({});
    expect(transport.getJson).not.toHaveBeenCalled();
  });

  it('propagates a failed read instead of returning an empty map', async () => {
    transport.getJson.mockRejectedValue(new Error('/tasks/checks failed: 502'));
    await expect(taskChecks(['github:o/r#1'])).rejects.toThrow('/tasks/checks failed: 502');
  });
});
