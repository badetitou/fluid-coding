import { describe, expect, it } from 'vitest';
import { serverWorkspace } from './serverWorkspace';
import type { AgentSession, ChangesResponse, ReviewCheck } from '@fluid-coding/contracts';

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
  tasks: 7,
  changedFileCount: 1,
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

describe('serverWorkspace', () => {
  const repo = { name: 'Model', root: '/work/model', remoteUrl: 'https://github.com/badetitou/Model.git', branch: 'feature/x', ahead: 2, base: 'main' };
const ws = serverWorkspace({ health, changes, checks, sessions, repo });

  it('keeps the active project identity for project switching', () => {
    expect(ws.projectId).toBe('model');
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
    const empty = serverWorkspace({ health, changes: { files: [], tree: [] }, checks: [], sessions: [], repo: { name: null, root: null, remoteUrl: null, branch: null, ahead: null, base: 'main' } });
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
