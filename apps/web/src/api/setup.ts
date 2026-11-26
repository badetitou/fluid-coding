import {
  setupApplyRequestSchema,
  setupApplyResultSchema,
  setupProposalSchema,
  setupRequestSchema,
  setupStatusSchema,
  type SetupApplyRequest,
  type SetupApplyResult,
  type SetupProposal,
  type SetupRequest,
  type SetupStatus,
} from '@fluid-coding/contracts';
import { apiMode, getJson, sendJson } from './client';
import { mockSetupApply, mockSetupProposal, mockSetupStatus } from '../lib/setupMock';

/** Validated seam for first-run setup: mock-first, /api when VITE_API_MODE=server. */
export const setupApi = {
  status(): Promise<SetupStatus> {
    if (apiMode === 'mock') return Promise.resolve(mockSetupStatus());
    return getJson<unknown>('/setup/status').then((value) => setupStatusSchema.parse(value));
  },

  propose(request: SetupRequest): Promise<SetupProposal> {
    const body = setupRequestSchema.parse(request);
    if (apiMode === 'mock') return Promise.resolve(mockSetupProposal(body));
    return sendJson<unknown>('/setup/propose', 'POST', body).then((value) =>
      setupProposalSchema.parse(value),
    );
  },

  apply(request: SetupApplyRequest): Promise<SetupApplyResult> {
    const body = setupApplyRequestSchema.parse(request);
    if (apiMode === 'mock') return Promise.resolve(mockSetupApply(body));
    return sendJson<unknown>('/setup/apply', 'POST', body).then((value) =>
      setupApplyResultSchema.parse(value),
    );
  },
};
