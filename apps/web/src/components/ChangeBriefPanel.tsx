import { useMemo } from 'react';
import { Link } from 'react-router-dom';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { buildBriefFacts, type RiskLevel } from '../lib/brief';
import { BriefChecks } from './brief/BriefChecks';
import { ArrowRight } from 'lucide-react';
import { cn } from '@/lib/utils';
import { Button } from './ui/button';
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
    <div className={cn('grid gap-3.5 px-4 py-3.5', compact && 'gap-2.5 pt-2 pb-3.5')}>
      <div className="grid min-w-0 gap-2">
        <div className="flex items-center justify-between gap-2">
          <span className="text-sm text-muted-foreground">intent</span>
          <Pill tone="violet">{facts.intent.source}</Pill>
        </div>
        <p className="text-base font-semibold [overflow-wrap:anywhere]">{facts.intent.text}</p>
        <div className="flex flex-wrap items-center gap-2 text-sm text-muted-foreground">
          {facts.files} files · <span className="text-success">+{facts.additions}</span>{' '}
          <span className="text-destructive">−{facts.deletions}</span>
        </div>
      </div>

      <div className="grid min-w-0 gap-2 border-t border-l-2 border-t-line-soft border-l-warning pt-3 pl-2.5">
        <div className="flex items-center justify-between gap-2">
          <span className="text-sm text-muted-foreground">risk</span>
          <Pill tone={riskTone[facts.risk]} dot>
            {facts.risk}
          </Pill>
        </div>
        <ul className="grid list-disc gap-1 pl-3.5 text-sm text-muted-foreground">
          {facts.riskFactors.slice(0, compact ? 1 : 3).map((factor) => (
            <li key={factor} className="[overflow-wrap:anywhere]">{factor}</li>
          ))}
        </ul>
      </div>

      <BriefChecks facts={facts} compact={compact} />

      {compact ? (
        <Button asChild variant="link" size="sm" className="justify-self-start px-0">
          <Link to="/changes">
            Open full review <ArrowRight />
          </Link>
        </Button>
      ) : null}
    </div>
  );
}
