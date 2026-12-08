import { describe, expect, it } from 'vitest';
import { upsertFile } from './patches';

describe('upsertFile', () => {
  it('upserts a single file source', () => {
    const files = upsertFile([{ path: 'src/a.ts', source: 'before' }], {
      path: 'src/a.ts',
      source: 'after',
    });
    expect(files).toEqual([{ path: 'src/a.ts', source: 'after' }]);
  });
});
