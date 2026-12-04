import { pluginResultSchema, type PluginResult } from '@fluid-coding/contracts';
import { getJson } from './client';

/** `GET /api/analysis/{id}/{result}` of an installed Analysis plugin: `{ state, data }`. Server-only, no mock. */
export const analysisApi = {
  result(path: string): Promise<PluginResult> {
    return getJson<unknown>(path).then((value) => pluginResultSchema.parse(value));
  },
};
