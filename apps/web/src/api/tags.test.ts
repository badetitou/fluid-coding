import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const transport = vi.hoisted(() => ({ getJson: vi.fn(), sendJson: vi.fn() }));
vi.mock('./client', () => ({
  apiMode: 'server',
  apiBase: '/api',
  getJson: transport.getJson,
  sendJson: transport.sendJson,
}));

import { tagsApi } from './tags';

// The shared fixture (fixtures/contracts/tags.json) is what the Rust server's types produce.
const fixture = JSON.parse(
  readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), '../../../../fixtures/contracts/tags.json'), 'utf8'),
) as Record<string, unknown>;

const reply = (status: number, body: unknown) =>
  vi.fn().mockResolvedValue(new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } }));

describe('tags API seam', () => {
  beforeEach(() => {
    transport.getJson.mockReset();
    transport.sendJson.mockReset();
  });
  afterEach(() => vi.unstubAllGlobals());

  it('reads the catalog and the report from the server shapes', async () => {
    transport.getJson.mockResolvedValueOnce(fixture['catalog']).mockResolvedValueOnce(fixture['report']);
    await expect(tagsApi.catalog()).resolves.toMatchObject({ crates: ['model-core', 'model-cli'] });
    await expect(tagsApi.report()).resolves.toMatchObject({ orphans: [{ entity: 'model-core/old_module' }] });
    expect(transport.getJson).toHaveBeenNthCalledWith(1, '/tags');
    expect(transport.getJson).toHaveBeenNthCalledWith(2, '/tags/report');
  });

  it('sends the rule and the scope to the preview route', async () => {
    transport.sendJson.mockResolvedValue(fixture['preview']);
    await tagsApi.preview({ type: 'crate', pattern: 'core' }, ['crate']);
    expect(transport.sendJson).toHaveBeenCalledWith('/tags/preview', 'POST', {
      spec: { type: 'crate', pattern: 'core' },
      scope: ['crate'],
    });
  });

  it('turns a refused save into a value with every problem', async () => {
    vi.stubGlobal('fetch', reply(422, fixture['invalid']));
    const result = await tagsApi.save((fixture['catalog'] as { definitions: never }).definitions);
    expect(result).toMatchObject({ ok: false, errors: [{ code: 'invalid_glob', subject: 'r2' }] });
  });

  it('returns the new catalog after a good save and throws on any other failure', async () => {
    const definitions = (fixture['catalog'] as { definitions: never }).definitions;
    vi.stubGlobal('fetch', reply(200, fixture['catalog']));
    await expect(tagsApi.save(definitions)).resolves.toMatchObject({ ok: true });
    vi.stubGlobal('fetch', reply(500, { error: 'boom' }));
    await expect(tagsApi.save(definitions)).rejects.toThrow('/tags failed');
  });

  it('encodes the provider id in the path', async () => {
    transport.sendJson.mockResolvedValue({
      id: 'a/b',
      label: 'x',
      enabled: true,
      state: 'ok',
      computedAt: 1,
      error: null,
      entityCount: 0,
    });
    await tagsApi.recompute('a/b');
    expect(transport.sendJson).toHaveBeenCalledWith('/tags/providers/a%2Fb/recompute', 'POST', {});
  });
});
