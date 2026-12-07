import {
  reviewStateResponseSchema,
  type MarkKind,
  type ReviewStateOp,
  type ReviewStateResponse,
  type ReviewStatus,
} from '@fluid-coding/contracts';
import { apiMode, getJson, sendJson } from './client';

/**
 * Review progress seam (ADR-0065): `GET/PUT /api/review/state`, validated with the contract schema.
 * Mock mode keeps an in-memory store seeded from `seedPaths`; server mode calls the live route.
 */
export type ReviewProgress = ReviewStateResponse;
export type ReviewProgressOp = ReviewStateOp;
export type { MarkKind, ReviewStatus };

const parseProgress = (value: unknown): ReviewProgress => reviewStateResponseSchema.parse(value);

function totalsOf(files: ReviewProgress['files']): ReviewProgress['totals'] {
  const totals = { files: files.length, unviewed: 0, viewed: 0, skimmed: 0, changed: 0 };
  for (const file of files) totals[file.status] += 1;
  return totals;
}

/** Pure: the state after the ops, as the server would answer. Used by the mock and the optimistic update. */
export function applyOps(state: ReviewProgress, ops: readonly ReviewProgressOp[], now = new Date().toISOString()): ReviewProgress {
  if (ops.length === 0) return state;
  const files = state.files.map((file) => {
    const op = [...ops].reverse().find((candidate) => candidate.path === file.path);
    if (!op) return file;
    if (op.op === 'clear') return { ...file, status: 'unviewed' as const, kind: null, markedAt: null, headAtMark: null };
    return { ...file, status: op.kind, kind: op.kind, markedAt: now, headAtMark: 'mock' };
  });
  return { ...state, revision: state.revision + 1, files, totals: totalsOf(files) };
}

let mockStore: ReviewProgress | null = null;

/** Demo marks: the first file viewed, the second edited since, the third skimmed. */
function seedMock(paths: readonly string[]): ReviewProgress {
  const seed: ReviewStatus[] = ['viewed', 'changed', 'skimmed'];
  const files = paths.map((path) => {
    const status = seed[paths.indexOf(path)] ?? 'unviewed';
    const kind: MarkKind | null = status === 'unviewed' ? null : status === 'skimmed' ? 'skimmed' : 'viewed';
    return {
      path,
      status,
      kind,
      hash: null,
      markedAt: kind ? '2026-12-07T09:10:40Z' : null,
      headAtMark: kind ? 'mock' : null,
    };
  });
  return {
    version: 1,
    key: { project: 'mock', repo: '.', base: 'main', branch: 'mock' },
    revision: 1,
    recovered: false,
    totals: totalsOf(files),
    files,
    orphans: [],
    rollups: null,
  };
}

export const reviewProgressApi = {
  get(seedPaths: readonly string[]): Promise<ReviewProgress> {
    if (apiMode === 'mock') {
      mockStore ??= seedMock(seedPaths);
      return Promise.resolve(mockStore);
    }
    return getJson<unknown>('/review/state').then(parseProgress);
  },

  apply(ops: readonly ReviewProgressOp[], ifRevision: number): Promise<ReviewProgress> {
    if (apiMode === 'mock') {
      mockStore = applyOps(mockStore ?? seedMock([]), ops);
      return Promise.resolve(mockStore);
    }
    return sendJson<unknown>('/review/state', 'PUT', { ifRevision, ops }).then(parseProgress);
  },

  /** Test hook: forget the mock marks. */
  resetMock(): void {
    mockStore = null;
  },
};
