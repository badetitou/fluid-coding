import type { BriefFacts } from '../../lib/brief';
import type { matrixStats } from '../../lib/structure';
import { Metric } from '../Metric';

interface NowMetricsProps {
  facts: BriefFacts;
  stats: ReturnType<typeof matrixStats>;
  proposed: number;
  orphaned: number;
}

export function NowMetrics({ facts: briefFacts, stats, proposed, orphaned }: NowMetricsProps) {
  return (
    <div className="metric-strip">
      <Metric
        label="files changed"
        value={briefFacts.files}
        detail={
          <>
            <span className="diff-add">+{briefFacts.additions}</span> /{' '}
            <span className="diff-del">−{briefFacts.deletions}</span>
          </>
        }
      />
      <Metric
        label="structure cells"
        value={stats.changed}
        detail={`${stats.impacted} impacted`}
        tone="danger"
      />
      <Metric
        label="tag proposals"
        value={proposed}
        detail={`${orphaned} orphaned`}
        tone="warn"
      />
      <Metric
        label="failing checks"
        value={briefFacts.checkCounts.fail}
        detail={`${briefFacts.checkCounts.warn} warnings`}
        tone="danger"
      />
    </div>
  );
}
