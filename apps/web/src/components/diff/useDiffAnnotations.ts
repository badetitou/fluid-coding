import { useCallback, useEffect, useState } from 'react';
import { pluginAnnotationsSchema, type PluginAnnotations } from '@fluid-coding/contracts';
import { analysisApi } from '../../api/analysis';
import { apiMode } from '../../api/client';
import { reviewTabs } from '../../api/reviewTabs';
import { mockAnnotations } from '../../mock/annotations';
import { resultPath, targetOf } from '../../pages/pluginResult/model';

export type AnnotationSource =
  | { phase: 'none' }
  | { phase: 'loading' }
  | { phase: 'error'; message: string }
  | { phase: 'ready'; answers: PluginAnnotations[]; unavailable: number };

/** Every plugin result bound to a review tab, read once; those that answer `annotations` are kept. */
async function load(): Promise<AnnotationSource> {
  if (apiMode === 'mock') return { phase: 'ready', answers: [mockAnnotations], unavailable: 0 };
  const catalog = await reviewTabs();
  const targets = catalog.tabs.flatMap((tab) => {
    const target = tab.renderer === 'plugin-result' ? targetOf(tab) : null;
    return target ? [target] : [];
  });
  if (targets.length === 0) return { phase: 'none' };
  const settled = await Promise.allSettled(targets.map((t) => analysisApi.result(resultPath(t))));
  const answers: PluginAnnotations[] = [];
  let unavailable = 0;
  let firstError: string | null = null;
  for (const entry of settled) {
    if (entry.status === 'rejected') {
      unavailable += 1;
      firstError ??= entry.reason instanceof Error ? entry.reason.message : String(entry.reason);
    } else if (entry.value.state !== 'ready') {
      unavailable += 1;
    } else {
      const parsed = pluginAnnotationsSchema.safeParse(entry.value.data);
      if (parsed.success) answers.push(parsed.data);
    }
  }
  if (answers.length === 0 && firstError !== null) return { phase: 'error', message: firstError };
  return answers.length === 0 && unavailable === 0 ? { phase: 'none' } : { phase: 'ready', answers, unavailable };
}

export function useDiffAnnotations(): [AnnotationSource, () => void] {
  const [source, setSource] = useState<AnnotationSource>({ phase: 'loading' });
  const [round, setRound] = useState(0);
  const retry = useCallback(() => {
    setSource({ phase: 'loading' });
    setRound((r) => r + 1);
  }, []);
  useEffect(() => {
    let live = true;
    load().then(
      (next) => live && setSource(next),
      (error: unknown) => live && setSource({ phase: 'error', message: error instanceof Error ? error.message : String(error) }),
    );
    return () => {
      live = false;
    };
  }, [round]);
  return [source, retry];
}
