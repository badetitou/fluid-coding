import { nowSchema, type Now } from '@fluid-coding/contracts';
import { mockNow } from '../mock/now';
import { apiMode, getJson } from './client';

// Home ("Now") seam: mock-first, /api/now when VITE_API_MODE=server. The response is zod-validated.
export const nowApi = {
  get(): Promise<Now> {
    if (apiMode === 'mock') return Promise.resolve(nowSchema.parse(mockNow));
    return getJson<unknown>('/now').then((value) => nowSchema.parse(value));
  },
};
