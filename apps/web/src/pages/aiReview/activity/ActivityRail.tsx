import type { RailLane, RowStatus } from './model';
import { cn } from '@/lib/utils';

export const LANE_PX = 16;

interface ActivityRailProps {
  lanes: RailLane[];
  /** Lane count of the whole list, so every row's rail has the same width. */
  width: number;
  status: RowStatus;
}

/** The branching rail of one row: a vertical line per open lane, and the dot on the row's own lane. */
export function ActivityRail({ lanes, width, status }: ActivityRailProps) {
  const own = lanes.at(-1)?.lane ?? 0;
  return (
    <div aria-hidden="true" className="relative self-stretch" style={{ width: width * LANE_PX }}>
      {lanes.map(({ lane, start, end }) => (
        <span
          key={lane}
          className="absolute w-px bg-primary/60"
          style={{ left: lane * LANE_PX + 5, top: start ? '50%' : 0, bottom: end ? '50%' : 0 }}
        />
      ))}
      <span
        className={cn(
          'absolute top-1/2 size-[9px] -translate-y-1/2 rounded-full bg-primary',
          status === 'failed' && 'bg-destructive',
          status === 'running' && 'motion-safe:animate-pulse',
        )}
        style={{ left: own * LANE_PX + 1 }}
      />
    </div>
  );
}
