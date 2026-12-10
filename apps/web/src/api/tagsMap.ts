import {
  tagsMapResponseSchema,
  type TagsMapRequest,
  type TagsMapResponse,
} from '@fluid-coding/contracts';
import { sendJson } from './client';

// The architectural map (ADR-0081). Server-only, no mock. The server picks the boxes and lifts the
// relations; every answer carries a typed `state`, so callers branch on it instead of catching.
export const tagsMapApi = {
  map(request: TagsMapRequest): Promise<TagsMapResponse> {
    return sendJson<unknown>('/analysis/tags/map', 'POST', request).then((value) =>
      tagsMapResponseSchema.parse(value),
    );
  },
};
