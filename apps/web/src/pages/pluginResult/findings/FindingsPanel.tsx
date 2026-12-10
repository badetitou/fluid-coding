import { Button } from '@/components/ui/button';
import { useCallback, useMemo, useRef, useState } from 'react';
import type { PluginFindings, Verdict } from '@fluid-coding/contracts';
import { NOTE } from '../styles';
import { EmptyState } from '../../../components/EmptyState';
import { FindingsView } from '../FindingsView';
import type { FindingsDisplay } from '../shapes';
import { BlindFirstBar } from './BlindFirstBar';
import { DismissedList } from './DismissedList';
import { FindingCard } from './FindingCard';
import { Details, LedgerNotice, NOTICE, NOTICE_ERROR } from './LedgerNotice';
import { RuleGroup } from './RuleGroup';
import { VerifyBar } from './VerifyBar';
import {
  SHORTCUT_HELP, clean, findingsOf, focusAfterVerdict, openRules, shownState, topIds, undoOps, verdictFor, verdictOp, verifyEmpty,
  type Finding,
} from './model';
import { useFindingKeys } from './useFindingKeys';
import { useFindingsLedger } from './useFindingsLedger';
import { useFocusAfter } from './useFocusAfter';
import { useVerification } from './useVerification';

const MOUNT_BUDGET = 60;
const TOP = 5;

/**
 * The `findings` shape with the Finding Ledger (ADR-0066): findings by rule with verification states,
 * verdict buttons, probation, blind first, hidden repeats with undo, and Verify. "none found" needs no
 * ledger, so it is answered before any request.
 */
export function FindingsPanel({ answer, display }: { answer: PluginFindings; display: FindingsDisplay }) {
  if (display.empty) return <p className={NOTE}>Findings: {display.empty}.</p>;
  return <LedgerFindings answer={answer} display={display} />;
}

function LedgerFindings({ answer, display }: { answer: PluginFindings; display: FindingsDisplay }) {
  const ledger = useFindingsLedger(answer);
  const verification = useVerification(answer);
  const [toggled, setToggled] = useState<Record<string, boolean>>({});
  const firstOpen = useRef<Set<string> | null>(null);
  const state = ledger.state;
  const view = state.phase === 'ready' ? state.view : null;
  const focusAfter = useFocusAfter(view);
  if (view && !firstOpen.current) firstOpen.current = openRules(view.rules, MOUNT_BUDGET);

  const { apply } = ledger;
  const onVerdict = useCallback(
    (finding: Finding, verdict: Verdict) => {
      if (state.phase !== 'ready') return;
      const current = verdictFor(state.ledger, finding);
      const hides = verdict !== 'useful' && current !== verdict;
      if (hides) focusAfter(focusAfterVerdict(state.view.findings, finding));
      apply([verdictOp(finding, current, verdict)], hides ? 'Hidden with its repeats. Undo is under "Hidden by your verdicts".' : undefined);
    },
    [state, apply, focusAfter],
  );
  const { run } = verification;
  const onVerify = useCallback((finding: Finding) => run([finding.id]), [run]);
  const onKeyDown = useFindingKeys({ findings: view?.findings ?? [], onVerdict, onVerify });
  const results = verification.results;
  const top = useMemo(() => (view ? topIds(view, results, TOP) : []), [view, results]);

  if (state.phase === 'loading') return <EmptyState role="status" title="Reading your ledger" detail="Applying your verdicts, probation and blind first to the findings." />;
  if (state.phase === 'error') {
    return (
      <div className="flex min-w-0 flex-col gap-3">
        <div className={`${NOTICE} ${NOTICE_ERROR}`} role="alert">
          <span className="min-w-0 flex-[1_1_220px]">
            The ledger is unavailable. {state.message} The findings are shown as the plugin sent them, without verdicts.
            <Details text={state.details} />
          </span>
          <Button type="button" variant="outline" size="xs" onClick={ledger.reload}>Try again</Button>
        </div>
        <FindingsView display={display} />
      </div>
    );
  }
  const { ledger: store, view: v } = state;
  const renderFinding = (finding: Finding, repeats: Finding[]) => (
    <FindingCard
      key={finding.id}
      finding={finding}
      repeats={repeats}
      verdict={verdictFor(store, finding)}
      shown={shownState(finding, results.get(finding.id))}
      verify={verification.running.has(finding.id) ? 'running' : verification.running.size > 0 ? 'blocked' : 'idle'}
      onVerdict={(verdict) => onVerdict(finding, verdict)}
      onVerify={() => onVerify(finding)}
    />
  );
  const none = v.findings.length === 0 && v.rules.every((r) => r.collapsedReason === null);
  const isOpen = (rule: string) => toggled[rule] ?? firstOpen.current?.has(rule) ?? false;
  return (
    <div className="flex min-w-0 flex-col gap-3" data-ledger-root onKeyDown={onKeyDown} aria-busy={ledger.saving}>
      <p className={`${NOTE} outline-none`} data-focus="head" tabIndex={-1}>
        Scope: {clean(v.scope)}. {v.shown.toLocaleString('en')} of {v.total.toLocaleString('en')} findings listed
        {v.shown < v.total ? '; the rest are counted per rule, hidden by a verdict, or withheld' : ''}.
        {ledger.saving ? ' Saving…' : ''}
      </p>
      {ledger.recovered ? <p className={`${NOTICE} ${NOTICE_ERROR}`} role="note">The ledger file was unreadable and was set aside; your verdicts start empty.</p> : null}
      <BlindFirstBar view={v} blindFirst={store.blindFirst} onChange={(on) => apply([{ op: 'setBlindFirst', on }])} />
      <VerifyBar count={top.length} running={verification.running.size > 0} summary={verification.summary} error={verification.error} empty={verifyEmpty(v)} onVerify={() => run(top)} onDismissError={verification.clearError} />
      <p className={NOTE}>{SHORTCUT_HELP}</p>
      {none ? <p className={NOTE}>Nothing is listed: every finding is withheld until you view its file, or hidden by your verdicts.</p> : null}
      {v.rules.map((rule) => (
        <RuleGroup
          key={rule.rule}
          rule={rule}
          findings={findingsOf(v, rule.rule)}
          open={isOpen(rule.rule)}
          onToggle={() => setToggled((t) => ({ ...t, [rule.rule]: !isOpen(rule.rule) }))}
          onReset={() => {
            focusAfter({ kind: 'rule', rule: rule.rule }, true);
            apply([{ op: 'clearRule', rule: rule.rule }], `Forgot every verdict on ${clean(rule.rule)}.`);
          }}
          renderFinding={renderFinding}
        />
      ))}
      <DismissedList view={v} onUndo={(key) => { focusAfter({ kind: 'repeat', rule: key.rule, repeatKey: key.repeatKey }); apply(undoOps(key), 'Shown again.'); }} />
      <LedgerNotice notice={ledger.notice} onDismiss={ledger.dismissNotice} onRefresh={ledger.refresh} />
    </div>
  );
}
