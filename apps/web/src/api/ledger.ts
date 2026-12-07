import {
  ledgerFindingsSchema,
  ledgerResponseSchema,
  verifyResponseSchema,
  type LedgerFindings,
  type LedgerRequest,
  type LedgerResponse,
  type PluginFindings,
  type VerifyResponse,
} from '@fluid-coding/contracts';
import { mockLedger } from '../mock/ledger';
import { mockVerify } from '../mock/verify';
import { apiMode, getJson, sendJson } from './client';

/** The Finding Ledger and verification routes (ADR-0066). Mock mode keeps an in-memory ledger. */
export const ledgerApi = {
  get(): Promise<LedgerResponse> {
    if (apiMode === 'mock') return mockLedger.get();
    return getJson<unknown>('/review/ledger').then((value) => ledgerResponseSchema.parse(value));
  },

  /** `ifRevision` guards the write; a stale one is refused with code `revision_conflict`. */
  put(request: LedgerRequest): Promise<LedgerResponse> {
    if (apiMode === 'mock') return mockLedger.put(request);
    return sendJson<unknown>('/review/ledger', 'PUT', request).then((value) => ledgerResponseSchema.parse(value));
  },

  /** Applies blind first, dismissals, probation and the per-rule cut to a `findings` answer. */
  view(answer: PluginFindings): Promise<LedgerFindings> {
    if (apiMode === 'mock') return mockLedger.view(answer);
    return sendJson<unknown>('/review/ledger/view', 'POST', answer).then((value) => ledgerFindingsSchema.parse(value));
  },

  /** Loopback only; runs the project's test command and an agent, so it can take minutes. */
  verify(answer: PluginFindings, findingIds: string[]): Promise<VerifyResponse> {
    if (apiMode === 'mock') return mockVerify(answer, findingIds);
    return sendJson<unknown>('/review/verify', 'POST', { answer, findingIds }).then((value) => verifyResponseSchema.parse(value));
  },
};
