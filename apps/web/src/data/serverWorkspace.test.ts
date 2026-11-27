import { describe, expect, it } from 'vitest';
import { serverWorkspace } from './serverWorkspace';
import type {
  AgentSession,
  ChangesResponse,
  CodeGraph,
  CodeMatrix,
  Impact,
  ReviewCheck,
  TagAssignment,
} from '@fluid-coding/contracts';

const health = {
  status: 'ok',
  service: 'fluid-server',
  version: '0.1.0',
  contract: 1,
  dataSource: 'real' as const,
  generation: 'real:model',
  projectId: 'model',
  projectCount: 2,
  warnings: ['index warning'],
  symbols: 42,
  cells: 2,
  layers: 1,
  domains: 2,
  tags: 3,
  tasks: 7,
  changedFileCount: 1,
};

const matrix: CodeMatrix = {
  generation: 'real:model',
  lens: 'layer-domain',
  layers: [{ id: 'business', label: 'Business', order: 1 }],
  domains: ['tags', 'review'],
  cells: [
    { id: 'business:tags', layer: 'business', domain: 'tags', size: 3, symbolKeys: ['k:TagStore'] },
    { id: 'business:review', layer: 'business', domain: 'review', size: 2, symbolKeys: [] },
  ],
  edges: [{ from: 'business:tags', to: 'business:review', weight: 2 }],
  warnings: [],
};

const impact: Impact = {
  base: 'main',
  head: null,
  changedFiles: ['src/tags/TagStore.ts'],
  changedSymbols: [],
  changedCells: ['business:tags'],
  impactedCells: [{ id: 'business:review', distance: 1 }],
  warnings: [],
};

const graph: CodeGraph = {
  entities: [{ key: 'k:TagStore', kind: 'class', name: 'TagStore', file: 'src/tags/TagStore.ts', external: false }],
  relations: [],
};

const changes: ChangesResponse = {
  files: [
    {
      path: 'model/src/a.rs',
      status: 'modified',
      additions: 1,
      deletions: 1,
      lines: [{ kind: 'del', old: 3, text: 'old' }],
    },
  ],
  tree: [
    {
      path: 'model/src',
      label: 'model/src/',
      kind: 'folder',
      additions: 1,
      deletions: 1,
      files: 1,
      children: [
        {
          path: 'model/src/a.rs',
          label: 'a.rs',
          kind: 'file',
          status: 'modified',
          additions: 1,
          deletions: 1,
          files: 1,
          children: [],
        },
      ],
    },
  ],
};

const checks: ReviewCheck[] = [{ id: 'index', label: 'index', status: 'warn', message: '1 indexer warnings', evidence: ['w'] }];

const sessions: AgentSession[] = [
  {
    id: 's-1',
    provider: 'claude-code',
    model: null,
    title: 'Add tag orphan detection',
    status: 'review',
    files: 2,
    additions: null,
    deletions: null,
    note: '',
  },
];

const tags: TagAssignment[] = [
  {
    version: 1,
    id: 'tag-1',
    target: { key: 'k:TagStore', kind: 'class', name: 'TagStore', file: 'src/tags/TagStore.ts' },
    tags: { role: 'core' },
    provenance: { by: 'agent', at: '2026-11-25T00:00:00Z' },
    status: 'proposed',
  },
  {
    version: 1,
    id: 'tag-2',
    target: { key: 'k:Old', kind: 'class', name: 'Old' },
    tags: {},
    provenance: { by: 'human', at: '2026-11-25T00:00:00Z' },
    status: 'rejected',
  },
];

describe('serverWorkspace', () => {
  const repo = { name: 'Model', root: '/work/model', remoteUrl: 'https://github.com/badetitou/Model.git', branch: 'feature/x', ahead: 2, base: 'main' };
const ws = serverWorkspace({ health, matrix, impact, graph, tags, changes, checks, sessions, repo });

  it('keeps the active project identity for project switching', () => {
    expect(ws.projectId).toBe('model');
  });

  it('marks changed and impacted cells from the impact payload', () => {
    expect(ws.cells.find((cell) => cell.id === 'business:tags')).toMatchObject({ changed: true });
    expect(ws.cells.find((cell) => cell.id === 'business:review')).toMatchObject({
      changed: false,
      distance: 1,
    });
  });

  it('keeps only symbols the graph knows, with their tags', () => {
    expect(ws.glyphs['business:tags']).toEqual([
      { key: 'k:TagStore', name: 'TagStore', kind: 'class', file: 'src/tags/TagStore.ts', tags: ['core'] },
    ]);
    expect(ws.glyphs['business:review']).toEqual([]);
  });

  it('passes the server role of a symbol through and omits it for source', () => {
    const withRole = serverWorkspace({
      health,
      matrix,
      impact,
      graph: {
        ...graph,
        entities: graph.entities.map((entity) =>
          entity.key === 'k:TagStore' ? { ...entity, role: 'test' as const } : entity,
        ),
      },
      tags,
      changes,
      checks,
      sessions,
      repo,
    });
    expect(withRole.glyphs['business:tags']?.[0]?.role).toBe('test');
    expect(ws.glyphs['business:tags']?.[0]).not.toHaveProperty('role');
  });

  it('drops rejected tags and maps the rest to the shell row shape', () => {
    expect(ws.tags).toEqual([
      {
        id: 'tag-1',
        target: 'TagStore',
        kind: 'class',
        file: 'src/tags/TagStore.ts',
        tags: { role: 'core' },
        provenance: 'agent',
        status: 'proposed',
      },
    ]);
  });

  it('passes checks, sessions and diffs through from the server, keeping unknowns null', () => {
    expect(ws.checks).toEqual([
      { id: 'index', label: 'index', status: 'warn', message: '1 indexer warnings', evidence: ['w'] },
    ]);
    expect(ws.sessions[0]).toMatchObject({ model: null, additions: null });
    expect(ws.fileChanges[0]).toMatchObject({ path: 'model/src/a.rs', status: 'modified' });
    expect(ws.fileChanges[0]?.lines[0]).toEqual({ kind: 'del', old: 3, text: 'old' });
    expect(ws.fileTree[0]).toMatchObject({ label: 'model/src/', files: 1 });
    expect(ws.fileTree[0]?.children[0]?.status).toBe('modified');
  });

  it('returns empty lists when the server has nothing to report', () => {
    const empty = serverWorkspace({ health, matrix, impact, graph, tags: [], changes: { files: [], tree: [] }, checks: [], sessions: [], repo: { name: null, root: null, remoteUrl: null, branch: null, ahead: null, base: 'main' } });
    expect(empty.checks).toEqual([]);
    expect(empty.sessions).toEqual([]);
    expect(empty.fileChanges).toEqual([]);
    expect(empty.fileTree).toEqual([]);
  });

  it('carries the source, generation and warnings from health', () => {
    expect(ws.source).toBe('real');
    expect(ws.generation).toBe('real:model');
    expect(ws.health).toEqual(health);
    expect(ws.warnings).toEqual(['index warning']);
    expect(ws.repo).toMatchObject({ name: 'Model', base: 'main', branch: 'feature/x', ahead: 2, root: '/work/model', remoteUrl: 'https://github.com/badetitou/Model.git' });
  });
});
