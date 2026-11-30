import { useEffect, useReducer } from 'react';
import {
  initialTaskChecksState,
  reduceTaskChecks,
  type TaskChecksState,
} from '../components/taskChecks/model';
import { taskChecks } from '../api/taskChecks';

// Task keys never contain this separator; it keeps the effect stable when a parent rebuilds the
// keys array inline on every render.
const SEPARATOR = '\u001f';

/** Stable identity of the visible keys, so a new array with the same cards is not a new read. */
export function taskChecksSignature(keys: string[]): string {
  return keys.join(SEPARATOR);
}

/**
 * Reads the grouped checks route once for the visible GitHub keys whenever the board refreshes.
 * `refreshToken` changes on a board reload or a card action; there is no per-card call and no timer.
 */
export function useTaskChecks(keys: string[], refreshToken: number): TaskChecksState {
  const [state, dispatch] = useReducer(reduceTaskChecks, initialTaskChecksState);
  const signature = taskChecksSignature(keys);

  useEffect(() => {
    let active = true;
    dispatch({ type: 'started' });
    taskChecks(signature ? signature.split(SEPARATOR) : []).then(
      (checks) => {
        if (active) dispatch({ type: 'succeeded', checks });
      },
      (reason: unknown) => {
        if (active) {
          dispatch({
            type: 'failed',
            message: reason instanceof Error ? reason.message : 'the forge could not be read',
          });
        }
      },
    );
    return () => {
      active = false;
    };
  }, [signature, refreshToken]);

  return state;
}
