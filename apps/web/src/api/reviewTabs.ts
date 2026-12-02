import { reviewTabCatalogSchema, type ReviewTabCatalog } from '@fluid-coding/contracts';
import { mockReviewTabs } from '../mock/reviewTabs';
import { apiMode, getJson } from './client';

/** The review page's tabs: built-in tabs and the project's `.fluid/plugins/` review-tab plugins. */
export function reviewTabs(): Promise<ReviewTabCatalog> {
  if (apiMode === 'mock') return Promise.resolve(mockReviewTabs);
  return getJson<unknown>('/review/tabs').then((value) => reviewTabCatalogSchema.parse(value));
}
