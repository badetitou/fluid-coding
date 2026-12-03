import {
  codeGraphViewSchema,
  impactSchema,
  type CodeGraphView,
  type Impact,
} from '@fluid-coding/contracts';
import { mockCodeGraphView, mockGraphImpact } from '../mock/codeGraphView';
import { ApiRequestError, apiMode, getJson } from './client';

/** Validated seams for the Structure graph tab: the server's code graph and the impact overlay. */
export const codeGraphApi = {
  view(): Promise<CodeGraphView> {
    if (apiMode === 'mock') return Promise.resolve(mockCodeGraphView);
    return getJson<unknown>('/code-graph').then((value) =>
      checked(codeGraphViewSchema.safeParse(value), 'code graph'),
    );
  },

  impact(): Promise<Impact> {
    if (apiMode === 'mock') return Promise.resolve(mockGraphImpact);
    return getJson<unknown>('/impact').then((value) => checked(impactSchema.safeParse(value), 'impact'));
  },
};

function checked<T>(result: { success: true; data: T } | { success: false }, what: string): T {
  if (!result.success) {
    throw new ApiRequestError(`${what} does not match the contract`, 'invalid_response');
  }
  return result.data;
}
