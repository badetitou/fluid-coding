import type {
  FindingVerification,
  LedgerFindings,
  LedgerOp,
  LedgerResponse,
  PluginFindings,
  Verdict,
  VerifyResponse,
} from '@fluid-coding/contracts';
import { plural } from '../model';

// Pure logic of the findings panel (ADR-0066, Finding Ledger and Finding verification). The rules of the
// ledger (probation, dismissal, blind first, the cut) stay in Rust; this file only words them, builds the
// ops the server accepts, and keeps an optimistic copy until the server answers.

export type Finding = PluginFindings['findings'][number];
export type RuleGroup = LedgerFindings['rules'][number];
export type DismissedKey = LedgerFindings['dismissedKeys'][number];

export const VERDICTS: { verdict: Verdict; label: string; key: string; hint: string }[] = [
  { verdict: 'useful', label: 'Useful', key: 'u', hint: 'The finding is right and worth acting on' },
  { verdict: 'notUseful', label: 'Not useful', key: 'n', hint: 'Noise: hides every finding with the same repeat key and counts against the rule' },
  { verdict: 'notAProblem', label: 'Not a problem', key: 'p', hint: 'True, but fine here: hides the repeats and does not count against the rule' },
];

export const SHORTCUT_HELP = 'With a finding focused: U useful, N not useful, P not a problem, V verify, O open in the diff, J and K next and previous finding.';

/** What a key does on a focused finding; `null` for any other key or a modified one. */
export type KeyAction = { kind: 'verdict'; verdict: Verdict } | { kind: 'verify' } | { kind: 'open' } | { kind: 'move'; by: 1 | -1 };

export function keyAction(key: string, modifiers: { ctrl: boolean; meta: boolean; alt: boolean }): KeyAction | null {
  if (modifiers.ctrl || modifiers.meta || modifiers.alt) return null;
  const lower = key.toLowerCase();
  const verdict = VERDICTS.find((v) => v.key === lower);
  if (verdict) return { kind: 'verdict', verdict: verdict.verdict };
  if (lower === 'v') return { kind: 'verify' };
  if (lower === 'o') return { kind: 'open' };
  if (lower === 'j') return { kind: 'move', by: 1 };
  if (lower === 'k') return { kind: 'move', by: -1 };
  return null;
}

export const verdictLabel = (verdict: Verdict): string => VERDICTS.find((v) => v.verdict === verdict)?.label ?? verdict;

// ---------------------------------------------------------------- ledger ops

export function verdictOf(ledger: LedgerResponse, findingId: string): Verdict | null {
  return ledger.entries.find((e) => e.findingId === findingId)?.verdict ?? null;
}

/** Choosing the verdict a finding already has takes it back (`clear`); any other choice records it. */
export function verdictOp(finding: Finding, current: Verdict | null, verdict: Verdict): LedgerOp {
  if (current === verdict) return { op: 'clear', findingId: finding.id };
  return { op: 'record', findingId: finding.id, rule: finding.rule, repeatKey: finding.repeatKey, verdict };
}

/** The ledger as it will be once the server accepts `ops`; the revision stays the server's to move. */
export function applyOptimistic(ledger: LedgerResponse, ops: LedgerOp[]): LedgerResponse {
  let entries = ledger.entries;
  let blindFirst = ledger.blindFirst;
  for (const op of ops) {
    if (op.op === 'record') {
      entries = [...entries.filter((e) => e.findingId !== op.findingId), { findingId: op.findingId, rule: op.rule, repeatKey: op.repeatKey, verdict: op.verdict, at: '' }];
    } else if (op.op === 'clear') {
      entries = entries.filter((e) => e.findingId !== op.findingId);
    } else if (op.op === 'clearRule') {
      entries = entries.filter((e) => e.rule !== op.rule);
    } else {
      blindFirst = op.on;
    }
  }
  return { ...ledger, entries, blindFirst };
}

/** Undoing a dismissal takes back every verdict that hid the repeat key. */
export const undoOps = (key: DismissedKey): LedgerOp[] => key.findingIds.map((findingId) => ({ op: 'clear', findingId }));

// ---------------------------------------------------------------- words


/** "3 of 30": what is listed of what the rule found; the rest stays counted. */
export const ruleCount = (rule: RuleGroup): string => `${rule.shown.toLocaleString('en')} of ${rule.total.toLocaleString('en')}`;

export function withheldLine(count: number): string {
  return `${plural(count, 'finding')} withheld until you mark this file viewed`;
}

export const withheldTotal = (view: LedgerFindings): number => view.withheld.reduce((sum, w) => sum + w.count, 0);

export function rateText(rule: RuleGroup): string {
  const f = rule.feedback;
  if (f.total === 0) return 'no verdicts yet';
  return `${f.notUseful} not useful of ${plural(f.total, 'verdict')}`;
}

/** A finding's rule, never softened: what the finding claims. */
export const ruleTitle = (rule: string, summary: string): string => (summary.trim() === '' ? rule : `${rule}: ${summary}`);

// ---------------------------------------------------------------- verification

const CODE_TEXT: Record<string, string> = {
  timeout: 'The test run took longer than the time limit, so the finding was not proven.',
  agent_unavailable: 'The agent that writes the test could not be reached. Check that an agent is configured for verification.',
  no_test_command: 'This project has no test command for verification. Set one in the project settings.',
  test_infra_error: 'The test setup failed (build, install or runner), not the finding. Fix the setup and verify again.',
};

/** Plain-English words for a typed error code of the verify route or of one finding's attempt. */
export function verifyCodeText(code: string | null | undefined, fallback: string): string {
  if (code === 'loopback_only') return 'Verification runs your tests and an agent, so it only starts from this computer. Open fluid-coding on the machine that holds the project.';
  if (code === 'verification_busy') return 'Another verification is already running. Wait for it to finish, then try again.';
  if (code && CODE_TEXT[code]) return CODE_TEXT[code];
  return fallback;
}

/** Plain-English words for a refused ledger call. */
export function ledgerCodeText(code: string | null | undefined, fallback: string): string {
  if (code === 'revision_conflict') return 'The ledger changed somewhere else (another window or an agent). It was reloaded and your change was not saved: try again.';
  if (code === 'ledger_unsupported') return 'The ledger file was written by a newer fluid-coding. Update the app to read it.';
  if (code === 'invalid_op') return 'The ledger refused this change (it holds at most 5,000 verdicts). Reset a rule to make room.';
  return fallback;
}

export interface VerifySummary {
  scope: string;
  tested: string;
  failed: { id: string; text: string }[];
}

export function summariseVerify(response: VerifyResponse): VerifySummary {
  const failed = response.results
    .filter((r) => r.error)
    .map((r) => ({ id: r.id, text: verifyCodeText(r.error?.code, r.error?.message ?? r.reason) }));
  return {
    scope: response.scope,
    tested: `${response.attempted.toLocaleString('en')} tested, ${(response.results.length - response.attempted).toLocaleString('en')} not attempted`,
    failed,
  };
}

/** The ids of the first `n` listed findings that nobody has verified yet: the answer is already ranked. */
export function topIds(view: LedgerFindings, results: ReadonlyMap<string, FindingVerification>, n: number): string[] {
  return view.findings.filter((f) => !results.get(f.id)?.attempted).slice(0, n).map((f) => f.id);
}

export type Shown = { state: Finding['state']; reason: string | null; attempted: boolean; error: string | null };

/** The state to show: the verification result of this session when there is one, else the plugin's. */
export function shownState(finding: Finding, result: FindingVerification | undefined): Shown {
  if (!result) return { state: finding.state, reason: null, attempted: false, error: null };
  return {
    state: result.state,
    reason: result.reason,
    attempted: result.attempted,
    error: result.error ? verifyCodeText(result.error.code, result.error.message) : null,
  };
}

export const STATE_WORDS: Record<Finding['state'], string> = {
  verified: 'A test written for this finding fails on the branch and passes on the base.',
  grounded: 'The anchor resolves in the code Model, but no test proves the finding.',
  unverified: 'Neither a test nor the code Model confirms this finding. It is the reviewer or agent opinion only.',
};

// ---------------------------------------------------------------- the diff link

/** `/review/changes?file=&line=&side=`: the Changes tab opens that file at that line. Paths are the diff's own form. */
export function diffLink(finding: Pick<Finding, 'path' | 'line' | 'side'>): string {
  const params = new URLSearchParams({ file: finding.path, line: String(finding.line), side: finding.side });
  return `/review/changes?${params.toString()}`;
}

/** Groups listed open at first, in order, until about `budget` findings are mounted; the rest wait for a click. */
export function openRules(rules: readonly RuleGroup[], budget: number): Set<string> {
  const open = new Set<string>();
  let used = 0;
  for (const rule of rules) {
    if (rule.collapsedReason !== null) continue;
    if (used > 0 && used + rule.shown > budget) break;
    open.add(rule.rule);
    used += rule.shown;
  }
  return open;
}

/** Findings of a rule as listed, in the order the server returned them. */
export const findingsOf = (view: LedgerFindings, rule: string): Finding[] => view.findings.filter((f) => f.rule === rule);
