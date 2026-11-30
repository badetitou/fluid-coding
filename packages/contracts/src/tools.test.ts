import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { toolCatalogSchema, toolDescriptorSchema } from './tools';

const fixtureDir = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts');

function loadTools(): unknown {
  return JSON.parse(readFileSync(resolve(fixtureDir, 'tools.json'), 'utf8')) as unknown;
}

describe('tool catalogue fixture', () => {
  it('parses every descriptor served by the Rust route', () => {
    const tools = toolCatalogSchema.parse(loadTools());

    expect(tools).toHaveLength(15);
    expect(new Set(tools.map((tool) => tool.name)).size).toBe(tools.length);
    expect(tools.every((tool) => tool.summary.length > 0)).toBe(true);
  });

  it('marks only routes with a real write endpoint as write', () => {
    const tools = toolCatalogSchema.parse(loadTools());
    const writes = tools.filter((tool) => tool.access === 'write').map((tool) => tool.name);

    expect(writes).toEqual(['upsert_tag', 'propose_patch']);
    expect(tools.map((tool) => tool.name)).not.toContain('cell_symbols');
    expect(tools.map((tool) => tool.name)).not.toContain('get_diff');
  });

  it('marks open_url as browse: it changes the panel, never files', () => {
    const tools = toolCatalogSchema.parse(loadTools());
    const open = tools.find((tool) => tool.name === 'open_url');

    expect(open?.access).toBe('browse');
    expect(open?.params).toBe('url');
    expect(tools.filter((tool) => tool.access === 'browse').map((tool) => tool.name)).toEqual([
      'open_url',
    ]);
  });

  it('rejects an unknown access level', () => {
    const invalid = { name: 'x', summary: 'y', access: 'admin', params: '' };

    expect(toolDescriptorSchema.safeParse(invalid).success).toBe(false);
    expect(toolCatalogSchema.safeParse([invalid]).success).toBe(false);
  });
});
