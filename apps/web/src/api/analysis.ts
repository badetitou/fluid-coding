import { pluginResultSchema, type PluginResult } from '@fluid-coding/contracts';
import { mockAnalysisResult } from '../mock/analysisResults';
import { apiMode, getJson } from './client';

/** `GET /api/analysis/{id}/{result}`: `{ state, data }`. Mock mode answers the built-in results that have a review tab. */
export const analysisApi = {
  result(path: string): Promise<PluginResult> {
    if (apiMode === 'mock') {
      const mock = mockAnalysisResult(path);
      return mock ? Promise.resolve(mock) : Promise.reject(new Error('No mock for this analysis result.'));
    }
    return getJson<unknown>(path).then((value) => pluginResultSchema.parse(value));
  },
};
