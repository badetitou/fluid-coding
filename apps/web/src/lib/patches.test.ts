import { describe, expect, it } from 'vitest';
import {
  applyHunksToSource,
  applyPatchToFiles,
  hunkRows,
  parsePatchProposal,
  upsertFile,
} from './patches';

const proposal = parsePatchProposal({
  id: 'edit-1',
  taskKey: 'local:12',
  summary: 'Replace a line',
  files: [
    {
      path: 'src/a.ts',
      hunks: [{ oldStart: 2, oldLines: ['old'], newLines: ['new', 'extra'] }],
    },
  ],
});

describe('parsePatchProposal', () => {
  it('accepts a valid proposal and rejects one without files', () => {
    expect(proposal.files[0]?.path).toBe('src/a.ts');
    expect(() =>
      parsePatchProposal({ id: 'edit-2', taskKey: 'local:1', summary: 'empty', files: [] }),
    ).toThrow();
  });
});

describe('hunkRows', () => {
  it('flattens a hunk into header, deletion and additions with line numbers', () => {
    const file = proposal.files[0];
    if (!file) throw new Error('test fixture missing file');
    const rows = hunkRows(file);
    expect(rows.map((row) => row.kind)).toEqual(['hunk', 'del', 'add', 'add']);
    expect(rows[1]?.oldLine).toBe(2);
    expect(rows[2]?.newLine).toBe(2);
    expect(rows[3]?.text).toBe('extra');
  });
});

describe('applyHunksToSource', () => {
  it('replaces lines in place', () => {
    expect(applyHunksToSource('one\nold\nthree', proposal.files[0]?.hunks ?? [])).toBe(
      'one\nnew\nextra\nthree',
    );
  });

  it('mirrors a patch into the workspace and appends unknown paths', () => {
    const updated = applyPatchToFiles([{ path: 'src/a.ts', source: 'one\nold\nthree' }], proposal);
    expect(updated[0]?.source).toBe('one\nnew\nextra\nthree');

    const added = applyPatchToFiles([], {
      ...proposal,
      files: [{ path: 'src/new.ts', hunks: [], after: 'fresh' }],
    });
    expect(added).toEqual([{ path: 'src/new.ts', source: 'fresh' }]);
  });

  it('upserts a single file source', () => {
    const files = upsertFile([{ path: 'src/a.ts', source: 'before' }], {
      path: 'src/a.ts',
      source: 'after',
    });
    expect(files).toEqual([{ path: 'src/a.ts', source: 'after' }]);
  });
});
