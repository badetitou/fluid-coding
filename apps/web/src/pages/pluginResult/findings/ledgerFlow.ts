import type { LedgerFindings, LedgerOp, LedgerRequest, LedgerResponse, PluginFindings } from '@fluid-coding/contracts';
import { ApiRequestError } from '../../../api/client';

export interface Ledger {
  ledger: LedgerResponse;
  view: LedgerFindings;
}

/** The three ledger calls, as a seam so the flow below is testable without a server. */
export interface LedgerCalls {
  get: () => Promise<LedgerResponse>;
  put: (request: LedgerRequest) => Promise<LedgerResponse>;
  view: (answer: PluginFindings) => Promise<LedgerFindings>;
}

export const codeOf = (error: unknown): string | null => (error instanceof ApiRequestError ? error.code : null);

/**
 * Reads the ledger, then the view, one after the other. The server sets an unreadable file aside on the
 * first read it gets; read in parallel, the view could win that race and the ledger would say `recovered:
 * false`. Reading the ledger first keeps the "file was set aside" notice reliable.
 */
export async function readLedger(calls: LedgerCalls, answer: PluginFindings): Promise<Ledger> {
  const ledger = await calls.get();
  const view = await calls.view(answer);
  return { ledger, view };
}

export type WriteOutcome =
  | { kind: 'ok'; ledger: LedgerResponse; view: LedgerFindings }
  /** The write is on the server (new revision), but the list could not be refreshed. */
  | { kind: 'saved'; ledger: LedgerResponse; error: unknown }
  | { kind: 'failed'; error: unknown; code: string | null };

/**
 * One guarded write and the refresh that follows. The two are told apart: a refresh that fails after a
 * successful write must not look like an unsaved change, and the new revision must be kept so the next
 * write is not refused as a conflict.
 */
export async function writeLedger(calls: LedgerCalls, answer: PluginFindings, revision: number, ops: LedgerOp[]): Promise<WriteOutcome> {
  let ledger: LedgerResponse;
  try {
    ledger = await calls.put({ ifRevision: revision, ops });
  } catch (error) {
    return { kind: 'failed', error, code: codeOf(error) };
  }
  try {
    return { kind: 'ok', ledger, view: await calls.view(answer) };
  } catch (error) {
    return { kind: 'saved', ledger, error };
  }
}
