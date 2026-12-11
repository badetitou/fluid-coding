import type { KeyboardEvent } from 'react';
import { TimelineBar } from './TimelineBar';
import type { TimelineLayout, TimelineMode } from './model';

interface TimelinePlotProps {
  layout: TimelineLayout;
  mode: TimelineMode;
  zoomId: string | null;
  /** Draws the "now" line at the end of the run. */
  live: boolean;
  onZoom(id: string | null): void;
}

/** The axis and the bars. It scrolls sideways on a narrow screen instead of squeezing the bars. */
export function TimelinePlot({ layout, mode, zoomId, live, onZoom }: TimelinePlotProps) {
  const nowAt = ((layout.totalMs - layout.domain.from) / (layout.domain.to - layout.domain.from)) * 100;
  return (
    <div className="overflow-x-auto" role="group" aria-label="Run timeline">
      <div
        key={zoomId ?? 'all'}
        className="relative min-w-[640px] px-3 pb-3 motion-safe:animate-in motion-safe:fade-in-0 motion-safe:duration-200"
      >
        <div className="relative h-6 border-b text-xs text-muted-foreground" aria-hidden="true">
          {layout.ticks.map((tick) => (
            <span key={tick.label} className="absolute top-1 -translate-x-0 pl-1 tabular-nums" style={{ left: `${tick.left}%` }}>
              {tick.label}
            </span>
          ))}
        </div>
        <div className="relative mt-2" style={{ height: layout.height }}>
          {layout.ticks.map((tick) => (
            <span key={tick.label} aria-hidden="true" className="absolute inset-y-0 w-px bg-border/60" style={{ left: `${tick.left}%` }} />
          ))}
          {layout.bars.map((bar) => (
            <TimelineBar key={bar.id} bar={bar} mode={mode} zoomed={bar.id === zoomId} onZoom={onZoom} />
          ))}
          {live && nowAt >= 0 && nowAt <= 100 ? (
            <span aria-hidden="true" className="pointer-events-none absolute -top-2 bottom-0 w-px bg-primary" style={{ left: `${nowAt}%` }}>
              <span className="absolute -top-0.5 -left-[3px] size-[7px] rounded-full bg-primary" />
            </span>
          ) : null}
        </div>
      </div>
    </div>
  );
}
