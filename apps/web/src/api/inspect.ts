import { inspectResponseSchema, type InspectResponse } from '@fluid-coding/contracts';
import { mockInspect } from '../mock/inspect';
import { apiMode, getJson } from './client';

/**
 * `GET /api/inspect?key=`: what is known about one Model entity (ADR-0067). The answer is untrusted and
 * parsed with the zod contract. Refusals come as `ApiRequestError` with `entity_not_found`,
 * `model_indexing` or `model_failed` as code.
 */
export const inspectApi = {
  get(key: string): Promise<InspectResponse> {
    if (apiMode === 'mock') return Promise.resolve(mockInspect(key));
    return getJson<unknown>(`/inspect?key=${encodeURIComponent(key)}`).then((value) =>
      inspectResponseSchema.parse(value),
    );
  },
};
