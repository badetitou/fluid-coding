import { useEffect, useState } from 'react';
import type { CodeGraphView, Impact } from '@fluid-coding/contracts';
import { codeGraphApi } from '../../api/codeGraphView';
import { failureOf, type GraphFailure } from './model';

export type GraphState =
  | { status: 'loading' }
  | { status: 'ready'; view: CodeGraphView; impact: Impact }
  | { status: 'error'; failure: GraphFailure };

/** Reads the code graph and the impact together when the tab opens: one request each, no per-node reads. */
export function useCodeGraph(): GraphState {
  const [state, setState] = useState<GraphState>({ status: 'loading' });
  useEffect(() => {
    let current = true;
    Promise.all([codeGraphApi.view(), codeGraphApi.impact()])
      .then(([view, impact]) => {
        if (current) setState({ status: 'ready', view, impact });
      })
      .catch((error: unknown) => {
        if (current) setState({ status: 'error', failure: failureOf(error) });
      });
    return () => {
      current = false;
    };
  }, []);
  return state;
}
