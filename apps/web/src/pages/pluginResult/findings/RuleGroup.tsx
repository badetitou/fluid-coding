import { useId, type ReactNode } from 'react';
import { Pill } from '../../../components/Pill';
import { ChevronRight } from 'lucide-react';
import { cn } from '@/lib/utils';
import { FOCUS, NOTE } from '../styles';
import { plural } from '../model';
import { ResetRule } from './ResetRule';
import { clean, collapseByRepeat, rateText, ruleCount, type Finding, type RuleGroup as Group } from './model';

const BOX_GROUP = 'flex min-w-0 flex-col gap-1.5 rounded-lg border bg-secondary/40 px-3 py-2.5';

interface RuleGroupProps {
  rule: Group;
  findings: Finding[];
  open: boolean;
  onToggle: () => void;
  onReset: () => void;
  renderFinding: (finding: Finding, repeats: Finding[]) => ReactNode;
}

/**
 * One rule: "N of M" listed, its feedback rate, probation with the reason, and its findings. A rule on
 * probation is collapsed and lists no findings but a sample of up to 3, so it can still be judged or reset.
 * Findings are mounted only while the group is open, which keeps the page light with many rules.
 */
export function RuleGroup({ rule, findings, open, onToggle, onReset, renderFinding }: RuleGroupProps) {
  const bodyId = useId();
  const onProbation = rule.collapsedReason !== null;
  const shown = onProbation ? rule.sample : findings;
  const summary = clean(shown[0]?.ruleSummary ?? '');
  const entries = collapseByRepeat(shown);
  return (
    <section className={cn(BOX_GROUP, onProbation && 'border-dashed border-destructive')} data-probation={onProbation || undefined} aria-label={`Rule ${rule.rule}`}>
      <div className="flex min-w-0 flex-wrap items-center justify-between gap-x-3 gap-y-1.5">
        <button type="button" className={cn('group flex min-w-0 flex-wrap items-center gap-x-2.5 gap-y-1.5 rounded-sm p-1 text-left hover:bg-accent', FOCUS)} data-rule={rule.rule} aria-expanded={open} aria-controls={bodyId} onClick={onToggle}>
          <ChevronRight className="size-4 text-muted-foreground transition-transform group-aria-expanded:rotate-90 motion-reduce:transition-none" aria-hidden="true" />
          <span className="font-mono font-bold [overflow-wrap:anywhere]">{clean(rule.rule)}</span>
          <Pill tone="neutral" title="Findings listed of all the rule found; the rest stay counted">{ruleCount(rule)}</Pill>
          {onProbation ? <Pill tone="danger">on probation: collapsed</Pill> : null}
        </button>
        <ResetRule rule={rule.rule} verdicts={rule.feedback.total} onReset={onReset} />
      </div>
      {summary ? <p className={NOTE}>{summary}</p> : null}
      <p className={NOTE}>Your verdicts: {rateText(rule)}.</p>
      {onProbation ? <p className={NOTE} role="note">{clean(rule.collapsedReason ?? '')}. Its findings are counted, not listed; a sample is below.</p> : null}
      {open ? (
        <div id={bodyId}>
          {onProbation ? <p className={NOTE}>Sample: {plural(shown.length, 'finding')} of {rule.total.toLocaleString('en')}</p> : null}
          {shown.length === 0 ? <p className={NOTE}>{rule.total === 0 ? 'Nothing from this rule.' : 'Nothing listed: the rest is hidden by your verdicts or withheld until you view the file.'}</p> : null}
          <ul className="m-0 mt-1.5 flex list-none flex-col gap-2 p-0">{entries.map((e) => renderFinding(e.lead, e.repeats))}</ul>
        </div>
      ) : null}
    </section>
  );
}
