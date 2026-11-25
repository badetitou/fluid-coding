import { describe, expect, it } from 'vitest';
import { parseHealth } from './health';

describe('health snapshot', () => {
  it('accepts a real-project health response', () => {
    expect(
      parseHealth({
        status: 'ok',
        dataSource: 'real',
        generation: 'real:atlas',
        warnings: ['git not found'],
        projectId: 'atlas',
      }),
    ).toEqual({
      dataSource: 'real',
      generation: 'real:atlas',
      warnings: ['git not found'],
      projectId: 'atlas',
    });
  });

  it('rejects missing or malformed fields', () => {
    expect(parseHealth(null)).toBeNull();
    expect(parseHealth({ dataSource: 'mock', generation: 'x', warnings: [], projectId: null })).toBeNull();
    expect(parseHealth({ dataSource: 'demo', generation: 1, warnings: [], projectId: null })).toBeNull();
    expect(parseHealth({ dataSource: 'demo', generation: 'x', warnings: [3], projectId: null })).toBeNull();
  });
});
