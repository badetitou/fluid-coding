import { NowGrid } from './NowGrid';

/** Fixed heights per card position, so the first load does not shift the layout when data arrives. */
const HEIGHTS = [210, 230, 190, 260, 120, 140];

function SkeletonPanel({ height }: { height: number }) {
  return (
    <section className="panel now-skel" aria-hidden="true" style={{ height }}>
      <div className="panel-head">
        <span className="now-skel-bar now-skel-title" />
      </div>
      <div className="now-skel-body">
        <span className="now-skel-bar" style={{ width: '70%' }} />
        <span className="now-skel-bar" style={{ width: '45%' }} />
        <span className="now-skel-bar now-skel-button" />
      </div>
    </section>
  );
}

/** Placeholder for the first load: six panels in the same grid as the loaded page. */
export function NowSkeleton() {
  return (
    <div className="now-loading" aria-busy="true" role="status" aria-label="Loading Home">
      <NowGrid slots={HEIGHTS.map((height) => <SkeletonPanel key={height} height={height} />)} />
    </div>
  );
}
