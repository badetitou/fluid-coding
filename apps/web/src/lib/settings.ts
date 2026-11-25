export interface Budget {
  path: string;
  budget: string;
  measured: string;
}

export const budgets: Budget[] = [
  { path: 'Cached matrix API p95', budget: '< 20 ms', measured: 'not measured' },
  { path: 'Impact, 100k LOC graph p95', budget: '< 100 ms', measured: 'not measured' },
  { path: 'Incremental re-index, one file', budget: '< 2 s', measured: 'not measured' },
  { path: 'Cold server start, small repo', budget: '< 150 ms', measured: 'not measured' },
  { path: 'First contentful paint, local', budget: '< 300 ms', measured: 'not measured' },
  { path: 'Initial JS, gzip', budget: '< 150 KB', measured: 'not measured' },
  { path: 'Map at 5,000 cells', budget: '60 fps', measured: 'not measured' },
  { path: 'Memory, 1M LOC', budget: '< 300 MB', measured: 'not measured' },
];

export type StorageKind = 'source' | 'cache';

export interface StorageEntry {
  path: string;
  kind: StorageKind;
  detail: string;
}

export const storageLayout: StorageEntry[] = [
  { path: '.fluid/taxonomy.json', kind: 'source', detail: 'Kinds, values and multi-select rules' },
  { path: '.fluid/tags/', kind: 'source', detail: 'One JSON file per durable tag' },
  { path: '.fluid/views/', kind: 'source', detail: 'Saved matrix and code lenses' },
  { path: '.fluid/checks/', kind: 'source', detail: 'Layer, cycle and tag rules' },
  { path: '.fluid/config.json', kind: 'source', detail: 'Workspace configuration' },
  { path: '.structure/rules.toml', kind: 'source', detail: 'Baseline layer/domain classifier' },
  { path: '.fluid-coding/cache/', kind: 'cache', detail: 'Graph, matrix and SQLite cache' },
  { path: '.fluid-coding/sessions/', kind: 'cache', detail: 'Chat history, audit and checkpoints' },
];
