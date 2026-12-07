import '../../../styles/findings.css';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { PluginFindings, Verdict } from '@fluid-coding/contracts';
import { EmptyState } from '../../../components/EmptyState';
import { FindingsView } from '../FindingsView';
import type { FindingsDisplay } from '../shapes';
import { BlindFirstBar } from './BlindFirstBar';
import { DismissedList } from './DismissedList';
import { FindingCard } from './FindingCard';
import { LedgerNotice } from './LedgerNotice';
import { RuleGroup } from './RuleGroup';
import { VerifyBar } from './VerifyBar';
import { SHORTCUT_HELP, findingsOf, openRules, shownState, topIds, undoOps, verdictOf, verdictOp, type Finding } from './model';
import { useFindingKeys } from './useFindingKeys';
import { useFindingsLedger } from './useFindingsLedger';
import { useVerification } from './useVerification';

const MOUNT_BUDGET = 60;
const TOP = 5;

/**
 * The `findings` shape with the Finding Ledger (ADR-0066): findings by rule with verification states,
 * verdict buttons, probation, blind first, hidden repeats with undo, and Verify. "none found" needs no
 * ledger, so it is answered before any request.
 */
export function FindingsPanel({ answer, display }: { answer: PluginFindings; display: FindingsDisplay }) {
  if (display.empty) return <p className="pr-note">Findings: {display.empty}.</p>;
  return <LedgerFindings answer={answer} display={display} />;
}

function LedgerFindings({ answer, display }: { answer: PluginFindings; display: FindingsDisplay }) {
  const ledger = useFindingsLedger(answer);
  const verification = useVerification(answer);
  const [toggled, setToggled] = useState<Record<string, boolean>>({});
  const firstOpen = useRef<Set<string> | null>(null);
  const focusAfter = useRef<string | null>(null);
  const state = ledger.state;
  const view = state.phase === 'ready' ? state.view : null;
  if (view && !firstOpen.current) firstOpen.current = openRules(view.rules, MOUNT_BUDGET);

  const { apply } = ledger;
  const onVerdict = useCallback(
    (finding: Finding, verdict: Verdict) => {
      if (state.phase !== 'ready') return;
      const current = verdictOf(state.ledger, finding.id);
      const listed = state.view.findings;
      const at = listed.findIndex((f) => f.id === finding.id);
      const hides = verdict !== 'useful' && current !== verdict;
      if (hides) focusAfter.current = (listed[at + 1] ?? listed[at - 1])?.id ?? null;
      apply([verdictOp(finding, current, verdict)], hides ? 'Hidden with its repeats. Undo is under "Hidden by your verdicts".' : undefined);
    },
    [state, apply],
  );
  const { run } = verification;
  const onVerify = useCallback((finding: Finding) => run([finding.id]), [run]);
  const onKeyDown = useFindingKeys({ findings: view?.findings ?? [], onVerdict, onVerify });
  const results = verification.results;
  const top = useMemo(() => (view ? topIds(view, results, TOP) : []), [view, results]);

  // A verdict that hides a finding takes it off the page: focus goes to its neighbour, never to the body.
  useEffect(() => {
    const id = focusAfter.current;
    if (!id || !view) return;
    focusAfter.current = null;
    [...document.querySelectorAll<HTMLElement>('[data-finding]')].find((el) => el.dataset['finding'] === id)?.focus({ preventScroll: true });
  }, [view]);

  if (state.phase === 'loading') return <EmptyState role="status" title="Reading your ledger" detail="Applying your verdicts, probation and blind first to the findings." />;
  if (state.phase === 'error') {
    return (
      <div className="fl-root">
        <p className="fl-notice is-error" role="alert">
          <span>The ledger is unavailable: {state.message.replace(/\.$/, "")}. The findings are shown as the plugin sent them, without verdicts.</span>
          <button type="button" className="btn btn-small" onClick={ledger.reload}>Try again</button>
        </p>
        <FindingsView display={display} />
      </div>
    );
  }
  const { ledger: store } = state;
  const renderFinding = (finding: Finding) => (
    <FindingCard
      key={finding.id}
      finding={finding}
      verdict={verdictOf(store, finding.id)}
      shown={shownState(finding, results.get(finding.id))}
      verify={verification.running.has(finding.id) ? 'running' : verification.running.size > 0 ? 'blocked' : 'idle'}
      onVerdict={(verdict) => onVerdict(finding, verdict)}
      onVerify={() => onVerify(finding)}
    />
  );
  const none = state.view.findings.length === 0 && state.view.rules.every((r) => r.collapsedReason === null);
  return (
    <div className="fl-root" onKeyDown={onKeyDown} aria-busy={ledger.saving}>
      <p className="pr-note">
        Scope: {state.view.scope}. {state.view.shown.toLocaleString('en')} of {state.view.total.toLocaleString('en')} findings listed
        {state.view.shown < state.view.total ? '; the rest are counted per rule, hidden by a verdict, or withheld' : ''}.
        {ledger.saving ? ' Saving…' : ''}
      </p>
      {store.recovered ? <p className="fl-notice is-error" role="note">The ledger file was unreadable and was set aside; verdicts start empty.</p> : null}
      <BlindFirstBar view={state.view} blindFirst={store.blindFirst} onChange={(on) => apply([{ op: 'setBlindFirst', on }])} />
      <VerifyBar count={top.length} running={verification.running.size > 0} summary={verification.summary} error={verification.error} onVerify={() => run(top)} onDismissError={verification.clearError} />
      <p className="pr-meta fl-help">{SHORTCUT_HELP}</p>
      {none ? <p className="pr-note">Nothing is listed: every finding is withheld until you view its file, or hidden by your verdicts.</p> : null}
      {state.view.rules.map((rule) => (
        <RuleGroup
          key={rule.rule}
          rule={rule}
          findings={findingsOf(state.view, rule.rule)}
          open={toggled[rule.rule] ?? firstOpen.current?.has(rule.rule) ?? false}
          onToggle={() => setToggled((t) => ({ ...t, [rule.rule]: !(t[rule.rule] ?? firstOpen.current?.has(rule.rule) ?? false) }))}
          onReset={() => apply([{ op: 'clearRule', rule: rule.rule }], `Forgot every verdict on ${rule.rule}.`)}
          renderFinding={renderFinding}
        />
      ))}
      <DismissedList view={state.view} onUndo={(key) => apply(undoOps(key), 'Shown again.')} />
      <LedgerNotice notice={ledger.notice} onDismiss={ledger.dismissNotice} />
    </div>
  );
}
