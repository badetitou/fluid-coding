import { describe, expect, it } from 'vitest';
import {
  agentSessionSchema,
  changedFileSchema,
  changesResponseSchema,
  millerSchema,
  repoViewSchema,
  reviewCheckSchema,
} from './workspace';

describe('workspace wire contracts', () => {
  it('accepts a diff with numbered lines and rejects an unknown status', () => {
    const diff = {
      path: 'model/src/a.rs',
      status: 'modified',
      additions: 1,
      deletions: 1,
      lines: [{ kind: 'del', old: 3, text: 'old' }],
    };
    expect(changedFileSchema.parse(diff).lines[0]?.old).toBe(3);
    expect(() => changedFileSchema.parse({ ...diff, status: 'renamed' })).toThrow();
  });

  it('parses a batched changes answer with a collapsed folder and its files', () => {
    const answer = changesResponseSchema.parse({
      files: [
        { path: 'src/a/b/x.ts', status: 'modified', additions: 1, deletions: 0, lines: [] },
      ],
      tree: [
        {
          path: 'src/a/b',
          label: 'src/a/b/',
          kind: 'folder',
          additions: 1,
          deletions: 0,
          files: 1,
          children: [
            {
              path: 'src/a/b/x.ts',
              label: 'x.ts',
              kind: 'file',
              status: 'modified',
              additions: 1,
              deletions: 0,
              files: 1,
              children: [],
            },
          ],
        },
      ],
    });
    expect(answer.tree[0]?.label).toBe('src/a/b/');
    expect(answer.tree[0]?.children[0]?.status).toBe('modified');
    expect(() =>
      changesResponseSchema.parse({
        files: [],
        tree: [{ path: 'x', label: 'x/', kind: 'unknown', additions: 0, deletions: 0, files: 0, children: [] }],
      }),
    ).toThrow();
  });

  it('keeps unknown session numbers null instead of zero', () => {
    const session = agentSessionSchema.parse({
      id: 's-1',
      provider: 'fake',
      model: null,
      title: 'Explain',
      status: 'idle',
      files: 0,
      additions: null,
      deletions: null,
      note: '',
    });
    expect(session.additions).toBeNull();
  });

  it('parses a check and defaults missing evidence', () => {
    expect(reviewCheckSchema.parse({ id: 'index', label: 'index', status: 'pass' }).evidence).toEqual([]);
  });

  it('parses a miller listing with a selected class and its source', () => {
    const miller = millerSchema.parse({
      packages: [{ name: 'model/src', count: 4 }],
      selectedPackage: 'model/src',
      classes: [{ key: 'k:A', name: 'A', file: 'model/src/a.rs', tags: ['core'] }],
      selectedClass: 'k:A',
      methods: [],
      file: 'model/src/a.rs',
      code: [{ n: 1, text: 'fn main() {}' }],
    });
    expect(miller.selectedClass).toBe('k:A');
  });
});

describe('repo view contract', () => {
  it('keeps an unknown branch null rather than guessing', () => {
    const view = repoViewSchema.parse({ name: null, root: null, remoteUrl: null, branch: null, ahead: null, base: 'main' });
    expect(view.branch).toBeNull();
    expect(view.remoteUrl).toBeNull();
  });

  it('accepts a remote URL for the top bar platform link', () => {
    const view = repoViewSchema.parse({
      name: 'Model',
      root: '/work/model',
      remoteUrl: 'https://github.com/badetitou/Model.git',
      branch: 'main',
      ahead: 0,
      base: 'main',
    });
    expect(view.remoteUrl).toBe('https://github.com/badetitou/Model.git');
  });
});
