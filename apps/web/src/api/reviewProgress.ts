import { apiMode, getJson, sendJson } from './client';

/**
 * Review progress seam (ADR-0065). The shapes mirror `GET/PUT /api/review/state`. Until the backend (#286)
 * ships its generated contract, the types live here and `parseProgress` checks the wire body by hand.
 * Mock mode keeps an in-memory store seeded from `seedPaths`; server mode calls the live route.
 */
export type MarkKind = 'viewed' | 'skimmed';
export type ReviewFileStatus = 'unviewed' | 'viewed' | 'skimmed' | 'changed';

export interface ReviewFileProgress {
  path: string;
  status: ReviewFileStatus;
  kind: MarkKind | null;
  markedAt: string | null;
  headAtMark: string | null;
}

export interface ReviewProgress {
  revision: number;
  /** The state file was unreadable and moved aside; marks started empty. */
  recovered: boolean;
  files: ReviewFileProgress[];
}

export type ReviewProgressOp =
  | { op: 'mark'; path: string; kind: MarkKind }
  | { op: 'clear'; path: string };

const statuses: readonly string[] = ['unviewed', 'viewed', 'skimmed', 'changed'];

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

/** Rejects anything that is not the documented body; the caller shows the failure instead of guessing. */
export function parseProgress(value: unknown): ReviewProgress {
  if (!isRecord(value) || typeof value['revision'] !== 'number' || !Array.isArray(value['files'])) {
    throw new Error('review state: unexpected response shape');
  }
  const files = value['files'].map((entry: unknown): ReviewFileProgress => {
    if (!isRecord(entry) || typeof entry['path'] !== 'string' || !statuses.includes(String(entry['status']))) {
      throw new Error('review state: unexpected file entry');
    }
    const kind = entry['kind'];
    return {
      path: entry['path'],
      status: entry['status'] as ReviewFileStatus,
      kind: kind === 'viewed' || kind === 'skimmed' ? kind : null,
      markedAt: typeof entry['markedAt'] === 'string' ? entry['markedAt'] : null,
      headAtMark: typeof entry['headAtMark'] === 'string' ? entry['headAtMark'] : null,
    };
  });
  return { revision: value['revision'], recovered: value['recovered'] === true, files };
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
  return { ...state, revision: state.revision + 1, files };
}

let mockStore: ReviewProgress | null = null;

/** Demo marks: the first file viewed, the second edited since, the third skimmed. */
function seedMock(paths: readonly string[]): ReviewProgress {
  const seed: ReviewFileStatus[] = ['viewed', 'changed', 'skimmed'];
  return {
    revision: 1,
    recovered: false,
    files: paths.map((path, index) => {
      const status = seed[index] ?? 'unviewed';
      const kind = status === 'unviewed' ? null : status === 'skimmed' ? 'skimmed' : 'viewed';
      const at = kind ? '2026-12-07T09:10:40Z' : null;
      return { path, status, kind, markedAt: at, headAtMark: kind ? 'mock' : null };
    }),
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
