import { catDatasetSchema, catTimelineErrorCodeSchema, type CatDataset, type CatTimelineErrorCode } from '@fluid-coding/contracts';
import { getJson } from './client';

/** The server has nothing to draw for this selection; `code` says why, so the page can tell the cases apart. */
export class TimelineUnavailableError extends Error {
  constructor(
    message: string,
    readonly code: CatTimelineErrorCode,
  ) {
    super(message);
  }
}

/** `GET /api/session-analysis/timeline`: the selection as coding-agent-timeline data. */
export async function fetchTimelineDataset(ids: string[]): Promise<CatDataset> {
  const params = new URLSearchParams({ ids: ids.slice(0, 20).join(',') });
  try {
    const value = await getJson<unknown>(`/session-analysis/timeline?${params.toString()}`);
    return catDatasetSchema.parse(value);
  } catch (error) {
    // `getJson` throws an `ApiRequestError` whose `code` is the server's stable code.
    const code = error instanceof Error ? catTimelineErrorCodeSchema.safeParse((error as { code?: unknown }).code) : null;
    if (error instanceof Error && code?.success) throw new TimelineUnavailableError(error.message, code.data);
    throw error;
  }
}
