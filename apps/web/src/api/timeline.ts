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

/** The server refuses more than this many sessions; the client says so instead of drawing a subset. */
export const MAX_TIMELINE_IDS = 20;

export class TooManyTimelineIdsError extends Error {
  constructor(readonly count: number) {
    super(`The timeline shows at most ${MAX_TIMELINE_IDS} sessions; ${count} were selected.`);
  }
}

/** `GET /api/session-analysis/timeline`: the selection as coding-agent-timeline data. */
export async function fetchTimelineDataset(ids: string[]): Promise<CatDataset> {
  // The server trims, skips blanks and de-duplicates before it counts; so does the client.
  const unique = [...new Set(ids.map((id) => id.trim()).filter((id) => id !== ''))];
  if (unique.length > MAX_TIMELINE_IDS) throw new TooManyTimelineIdsError(unique.length);
  const params = new URLSearchParams({ ids: unique.join(',') });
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
