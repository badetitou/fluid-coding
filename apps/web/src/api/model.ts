import {
  modelAnalysisSchema,
  modelStatusSchema,
  type ModelAnalysis,
  type ModelStatus,
} from '@fluid-coding/contracts';
import { getJson } from './client';

// Project code model (ADR-0063): built by the Rust server with badetitou/model. Server-only, no mock.
export const modelApi = {
  /** Never waits for a build: `state` says whether the Model is indexing, ready or failed. */
  status(): Promise<ModelStatus> {
    return getJson<unknown>('/model/status').then((value) => modelStatusSchema.parse(value));
  },
  /** Cycles, top degrees and unused entities; refused with 409 while the Model is indexing. */
  analysis(): Promise<ModelAnalysis> {
    return getJson<unknown>('/model/analysis').then((value) => modelAnalysisSchema.parse(value));
  },
};
