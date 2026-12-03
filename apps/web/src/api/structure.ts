import { structureMatrixSchema, type StructureMatrix } from '@fluid-coding/contracts';
import { mockStructureMatrix } from '../mock/structureMatrix';
import { ApiRequestError, apiMode, getJson } from './client';

/** Validated seam for `GET /api/structure/matrix`: the server's matrix, checked at the boundary. */
export const structureApi = {
  matrix(): Promise<StructureMatrix> {
    if (apiMode === 'mock') return Promise.resolve(mockStructureMatrix);
    return getJson<unknown>('/structure/matrix').then((value) => {
      const parsed = structureMatrixSchema.safeParse(value);
      if (!parsed.success) {
        throw new ApiRequestError('structure matrix does not match the contract', 'invalid_response');
      }
      return parsed.data;
    });
  },
};
