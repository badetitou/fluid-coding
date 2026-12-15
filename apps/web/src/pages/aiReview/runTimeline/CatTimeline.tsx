import { useEffect, useRef, useState } from 'react';
import type { CatDataset } from '@fluid-coding/contracts';
import type { Timeline } from '@evref-bl/coding-agent-timeline/viewer';
import { useThemeMode } from './useThemeMode';

/**
 * CAT's timeline in three parts: header on top, timeline main, panel at the side (under the timeline on
 * narrow widths). The viewer chunk loads on mount; a new dataset goes through `replaceData`, and data the
 * viewer refuses is said in an alert beside the unchanged timeline.
 */
export function CatTimeline({ dataset }: { dataset: CatDataset }) {
  const header = useRef<HTMLDivElement>(null);
  const main = useRef<HTMLDivElement>(null);
  const side = useRef<HTMLDivElement>(null);
  const viewer = useRef<Timeline | null>(null);
  const shown = useRef(dataset);
  const mode = useThemeMode();
  const modeRef = useRef(mode);
  modeRef.current = mode;
  const [problem, setProblem] = useState<string | null>(null);
  /** Bumped to start the viewer again after a failed start, when a new dataset arrives. */
  const [attempt, setAttempt] = useState(0);
  const startFailed = useRef(false);

  useEffect(() => {
    let cancelled = false;
    startFailed.current = false;
    import('@evref-bl/coding-agent-timeline/viewer').then(
      ({ createTimeline }) => {
        if (cancelled) return;
        try {
          viewer.current = createTimeline({
            data: shown.current,
            theme: modeRef.current,
            surfaces: { header: header.current, timeline: main.current, panel: side.current },
          });
          setProblem(null);
        } catch (reason) {
          startFailed.current = true;
          setProblem(`The timeline could not start: ${String(reason)}`);
        }
      },
      (reason: unknown) => {
        if (cancelled) return;
        startFailed.current = true;
        setProblem(`The timeline viewer could not be loaded: ${String(reason)}`);
      },
    );
    return () => {
      cancelled = true;
      viewer.current?.destroy();
      viewer.current = null;
    };
  }, [attempt]);

  useEffect(() => {
    if (dataset === shown.current) return;
    shown.current = dataset;
    if (!viewer.current) {
      if (startFailed.current) setAttempt((n) => n + 1);
      return;
    }
    try {
      viewer.current.replaceData(dataset);
      setProblem(null);
    } catch (reason) {
      setProblem(`The timeline refused the new data and still shows the previous run: ${String(reason)}`);
    }
  }, [dataset]);

  useEffect(() => {
    viewer.current?.setTheme(mode);
  }, [mode]);

  return (
    <div className="flex min-h-0 min-w-0 flex-1 flex-col gap-2">
      {problem ? <p className="task-error" role="alert">{problem}</p> : null}
      <div ref={header} className="min-w-0" />
      <div className="flex min-h-[28rem] min-w-0 flex-1 flex-col gap-2 md:flex-row">
        <div ref={main} className="min-h-[24rem] min-w-0 flex-[2_1_0%]" />
        <div ref={side} className="min-h-[16rem] min-w-0 flex-[1_1_0%] md:max-w-[26rem]" />
      </div>
    </div>
  );
}
