import { reviewStateSchema, type ReviewState } from '@fluid-coding/contracts';
import { apiMode, getJson, sendJson } from './client';

const mainOnly: ReviewState = { active: null, options: [] };

/** Validated seam for the branch the views read: `null` branch returns to the main checkout. */
export const reviewApi = {
  get(): Promise<ReviewState> {
    if (apiMode === 'mock') return Promise.resolve(mainOnly);
    return getJson<unknown>('/review').then((value) => reviewStateSchema.parse(value));
  },

  select(branch: string | null): Promise<ReviewState> {
    if (apiMode === 'mock') return Promise.resolve(mainOnly);
    return sendJson<unknown>('/review', 'POST', { branch }).then((value) =>
      reviewStateSchema.parse(value),
    );
  },
};
