import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { tagsMapRequestSchema, tagsMapResponseSchema } from './tags-map';

// Shared with the Rust tests in fluid-core (tags_map.rs).
const fixtureDir = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts');
const load = (name: string): unknown =>
  JSON.parse(readFileSync(resolve(fixtureDir, name), 'utf8')) as unknown;

describe('tags map fixture', () => {
  it('parses nodes with their tags, containment and lifted edges', () => {
    const response = tagsMapResponseSchema.parse(load('tags-map.json'));
    const nodes = response.map?.nodes ?? [];
    expect(nodes.map((node) => node.kind)).toEqual(['crate', 'module', 'crate']);
    expect(nodes[1]?.parent).toBe('crate:model-core');
    expect(nodes[1]?.tags[0]?.origin).toBe('inherited');
    expect(response.map?.edges[0]).toEqual({
      from: 'crate:model-analysis',
      to: 'crate:model-core',
      weight: 7,
    });
    expect(response.map?.changedRoots).toEqual(['crate:model-core']);
  });

  it('parses a typed failure with no map', () => {
    const response = tagsMapResponseSchema.parse({
      state: 'failed',
      generation: '',
      modelLanguages: [],
      problem: { code: 'no_project', message: 'none' },
    });
    expect(response.map).toBeUndefined();
  });

  it('rejects an unknown tag origin and an unknown mode', () => {
    const tag = { tagId: 'a:b', conceptId: 'a', origin: 'guessed' };
    const response = load('tags-map.json') as { map: { nodes: { tags: unknown[] }[] } };
    response.map.nodes[0]?.tags.push(tag);
    expect(tagsMapResponseSchema.safeParse(response).success).toBe(false);
    expect(tagsMapRequestSchema.safeParse({ roots: [], expanded: [], mode: 'x' }).success).toBe(
      false,
    );
  });
});
