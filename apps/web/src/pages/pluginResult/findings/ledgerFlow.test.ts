import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { ledgerFindingsSchema, ledgerResponseSchema } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { ApiRequestError } from '../../../api/client';
import { readLedger, writeLedger, type LedgerCalls } from './ledgerFlow';

const raw = JSON.parse(readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), '../../../../../../fixtures/contracts/ledger.json'), 'utf8')) as { ledger: unknown; view: unknown };
const ledger = ledgerResponseSchema.parse(raw.ledger);
const view = ledgerFindingsSchema.parse(raw.view);
const answer = { view: 'findings' as const, scope: 's', findings: [], shown: 0, total: 0, rules: [] };

function calls(over: Partial<LedgerCalls> = {}, log: string[] = []): LedgerCalls {
  return {
    get: async () => { log.push('get'); return ledger; },
    put: async () => { log.push('put'); return { ...ledger, revision: ledger.revision + 1 }; },
    view: async () => { log.push('view'); return view; },
    ...over,
  };
}

describe('readLedger', () => {
  it('reads the ledger before the view, so the first read sees a corrupt file', async () => {
    const log: string[] = [];
    await readLedger(calls({}, log), answer);
    expect(log).toEqual(['get', 'view']);
  });
});

describe('writeLedger', () => {
  it('returns the new ledger and view when both calls work', async () => {
    const out = await writeLedger(calls(), answer, 3, []);
    expect(out).toMatchObject({ kind: 'ok' });
    expect(out.kind === 'ok' && out.ledger.revision).toBe(4);
  });

  it('keeps a successful write when the refresh answers 500: saved, new revision, not "not saved"', async () => {
    const failing = calls({ view: async () => { throw new ApiRequestError('/review/ledger/view failed: 500 Internal Server Error'); } });
    const out = await writeLedger(failing, answer, 3, []);
    expect(out.kind).toBe('saved');
    expect(out.kind === 'saved' && out.ledger.revision).toBe(4);
  });

  it('reports a refused write with its code, so a conflict can reload', async () => {
    const refused = calls({ put: async () => { throw new ApiRequestError('conflict', 'revision_conflict'); } });
    const out = await writeLedger(refused, answer, 3, []);
    expect(out).toMatchObject({ kind: 'failed', code: 'revision_conflict' });
  });

  it('sends the revision it was given', async () => {
    let sent: number | undefined;
    await writeLedger(calls({ put: async (r) => { sent = r.ifRevision; return ledger; } }), answer, 9, []);
    expect(sent).toBe(9);
  });
});
