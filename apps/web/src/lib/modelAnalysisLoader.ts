import {
  modelAnalysisResponseSchema,
  type ModelAnalysisResponse,
} from '@fluid-coding/contracts';

export type ModelAnalysisState =
  | { status: 'idle' }
  | { status: 'loading' }
  | { status: 'error'; message: string }
  | { status: 'ready'; analysis: ModelAnalysisResponse };

export interface ModelAnalysisLoader {
  getState(): ModelAnalysisState;
  subscribe(listener: () => void): () => void;
  /** Fetches once; later calls are no-ops, whatever the outcome. */
  start(): void;
}

function failure(error: unknown): ModelAnalysisState {
  return { status: 'error', message: error instanceof Error ? error.message : 'unknown error' };
}

/**
 * Owns the one request of the Analysis section. It lives outside React effects so a state change
 * can never cancel or restart the fetch, and an invalid payload becomes an error state, not a
 * thrown exception.
 */
export function createModelAnalysisLoader(
  fetchJson: () => Promise<unknown>,
): ModelAnalysisLoader {
  let state: ModelAnalysisState = { status: 'idle' };
  const listeners = new Set<() => void>();
  const set = (next: ModelAnalysisState) => {
    state = next;
    listeners.forEach((listener) => listener());
  };

  return {
    getState: () => state,
    subscribe(listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    start() {
      if (state.status !== 'idle') return;
      set({ status: 'loading' });
      fetchJson().then(
        (value) => {
          const parsed = modelAnalysisResponseSchema.safeParse(value);
          set(
            parsed.success
              ? { status: 'ready', analysis: parsed.data }
              : { status: 'error', message: `Unexpected analysis payload: ${parsed.error.message}` },
          );
        },
        (error: unknown) => set(failure(error)),
      );
    },
  };
}
