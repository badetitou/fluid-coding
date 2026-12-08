import { useCallback } from 'react';
import { analysisApi } from '../../api/analysis';
import { useStructureResource, type Resource } from '../structure/useStructureResource';
import { problemOf, resultPath, type Problem, type Target } from './model';

export interface Answer {
  state: 'indexing' | 'ready' | 'unsupported' | 'failed';
  data: unknown;
  problem: Problem | undefined;
}

export type PluginResource = Resource<Answer>;

/**
 * One plugin result with the typed states of the Structure routes: `loading`, `indexing` (asked again
 * with a backoff), `ready`, `unsupported`, `failed` and a transport `error`. `reload` starts over.
 */
export function usePluginResult(target: Target | null): [PluginResource, () => void] {
  const analysis = target?.analysis;
  const result = target?.result;
  const load = useCallback((): Promise<Answer> => {
    if (analysis === undefined || result === undefined) {
      return Promise.reject(new Error('This view is not bound to an analysis result.'));
    }
    return analysisApi.result(resultPath({ analysis, result })).then((answer): Answer => {
      // `idle` and `running` belong to an on-demand analysis, which has its own tab page.
      if (answer.state === 'idle' || answer.state === 'running') {
        throw new Error('This analysis runs on demand: use its Run action.');
      }
      return { state: answer.state, data: answer.data, problem: answer.state === 'ready' ? undefined : problemOf(answer.data) };
    });
  }, [analysis, result]);
  return useStructureResource(load);
}
