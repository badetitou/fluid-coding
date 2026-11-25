import { useMemo } from 'react';
import { Link } from 'react-router-dom';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { buildBriefFacts } from '../lib/brief';
import { formatCount, formatPercent, plural } from '../lib/format';
import { matrixStats } from '../lib/structure';
import { ChangeBriefPanel } from '../components/ChangeBriefPanel';
import { ChecksList } from '../components/ChecksList';
import { Metric } from '../components/Metric';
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
      <section className="hero">
        <div className="hero-copy">
          <p className="eyebrow">
            <span className="live-dot" aria-hidden="true" />
            working tree · main → HEAD
          </p>
          <h1>Review the current change.</h1>
          <p className="hero-lead">
            {plural(briefFacts.changedCells.length, 'structure cell')} changed and{' '}
            {briefFacts.impactedCells.length} are impacted across{' '}
            {plural(briefFacts.files, 'file')}. Facts first, then the diff.
          </p>
          <div className="hero-actions">
            <Link className="btn btn-primary" to="/changes">
              Open change review
            </Link>
            <Link className="btn" to="/structure">
              Inspect structure
            </Link>
          </div>
        </div>
        <div className="hero-panel" aria-label="Current change summary">
          <div className="hero-panel-head">
            <span className="brief-label">current change</span>
            <Pill tone="warn" dot>
              medium risk
            </Pill>
          </div>
          <div className="hero-panel-row">
            <span>base</span>
            <code>main</code>
          </div>
          <div className="hero-panel-row">
            <span>working tree</span>
            <code>{plural(briefFacts.files, 'file')}</code>
          </div>
          <div className="hero-panel-row">
            <span>diff</span>
            <code>
              <span className="diff-add">+{briefFacts.additions}</span>{' '}
              <span className="diff-del">−{briefFacts.deletions}</span>
            </code>
          </div>
          <div className="hero-panel-row">
            <span>checks</span>
            <code>
              {briefFacts.checkCounts.fail} fail · {briefFacts.checkCounts.warn} warn
            </code>
          </div>
          <div className="hero-panel-row">
            <span>intent</span>
            <Pill tone="violet">agent</Pill>
          </div>
        </div>
      </section>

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
          value={proposed.length}
          detail={`${orphaned.length} orphaned`}
          tone="warn"
        />
        <Metric
          label="failing checks"
          value={briefFacts.checkCounts.fail}
          detail={`${briefFacts.checkCounts.warn} warnings`}
          tone="danger"
        />
      </div>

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

          <Panel
            title="Tag queue"
            subtitle={`${proposed.length} proposals · ${orphaned.length} orphaned`}
            actions={
              <Link className="text-link" to="/tags">
                Review →
              </Link>
            }
          >
            <ul className="tag-queue">
              {proposed.map((tag) => (
                <li key={tag.id}>
                  <span className="tag-queue-target">{tag.target}</span>
                  <span className="tag-queue-meta">
                    {formatPercent(tag.confidence ?? 0)}
                    <span className="confidence-bar" aria-hidden="true">
                      <i style={{ width: formatPercent(tag.confidence ?? 0) }} />
                    </span>
                  </span>
                </li>
              ))}
            </ul>
            <p className="panel-note">
              {orphaned.length} orphaned tags need a re-key. Proposals are local until accepted.
            </p>
          </Panel>
        </aside>
      </div>
    </div>
  );
}
