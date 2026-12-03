import { useMemo } from 'react';
import { Link } from 'react-router-dom';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { buildBriefFacts, type RiskLevel } from '../lib/brief';
import { BriefChecks } from './brief/BriefChecks';
import { Icon } from './Icon';
import type { PillTone } from './Pill';
import { Pill } from './Pill';

const riskTone: Record<RiskLevel, PillTone> = {
  low: 'good',
  medium: 'warn',
  high: 'danger',
};

interface ChangeBriefPanelProps {
  compact?: boolean;
}

export function ChangeBriefPanel({ compact = false }: ChangeBriefPanelProps) {
  const ws = useWorkspace();
  const facts = useMemo(() => buildBriefFacts(ws), [ws]);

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

      <BriefChecks facts={facts} compact={compact} />

      {compact ? (
        <Link className="brief-link" to="/changes">
          Open full review <Icon name="arrow-right" size={12} />
        </Link>
      ) : null}
    </div>
  );
}
