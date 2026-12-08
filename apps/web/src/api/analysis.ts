import { pluginResultSchema, type PluginResult } from '@fluid-coding/contracts';
import { mockAiReviewCancel, mockAiReviewStart, isMockOnDemand } from '../mock/aiReview';
import { mockAnalysisResult } from '../mock/analysisResults';
import { apiMode, getJson, sendJson } from './client';

/** `GET /api/analysis/{id}/{result}`: `{ state, data }`. Mock mode answers the built-in results that have a review tab. */
export const analysisApi = {
  result(path: string): Promise<PluginResult> {
    if (apiMode === 'mock') {
      const mock = mockAnalysisResult(path);
      return mock ? Promise.resolve(mock) : Promise.reject(new Error('No mock for this analysis result.'));
    }
    return getJson<unknown>(path).then((value) => pluginResultSchema.parse(value));
  },

  /** `POST .../run`: the reviewer asked an on-demand analysis to run; answers when it ends. */
  start(path: string): Promise<PluginResult> {
    if (apiMode === 'mock' && isMockOnDemand(path)) return mockAiReviewStart();
    return sendJson<unknown>(`${path}/run`, 'POST', {}).then((value) => pluginResultSchema.parse(value));
  },

  /** `POST .../cancel`: stops the run in flight; the pending `start` then answers `failed` with code `canceled`. */
  cancel(path: string): Promise<{ canceled: boolean }> {
    if (apiMode === 'mock' && isMockOnDemand(path)) return Promise.resolve(mockAiReviewCancel());
    return sendJson<{ canceled: boolean }>(`${path}/cancel`, 'POST', {});
  },
};
