import { useMemo } from 'react';
import { Link } from 'react-router-dom';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { buildBriefFacts } from '../lib/brief';
import { formatCount } from '../lib/format';
import { matrixStats } from '../lib/structure';
import { ChangeBriefPanel } from '../components/ChangeBriefPanel';
import { ChecksList } from '../components/ChecksList';
import { NowHero } from '../components/now/NowHero';
import { NowMetrics } from '../components/now/NowMetrics';
import { TagQueuePanel } from '../components/now/TagQueuePanel';
import { Panel } from '../components/Panel';
import { Pill } from '../components/Pill';
import { SessionList } from '../components/SessionList';
import { StructureMap } from '../components/StructureMap';

export function NowPage() {
  const ws = useWorkspace();
  const briefFacts = useMemo(() => buildBriefFacts(ws), [ws]);
  const stats = matrixStats(ws);
  const { checks, sessions } = ws;
  const proposed = ws.tags.filter((tag) => tag.status === 'proposed');
  const orphaned = ws.tags.filter((tag) => tag.status === 'orphaned');
  return (
    <div className="page page-now">
      <NowHero facts={briefFacts} />

      <NowMetrics
        facts={briefFacts}
        stats={stats}
        proposed={proposed.length}
        orphaned={orphaned.length}
      />

      <div className="now-grid">
        <div className="now-main">
          <Panel
            title="Change brief"
            subtitle="deterministic facts · working tree"
            actions={
              <Link className="text-link" to="/changes">
                Full review →
              </Link>
            }
          >
            <ChangeBriefPanel compact />
          </Panel>

          <Panel
            title="Structure map"
            subtitle={`${stats.cells} cells · ${formatCount(stats.symbols)} symbols`}
            actions={
              <Link className="text-link" to="/structure">
                Open map →
              </Link>
            }
          >
            <StructureMap variant="mini" />
            <div className="mini-legend">
              <span>
                <i className="legend-swatch is-changed" />changed
              </span>
              <span>
                <i className="legend-swatch is-impacted" />impacted
              </span>
              <span>
                <i className="legend-swatch is-stable" />stable
              </span>
              <span className="mini-legend-note">{stats.edges} edges</span>
            </div>
          </Panel>

          <Panel
            title="Checks"
            subtitle="layer, cycles, tags, typecheck"
            actions={
              <Pill tone="danger" dot>
                {briefFacts.checkCounts.fail} failing
              </Pill>
            }
          >
            <ChecksList checks={checks} compact />
          </Panel>
        </div>

        <aside className="now-side">
          <Panel
            title="Agent sessions"
            subtitle={`${sessions.length} registered`}
            actions={
              <Link className="text-link" to="/agents">
                All →
              </Link>
            }
          >
            <SessionList sessions={sessions} compact />
          </Panel>

          <TagQueuePanel proposed={proposed} orphaned={orphaned} />
        </aside>
      </div>
    </div>
  );
}
