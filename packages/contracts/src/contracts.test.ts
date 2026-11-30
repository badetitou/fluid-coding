import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import {
  changeBriefSchema,
  codeMatrixSchema,
  languageProviderSchema,
  mcpToolNameSchema,
  mcpTools,
  pharoConfigSchema,
  tagAssignmentSchema,
  startTaskResponseSchema,
  taskDraftSchema,
} from './index';

const fixtureDir = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts');

const target = {
  key: 'scip-typescript npm fluid 0.0.0 src/tags/`TagStore.ts`/TagStore#',
  kind: 'class' as const,
  name: 'TagStore',
  file: 'src/tags/TagStore.ts',
};

describe('tagAssignmentSchema', () => {
  it('accepts a human tag with a note', () => {
    const parsed = tagAssignmentSchema.parse({
      version: 1,
      id: 'tagstore-a1b2c3d4',
      target,
      tags: { layer: 'business', domain: 'tags', concern: ['core'] },
      note: 'Owns tag persistence.',
      provenance: { by: 'human', author: 'benoit', at: '2026-11-25T10:00:00Z' },
    });
    expect(parsed.status).toBe('accepted');
    expect(parsed.tags.layer).toBe('business');
  });

  it('rejects a tag without a stable key', () => {
    const result = tagAssignmentSchema.safeParse({
      version: 1,
      id: 'x',
      target: { kind: 'class', name: 'X' },
      tags: {},
      provenance: { by: 'human', at: '2026-11-25T10:00:00Z' },
    });
    expect(result.success).toBe(false);
  });
});

describe('codeMatrixSchema', () => {
  it('applies defaults for edges and warnings', () => {
    const matrix = codeMatrixSchema.parse({
      generation: 'g1',
      layers: [{ id: 'business', label: 'business', order: 1 }],
      domains: ['tags'],
      cells: [{ id: 'business:tags', layer: 'business', domain: 'tags', size: 3 }],
    });
    expect(matrix.edges).toEqual([]);
    expect(matrix.warnings).toEqual([]);
    expect(matrix.cells[0]?.symbolKeys).toEqual([]);
  });
});

describe('changeBriefSchema', () => {
  it('accepts the deterministic facts of a brief', () => {
    const brief = changeBriefSchema.parse({
      version: 1,
      id: 'cb-1',
      base: 'main',
      head: null,
      createdAt: '2026-11-25T10:00:00Z',
      files: [{ path: 'src/tags/orphans.ts', status: 'added', additions: 42, deletions: 0 }],
      symbols: { changed: [{ key: 'k', name: 'applyTag', kind: 'method' }] },
      cells: { changed: ['business:tags'], impacted: [{ id: 'persistence:tags', distance: 1 }] },
      tags: { touched: ['TagStore'] },
      checks: [{ id: 'layer', label: 'Layer rule', status: 'fail', evidence: ['business/tags -> entry'] }],
      risk: { level: 'medium', factors: [{ id: 'cross-layer', label: 'Cross-layer edge', weight: 0.6 }] },
    });
    expect(brief.symbols.added).toEqual([]);
    expect(brief.risk.level).toBe('medium');
  });
});

describe('languageProviderSchema', () => {
  it('accepts a live Pharo provider with PLexus config', () => {
    const provider = languageProviderSchema.parse({
      id: 'pharo-live',
      label: 'Pharo (live image)',
      languages: ['pharo'],
      mode: 'live',
      capabilities: { symbols: true, relations: true, tests: true, eval: true, images: true, writes: true },
      config: { mode: 'plexus', project: '.' },
    });
    expect(provider.capabilities.images).toBe(true);
  });

  it('matches the shared pharo-live manifest and its live capabilities', () => {
    const fixture = JSON.parse(
      readFileSync(resolve(fixtureDir, 'pharo-live-provider.json'), 'utf8'),
    ) as unknown;
    const provider = languageProviderSchema.parse(fixture);
    expect(provider.id).toBe('pharo-live');
    expect(provider.mode).toBe('live');
    expect(provider.capabilities).toMatchObject({
      images: true,
      tests: true,
      eval: true,
      writes: true,
    });
    expect(provider.config).toMatchObject({
      mode: 'plexus',
      command: ['npx', '--yes', '@evref-bl/plexus', 'mcp', '--project', '.'],
      project: '.',
    });
    expect(languageProviderSchema.parse(JSON.parse(JSON.stringify(provider)))).toEqual(provider);
  });

  it('accepts both PLexus and direct HTTP configs', () => {
    const plexus = pharoConfigSchema.parse({ mode: 'plexus' });
    expect(plexus.mode).toBe('plexus');
    expect(plexus.mode === 'plexus' ? plexus.command : []).toEqual([
      'npx',
      '--yes',
      '@evref-bl/plexus',
      'mcp',
      '--project',
      '.',
    ]);
    expect(pharoConfigSchema.parse({ mode: 'http' }).mode).toBe('http');
  });
});

describe('mcpTools', () => {
  it('parses an impact result from an external agent tool call', () => {
    const output = mcpTools.getImpact.output.parse({
      changedFiles: ['src/tags/orphans.ts'],
      changedCells: ['business:tags'],
      impactedCells: [{ id: 'business:review', distance: 1 }],
    });
    expect(output.impactedCells[0]?.distance).toBe(1);
  });

  it('rejects a tag proposal without a target key', () => {
    const result = mcpTools.proposeTag.input.safeParse({
      target: { kind: 'class', name: 'TagStore' },
      tags: { layer: 'business' },
    });
    expect(result.success).toBe(false);
  });

  it('validates task tools', () => {
    const input = mcpTools.listTasks.input.parse({
      statuses: ['todo', 'in_progress'],
      source: 'local',
    });
    expect(input.limit).toBe(200);
    expect(mcpTools.getTask.input.parse({ key: 'local:12' }).key).toBe('local:12');
    expect(() => mcpTools.getTask.input.parse({ key: '' })).toThrow();
  });

  it('registers every advertised tool name', () => {
    const registered = Object.values(mcpTools).map((tool) => tool.name);
    expect(registered).toHaveLength(mcpToolNameSchema.options.length);
    for (const name of mcpToolNameSchema.options) {
      expect(registered).toContain(name);
    }
  });

  it('parses a diff with hunks and a tag listing with the computed orphan flag', () => {
    const diff = mcpTools.getDiff.output.parse({
      base: 'main',
      files: [
        {
          path: 'src/codegraph/SymbolLinker.ts',
          status: 'modified',
          additions: 1,
          deletions: 1,
          hunks: [
            {
              header: '@@ -10,1 +10,2 @@',
              lines: [
                { kind: 'remove', oldLine: 10, text: 'return modelKey === structureKey;' },
                {
                  kind: 'add',
                  newLine: 10,
                  text: 'return this.byScip.get(modelKey) ?? this.byFileAndName.get(structureKey) ?? null;',
                },
              ],
            },
          ],
        },
      ],
    });
    expect(diff.head).toBeNull();
    expect(diff.files[0]?.hunks[0]?.lines).toHaveLength(2);

    const listing = mcpTools.listTags.output.parse({
      total: 1,
      tags: [
        {
          tag: {
            version: 1,
            id: 'tagstore-a1b2c3d4e5f6a7b8',
            target,
            tags: { layer: 'business' },
            provenance: { by: 'human', at: '2026-11-25T10:00:00Z' },
          },
          orphaned: false,
        },
      ],
    });
    expect(listing.tags[0]?.tag.status).toBe('accepted');
    expect(listing.tags[0]?.orphaned).toBe(false);
    expect(mcpTools.listTags.input.parse({}).limit).toBe(200);
  });

  it('routes a task draft to the connected forge unless a target is explicit', () => {
    expect(taskDraftSchema.parse({ title: 'One issue' }).source).toBe('auto');
    expect(taskDraftSchema.parse({ title: 'One issue', source: 'github' }).source).toBe('github');
    expect(taskDraftSchema.safeParse({ title: 'One issue', source: 'jira' }).success).toBe(false);
  });

  it('validates the worktree-backed Start Work handoff', () => {
    const started = startTaskResponseSchema.parse({
      branch: '12-add-task-tracking',
      created: true,
      reused: false,
      worktree: '/repo/.fluid-coding/worktrees/local-12',
      conversationId: 'chat-1',
      agent: 'fluid',
    });
    expect(started.agent).toBe('fluid');
    expect(
      startTaskResponseSchema.safeParse({ ...started, conversationId: '' }).success,
    ).toBe(false);
  });
});
