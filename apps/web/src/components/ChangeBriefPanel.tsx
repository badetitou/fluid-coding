import { useMemo } from 'react';
import { Link } from 'react-router-dom';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { buildBriefFacts, type RiskLevel } from '../lib/brief';
import { BriefActions } from './brief/BriefActions';
import { BriefChecks } from './brief/BriefChecks';
import { Icon } from './Icon';
import { BriefChips } from './brief/BriefChips';
import { BriefTagCounts } from './brief/BriefTagCounts';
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

      <BriefChips
        title="changed cells"
        kind="changed"
        total={facts.changedCells.length}
        cells={visibleChanged}
        hidden={compact ? facts.changedCells.length - visibleChanged.length : 0}
      />
      <BriefChips
        title="impacted cells"
        kind="impacted"
        total={facts.impactedCells.length}
        cells={visibleImpacted}
        hidden={compact ? facts.impactedCells.length - visibleImpacted.length : 0}
      />
      <BriefTagCounts facts={facts} />
      <BriefChecks facts={facts} compact={compact} />
      {showActions ? <BriefActions /> : null}

      {compact ? (
        <Link className="brief-link" to="/changes">
          Open full review <Icon name="arrow-right" size={12} />
        </Link>
      ) : null}
    </div>
  );
}
