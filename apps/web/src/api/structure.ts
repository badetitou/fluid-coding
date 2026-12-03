import {
  structureGraphResponseSchema,
  structureImpactResponseSchema,
  structureMatrixResponseSchema,
  type StructureGraphResponse,
  type StructureImpactResponse,
  type StructureMatrixResponse,
} from '@fluid-coding/contracts';
import { getJson } from './client';

// Structure over the project Model (ADR-0063 R3). Server-only, no mock. Every answer carries a typed
// `state` (`indexing`, `ready`, `unsupported`, `failed`), so callers branch on it instead of catching.
export const structureApi = {
  matrix(): Promise<StructureMatrixResponse> {
    return getJson<unknown>('/structure/matrix').then((value) =>
      structureMatrixResponseSchema.parse(value),
    );
  },
  graph(): Promise<StructureGraphResponse> {
    return getJson<unknown>('/structure/graph').then((value) =>
      structureGraphResponseSchema.parse(value),
    );
  },
  /** The working tree against the review base (or HEAD); empty when nothing changed. */
  impact(): Promise<StructureImpactResponse> {
    return getJson<unknown>('/structure/impact').then((value) =>
      structureImpactResponseSchema.parse(value),
    );
  },
};
