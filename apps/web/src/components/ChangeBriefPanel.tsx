import { useMemo } from 'react';
import { Link } from 'react-router-dom';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { buildBriefFacts, type RiskLevel } from '../lib/brief';
import type { PillTone } from './Pill';
import { Pill } from './Pill';

const riskTone: Record<RiskLevel, PillTone> = {
  low: 'good',
  medium: 'warn',
  high: 'danger',
};

interface ChangeBriefPanelProps {
  compact?: boolean;
  showActions?: boolean;
}

export function ChangeBriefPanel({ compact = false, showActions = false }: ChangeBriefPanelProps) {
  const ws = useWorkspace();
  const facts = useMemo(() => buildBriefFacts(ws), [ws]);
  const visibleChanged = compact ? facts.changedCells.slice(0, 3) : facts.changedCells;
  const visibleImpacted = compact ? facts.impactedCells.slice(0, 4) : facts.impactedCells;
  const failing = facts.checks.filter((check) => check.status !== 'pass');

  return (
    <div className={`brief${compact ? ' is-compact' : ''}`}>
      <div className="brief-intent">
        <div className="brief-label-row">
          <span className="brief-label">intent</span>
          <Pill tone="violet">{facts.intent.source}</Pill>
        </div>
        <p className="brief-intent-text">{facts.intent.text}</p>
        <div className="brief-files">
          {facts.files} files · <span className="diff-add">+{facts.additions}</span>{' '}
          <span className="diff-del">−{facts.deletions}</span>
        </div>
      </div>

      <div className="brief-risk">
        <div className="brief-label-row">
          <span className="brief-label">risk</span>
          <Pill tone={riskTone[facts.risk]} dot>
            {facts.risk}
          </Pill>
        </div>
        <ul className="risk-factors">
          {facts.riskFactors.slice(0, compact ? 1 : 3).map((factor) => (
            <li key={factor}>{factor}</li>
          ))}
        </ul>
      </div>

      <section className="brief-section">
        <h3>
          changed cells <span>{facts.changedCells.length}</span>
        </h3>
        <div className="brief-chips">
          {visibleChanged.map((cell) => (
            <span key={cell.id} className="cell-chip is-changed">
              {cell.id}
            </span>
          ))}
          {compact && facts.changedCells.length > visibleChanged.length ? (
            <span className="cell-chip is-more">+{facts.changedCells.length - visibleChanged.length}</span>
          ) : null}
        </div>
      </section>

      <section className="brief-section">
        <h3>
          impacted cells <span>{facts.impactedCells.length}</span>
        </h3>
        <div className="brief-chips">
          {visibleImpacted.map((cell) => (
            <span key={cell.id} className="cell-chip is-impacted">
              {cell.id}
              <em>d{cell.distance}</em>
            </span>
          ))}
          {compact && facts.impactedCells.length > visibleImpacted.length ? (
            <span className="cell-chip is-more">
              +{facts.impactedCells.length - visibleImpacted.length}
            </span>
          ) : null}
        </div>
      </section>

      <section className="brief-section brief-tags">
        <div className="brief-tag-row">
          <span>touched</span>
          <b>{facts.touchedTags.length}</b>
        </div>
        <div className="brief-tag-row">
          <span>proposed</span>
          <b className="violet">{facts.proposedTags.length}</b>
        </div>
        <div className="brief-tag-row">
          <span>orphaned</span>
          <b className="danger">{facts.orphanedTags.length}</b>
        </div>
      </section>

      <section className="brief-section">
        <h3>
          checks <span>{facts.checks.length}</span>
        </h3>
        <div className="brief-checks">
          <Pill tone="danger">{facts.checkCounts.fail} fail</Pill>
          <Pill tone="warn">{facts.checkCounts.warn} warn</Pill>
          <Pill tone="good">{facts.checkCounts.pass} pass</Pill>
        </div>
        {!compact ? (
          <ul className="brief-failures">
            {failing.map((check) => (
              <li key={check.id}>
                <span>{check.label}</span>
                <p>{check.message}</p>
              </li>
            ))}
          </ul>
        ) : null}
      </section>

      {showActions ? (
        <div className="brief-actions">
          <button
            type="button"
            className="btn btn-primary"
            disabled
            title="Read-only prototype: applying a patch lands with the Rust workspace server."
          >
            Apply patch
          </button>
          <button
            type="button"
            className="btn"
            disabled
            title="Read-only prototype: revert needs a server-side checkpoint."
          >
            Revert
          </button>
          <button
            type="button"
            className="btn"
            disabled
            title="Read-only prototype: agent chat is not wired in M0."
          >
            Ask agent
          </button>
        </div>
      ) : null}

      {compact ? (
        <Link className="brief-link" to="/changes">
          Open full review →
        </Link>
      ) : null}
    </div>
  );
}
