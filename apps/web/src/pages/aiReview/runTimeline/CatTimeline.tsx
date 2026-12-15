import { useEffect, useRef, useState } from 'react';
import type { CatDataset } from '@fluid-coding/contracts';
import { useThemeMode } from './useThemeMode';

/** The slice of coding-agent-timeline's `Timeline` this page uses. */
interface Viewer {
  replaceData(data: unknown): unknown;
  setTheme(theme: 'light' | 'dark'): void;
  destroy(): void;
}

/**
 * CAT's timeline in three parts: header on top, timeline main, panel at the side (under the timeline on
 * narrow widths). The viewer chunk loads on mount; a new dataset goes through `replaceData`, and data the
 * viewer refuses is said in an alert beside the unchanged timeline.
 */
export function CatTimeline({ dataset }: { dataset: CatDataset }) {
  const header = useRef<HTMLDivElement>(null);
  const main = useRef<HTMLDivElement>(null);
  const side = useRef<HTMLDivElement>(null);
  const viewer = useRef<Viewer | null>(null);
  const shown = useRef(dataset);
  const mode = useThemeMode();
  const modeRef = useRef(mode);
  modeRef.current = mode;
  const [problem, setProblem] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    import('@evref-bl/coding-agent-timeline/viewer').then(
      ({ createTimeline }) => {
        if (cancelled) return;
        try {
          viewer.current = createTimeline({
            data: shown.current,
            theme: modeRef.current,
            surfaces: { header: header.current, timeline: main.current, panel: side.current },
          });
        } catch (reason) {
          setProblem(`The timeline could not start: ${String(reason)}`);
        }
      },
      (reason: unknown) => {
        if (!cancelled) setProblem(`The timeline viewer could not be loaded: ${String(reason)}`);
      },
    );
    return () => {
      cancelled = true;
      viewer.current?.destroy();
      viewer.current = null;
    };
  }, []);

  useEffect(() => {
    if (dataset === shown.current) return;
    shown.current = dataset;
    if (!viewer.current) return;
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
