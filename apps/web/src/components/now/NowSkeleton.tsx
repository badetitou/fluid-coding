/** Heights of the three blocks, so the first load does not shift the layout when data arrives. */
const HEIGHTS = [190, 150, 170];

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

/** Placeholder for the first load: three panels in the same stack as the loaded page. */
export function NowSkeleton() {
  return (
    <div className="now-loading now-blocks" aria-busy="true" role="status" aria-label="Loading Home">
      {HEIGHTS.map((height) => (
        <SkeletonPanel key={height} height={height} />
      ))}
    </div>
  );
}
