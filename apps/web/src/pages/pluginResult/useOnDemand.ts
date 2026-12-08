import { useCallback, useEffect, useRef, useState } from 'react';
import type { OnDemandIdle } from '@fluid-coding/contracts';
import { analysisApi } from '../../api/analysis';
import { interpret, refusal, type OnDemandView } from './onDemand';
import { resultPath, type Target } from './model';

const POLL_MS = 2000;

export interface OnDemand {
  view: OnDemandView;
  /** Asks the server to run; the view shows `running` until the run ends. */
  run: () => void;
  /** Stops the run in flight. */
  cancel: () => void;
}

/**
 * The state of an on-demand analysis: read once on mount, started by `run`, stopped by `cancel`. A run
 * that another tab or window started shows as `running`; it is read again every two seconds until it ends.
 */
export function useOnDemand(target: Target): OnDemand {
  const path = resultPath(target);
  const [view, setView] = useState<OnDemandView>({ phase: 'loading' });
  const live = useRef(true);
  // The last idle text, so `running` keeps naming the agent.
  const known = useRef<OnDemandIdle | null>(null);

  const show = useCallback((next: OnDemandView) => {
    if (!live.current) return;
    if (next.phase === 'idle' || next.phase === 'running') {
      known.current = next.idle ?? known.current;
      setView({ phase: next.phase, idle: known.current });
    } else {
      setView(next);
    }
  }, []);

  useEffect(() => {
    live.current = true;
    analysisApi.result(path).then((answer) => show(interpret(answer)), (error: unknown) => show(refusal(error)));
    return () => {
      live.current = false;
    };
  }, [path, show]);

  // A run that this page did not start: ask again until it ends.
  const running = view.phase === 'running';
  useEffect(() => {
    if (!running) return undefined;
    const timer = setInterval(() => {
      analysisApi.result(path).then(
        (answer) => {
          const next = interpret(answer);
          if (next.phase !== 'running') show(next);
        },
        (error: unknown) => show(refusal(error)),
      );
    }, POLL_MS);
    return () => clearInterval(timer);
  }, [running, path, show]);

  const run = useCallback(() => {
    show({ phase: 'running', idle: null });
    analysisApi.start(path).then((answer) => show(interpret(answer)), (error: unknown) => show(refusal(error)));
  }, [path, show]);

  const cancel = useCallback(() => {
    analysisApi.cancel(path).catch((error: unknown) => show(refusal(error)));
  }, [path, show]);

  return { view, run, cancel };
}
