import { useId, type ReactNode } from 'react';
import { Pill } from '../../../components/Pill';
import { plural } from '../model';
import { ResetRule } from './ResetRule';
import { clean, collapseByRepeat, rateText, ruleCount, type Finding, type RuleGroup as Group } from './model';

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
    <section className="fl-group" data-probation={onProbation || undefined} aria-label={`Rule ${rule.rule}`}>
      <div className="fl-group-head">
        <button type="button" className="fl-group-toggle" data-rule={rule.rule} aria-expanded={open} aria-controls={bodyId} onClick={onToggle}>
          <span className="fl-caret" aria-hidden="true" />
          <span className="fl-rule-name">{clean(rule.rule)}</span>
          <Pill tone="neutral" title="Findings listed of all the rule found; the rest stay counted">{ruleCount(rule)}</Pill>
          {onProbation ? <Pill tone="danger">on probation: collapsed</Pill> : null}
        </button>
        <ResetRule rule={rule.rule} verdicts={rule.feedback.total} onReset={onReset} />
      </div>
      {summary ? <p className="pr-meta fl-summary">{summary}</p> : null}
      <p className="pr-meta fl-rate">Your verdicts: {rateText(rule)}.</p>
      {onProbation ? <p className="pr-note fl-reason-line" role="note">{clean(rule.collapsedReason ?? '')}. Its findings are counted, not listed; a sample is below.</p> : null}
      {open ? (
        <div id={bodyId}>
          {onProbation ? <p className="pr-meta">Sample: {plural(shown.length, 'finding')} of {rule.total.toLocaleString('en')}</p> : null}
          {shown.length === 0 ? <p className="pr-note">{rule.total === 0 ? 'Nothing from this rule.' : 'Nothing listed: the rest is hidden by your verdicts or withheld until you view the file.'}</p> : null}
          <ul className="fl-list">{entries.map((e) => renderFinding(e.lead, e.repeats))}</ul>
        </div>
      ) : null}
    </section>
  );
}
