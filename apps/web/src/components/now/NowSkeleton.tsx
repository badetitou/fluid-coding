import { Card } from '../ui/card';
import { Skeleton } from '../ui/skeleton';

/** Heights of the three blocks, so the first load does not shift the layout when data arrives. */
const HEIGHTS = [190, 150, 170];

function SkeletonPanel({ height }: { height: number }) {
  return (
    <Card data-slot="now-skel" aria-hidden="true" className="gap-0 py-0" style={{ height }}>
      <div className="border-b px-4 py-3.5">
        <Skeleton className="h-3 w-2/5" />
      </div>
      <div className="flex flex-col gap-2.5 px-4 py-3.5">
        <Skeleton className="h-2.5 w-[70%]" />
        <Skeleton className="h-2.5 w-[45%]" />
        <Skeleton className="mt-1 h-6.5 w-24" />
      </div>
    </Card>
  );
}

/** Placeholder for the first load: three panels in the same stack as the loaded page. */
export function NowSkeleton() {
  return (
    <div className="flex max-w-[860px] min-w-0 flex-col gap-3.5" aria-busy="true" role="status" aria-label="Loading Home">
      {HEIGHTS.map((height) => (
        <SkeletonPanel key={height} height={height} />
      ))}
    </div>
  );
}
