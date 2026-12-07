import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import {
  reviewRevisionConflictSchema,
  reviewStateRequestSchema,
  reviewStateResponseSchema,
} from './review-state';

// Shared with the Rust tests (crates/fluid-core/src/review_state/tests.rs).
const fixture = JSON.parse(
  readFileSync(
    resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts/review-state.json'),
    'utf8',
  ),
) as unknown;

describe('review state contract', () => {
  it('parses the shared fixture with every status, an orphan and no roll-ups', () => {
    const state = reviewStateResponseSchema.parse(fixture);
    expect(new Set(state.files.map((file) => file.status))).toEqual(
      new Set(['unviewed', 'viewed', 'skimmed', 'changed']),
    );
    expect(state.orphans).toHaveLength(1);
    expect(state.rollups).toBeNull();
    expect(state.files.find((file) => file.hash === null)?.status).toBe('skimmed');
  });

  it('parses roll-ups per layer and cell', () => {
    const counts = { total: 9, unviewed: 4, viewed: 5, skimmed: 0, changed: 0 };
    const state = reviewStateResponseSchema.parse({
      ...(fixture as object),
      rollups: {
        layers: [{ layer: 'domain', ...counts }],
        cells: [{ layer: 'domain', cell: 'review', ...counts }],
      },
    });
    expect(state.rollups?.cells[0]?.cell).toBe('review');
  });

  it('accepts mark and clear and refuses a client hash or an unknown field', () => {
    const ok = reviewStateRequestSchema.parse({
      ifRevision: 7,
      ops: [
        { op: 'mark', path: 'a.rs', kind: 'viewed' },
        { op: 'clear', path: 'b.rs' },
      ],
    });
    expect(ok.ops).toHaveLength(2);
    const forged = { ops: [{ op: 'mark', path: 'a.rs', kind: 'viewed', hash: 'x' }] };
    expect(reviewStateRequestSchema.safeParse(forged).success).toBe(false);
    expect(reviewStateRequestSchema.safeParse({ ops: [], extra: 1 }).success).toBe(false);
    expect(reviewStateRequestSchema.safeParse({ ops: [{ op: 'mark', path: 'a', kind: 'unviewed' }] }).success).toBe(false);
  });

  it('parses a revision conflict carrying the current state', () => {
    const conflict = reviewRevisionConflictSchema.parse({
      error: 'the review state changed since it was read',
      code: 'revision_conflict',
      state: fixture,
    });
    expect(conflict.state.revision).toBe(7);
  });
});
