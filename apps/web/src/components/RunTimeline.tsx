import type { RunStep } from '@fluid-coding/contracts';
import { useNow } from '../hooks/useNow';
import { relativeAge } from '../lib/relativeAge';
import { RunTimelineStep } from './RunTimelineStep';

interface RunTimelineProps {
  steps: RunStep[];
  /** The run is moving: ages tick and the newest step is highlighted. */
  live: boolean;
}

/** The last tool calls of a run, newest last. Ages tick every second while live, every 30 s once settled. */
export function RunTimeline({ steps, live }: RunTimelineProps) {
  const now = useNow(live, true);
  return (
    <ol className="grid" aria-label="Recent tool calls" data-slot="run-timeline">
      {steps.map((step, index) => (
        <RunTimelineStep
          key={`${step.at}-${index}`}
          label={step.label}
          age={relativeAge(now, step.at)}
          current={live && index === steps.length - 1}
          last={index === steps.length - 1}
        />
      ))}
    </ol>
  );
}
