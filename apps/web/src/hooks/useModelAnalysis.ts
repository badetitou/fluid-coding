import { useEffect, useState, useSyncExternalStore } from 'react';
import { modelAnalysisPath } from '@fluid-coding/contracts';
import { apiMode, getJson } from '../api/client';
import {
  createModelAnalysisLoader,
  type ModelAnalysisLoader,
  type ModelAnalysisState,
} from '../lib/modelAnalysisLoader';

export type { ModelAnalysisState };

function makeLoader(): ModelAnalysisLoader {
  return createModelAnalysisLoader(() =>
    apiMode === 'mock'
      ? Promise.reject(new Error('The analysis needs the server: run with VITE_API_MODE=server.'))
      : getJson<unknown>(modelAnalysisPath),
  );
}

/**
 * Loads `/api/model/analysis` the first time `open` becomes true, once per mount. The server
 * caches the result per index generation and the client never recomputes it.
 */
export function useModelAnalysis(open: boolean): ModelAnalysisState {
  const [loader] = useState(makeLoader);
  const state = useSyncExternalStore(loader.subscribe, loader.getState);
  useEffect(() => {
    if (open) loader.start();
  }, [open, loader]);
  return state;
}
