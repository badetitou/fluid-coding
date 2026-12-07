import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { ledgerFindingsSchema, ledgerRequestSchema, ledgerResponseSchema } from './ledger';

// Shared with the Rust tests (crates/fluid-core/src/ledger/tests.rs).
const fixture = JSON.parse(
  readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts/ledger.json'), 'utf8'),
) as { ledger: unknown; view: unknown };

describe('finding ledger contract', () => {
  it('parses the shared ledger fixture with a rule on probation', () => {
    const ledger = ledgerResponseSchema.parse(fixture.ledger);
    expect(ledger.blindFirst).toBe(true);
    expect(ledger.rules.find((rule) => rule.rule === 'agent.style')?.probation).toBe('probation');
  });

  it('parses the shared view fixture: collapsed rule with its reason, withheld, dismissed', () => {
    const view = ledgerFindingsSchema.parse(fixture.view);
    expect(view.rules.find((rule) => rule.collapsedReason !== null)?.shown).toBe(0);
    expect(view.withheld).toEqual([{ path: 'src/auth/login.ts', count: 2 }]);
    expect(view.dismissed).toBe(1);
  });

  it('rejects a collapsed rule that still lists findings', () => {
    const view = structuredClone(fixture.view) as { rules: { shown: number; collapsedReason: string | null }[] };
    const first = view.rules[0];
    if (!first) throw new Error('fixture has rules');
    first.collapsedReason = 'why';
    expect(ledgerFindingsSchema.safeParse(view).success).toBe(false);
  });

  it('accepts the three ops and refuses a client time', () => {
    const ok = {
      ifRevision: 2,
      ops: [
        { op: 'setBlindFirst', on: true },
        { op: 'record', findingId: 'f', rule: 'r', repeatKey: 'k', verdict: 'notAProblem' },
        { op: 'clear', findingId: 'f' },
      ],
    };
    expect(ledgerRequestSchema.safeParse(ok).success).toBe(true);
    expect(ledgerRequestSchema.safeParse({ ops: [{ op: 'clear', findingId: 'f', at: 'now' }] }).success).toBe(false);
  });
});
