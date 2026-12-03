import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import {
  changeBriefSchema,
  mcpToolNameSchema,
  mcpTools,
  startTaskResponseSchema,
  taskDraftSchema,
} from './index';

const fixtureDir = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts');

describe('changeBriefSchema', () => {
  it('accepts the deterministic facts of a brief', () => {
    const brief = changeBriefSchema.parse({
      version: 1,
      id: 'cb-1',
      base: 'main',
      head: null,
      createdAt: '2026-11-25T10:00:00Z',
      files: [{ path: 'src/tags/orphans.ts', status: 'added', additions: 42, deletions: 0 }],
      checks: [{ id: 'layer', label: 'Layer rule', status: 'fail', evidence: ['business/tags -> entry'] }],
      risk: { level: 'medium', factors: [{ id: 'cross-layer', label: 'Cross-layer edge', weight: 0.6 }] },
    });
    expect(brief.checks[0]?.status).toBe('fail');
    expect(brief.risk.level).toBe('medium');
  });
});

describe('mcpTools', () => {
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

  it('parses a diff with hunks', () => {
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
