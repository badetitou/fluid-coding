import { describe, expect, it } from 'vitest';
import { parseHealth } from './health';

const response = {
  status: 'ok',
  service: 'fluid-server',
  version: '0.1.0-alpha.3',
  contract: 1,
  dataSource: 'real',
  generation: 'real:atlas',
  projectId: 'atlas',
  projectCount: 3,
  warnings: ['git not found'],
  symbols: 128,
  cells: 12,
  layers: 4,
  domains: 3,
  tags: 17,
  tasks: 5,
  changedFiles: ['src/tags/TagStore.ts', 'src/review/Check.ts'],
};

const snapshot = {
  status: 'ok',
  service: 'fluid-server',
  version: '0.1.0-alpha.3',
  contract: 1,
  dataSource: 'real',
  generation: 'real:atlas',
  projectId: 'atlas',
  projectCount: 3,
  warnings: ['git not found'],
  symbols: 128,
  cells: 12,
  layers: 4,
  domains: 3,
  tags: 17,
  tasks: 5,
  changedFileCount: 2,
};

describe('health snapshot', () => {
  it('accepts a real-project health response and counts its changed paths', () => {
    expect(parseHealth(response)).toEqual(snapshot);
  });

  it('rejects missing or malformed fields', () => {
    expect(parseHealth(null)).toBeNull();
    expect(parseHealth({ ...response, dataSource: 'mock' })).toBeNull();
    expect(parseHealth({ ...response, generation: 1 })).toBeNull();
    expect(parseHealth({ ...response, warnings: [3] })).toBeNull();
    expect(parseHealth({ ...response, symbols: '128' })).toBeNull();
    expect(parseHealth({ ...response, contract: -1 })).toBeNull();
    expect(parseHealth({ ...response, changedFiles: 2 })).toBeNull();
    expect(parseHealth({ ...response, projectId: undefined })).toBeNull();
  });
});
