import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { ledgerFindingsSchema, type LedgerFindings } from '@fluid-coding/contracts';
import { renderToStaticMarkup } from 'react-dom/server';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it } from 'vitest';
import { BlindFirstBar } from './BlindFirstBar';
import { DismissedList } from './DismissedList';
import { FeedbackButtons } from './FeedbackButtons';
import { FindingCard } from './FindingCard';
import { LedgerNotice } from './LedgerNotice';
import { RuleGroup } from './RuleGroup';
import { VerifyBar } from './VerifyBar';
import { findingsOf, shownState } from './model';

// No DOM environment here: static markup covers what each state says; model.test.ts covers the logic.
const raw = JSON.parse(readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), '../../../../../../fixtures/contracts/ledger.json'), 'utf8')) as { view: unknown };
const view: LedgerFindings = ledgerFindingsSchema.parse(raw.view);
const noop = () => undefined;
const html = (node: React.ReactNode) => renderToStaticMarkup(<MemoryRouter>{node}</MemoryRouter>);
const finding = view.findings[0]!;

describe('FindingCard', () => {
  it('shows the state word, rule, anchor link to the diff and the message', () => {
    const out = html(<FindingCard finding={finding} verdict={null} shown={shownState(finding, undefined)} verify="idle" onVerdict={noop} onVerify={noop} />);
    expect(out).toContain('verified');
    expect(out).toContain('agent.correctness');
    expect(out).toContain('href="/review/changes?file=src%2Fsession%2Frotate.ts&amp;line=31&amp;side=new"');
    expect(out).toContain('src/session/rotate.ts:31');
    expect(out).toContain('Expired session is rotated, not rejected');
    expect(out).toContain('aria-expanded="false"');
  });

  it('marks the chosen verdict as pressed and writes it out', () => {
    const out = html(<FindingCard finding={finding} verdict="notUseful" shown={shownState(finding, undefined)} verify="idle" onVerdict={noop} onVerify={noop} />);
    expect(out).toContain('aria-pressed="true"');
    expect(out).toContain('Marked: not useful');
    expect(out).toContain('data-dim="true"');
  });

  it('is busy while verifying and blocked while another run goes', () => {
    const base = { finding, verdict: null, shown: shownState(finding, undefined), onVerdict: noop, onVerify: noop } as const;
    expect(html(<FindingCard {...base} verify="running" />)).toContain('Verifying…');
    expect(html(<FindingCard {...base} verify="blocked" />)).toContain('aria-disabled="true"');
  });

  it('says a failed attempt in plain English', () => {
    const shown = shownState(finding, { id: finding.id, state: 'grounded', reason: 'timed out', attempted: true, error: { code: 'timeout', message: 'x' } });
    const out = html(<FindingCard finding={finding} verdict={null} shown={shown} verify="idle" onVerdict={noop} onVerify={noop} />);
    expect(out).toContain('grounded');
    expect(out).toContain('time limit');
    expect(out).toContain('Verify again');
  });
});

describe('FeedbackButtons', () => {
  it('documents the key of each verdict on the button', () => {
    const out = html(<FeedbackButtons verdict={null} onVerdict={noop} />);
    for (const key of ['U', 'N', 'P']) expect(out).toContain(`aria-keyshortcuts="${key}"`);
  });
});

describe('RuleGroup', () => {
  const active = view.rules[0]!;
  const probation = view.rules[1]!;
  const render = (rule: typeof active, open: boolean) =>
    html(<RuleGroup rule={rule} findings={findingsOf(view, rule.rule)} open={open} onToggle={noop} onReset={noop} renderFinding={(f) => <li key={f.id}>{f.label}</li>} />);

  it('shows N of M and lists the findings of an open rule', () => {
    const out = render(active, true);
    expect(out).toContain('1 of 1');
    expect(out).toContain('Expired session is rotated');
    expect(out).toContain('Reset rule');
  });

  it('collapses a probation rule with its reason and lists only the sample', () => {
    const out = render(probation, true);
    expect(out).toContain('on probation: collapsed');
    expect(out).toContain('4 of 5 verdicts on this rule were');
    expect(out).toContain('Sample: 1 finding of 1');
    expect(out).toContain('Prefer a named constant');
  });

  it('mounts no findings while closed', () => {
    expect(render(active, false)).not.toContain('Expired session is rotated');
  });
});

describe('BlindFirstBar', () => {
  it('names the switch state and the findings withheld per file', () => {
    const out = html(<BlindFirstBar view={view} blindFirst onChange={noop} />);
    expect(out).toContain('role="switch"');
    expect(out).toContain('aria-checked="true"');
    expect(out).toContain('2 findings withheld until you mark this file viewed');
    expect(out).toContain('src/auth/login.ts');
  });

  it('says nothing is withheld when blind first is off and nothing waits', () => {
    const out = html(<BlindFirstBar view={{ ...view, withheld: [] }} blindFirst={false} onChange={noop} />);
    expect(out).toContain('aria-checked="false"');
    expect(out).not.toContain('withheld until');
  });
});

describe('DismissedList and notices', () => {
  it('lists the hidden repeat keys with an undo', () => {
    const out = html(<DismissedList view={view} onUndo={noop} />);
    expect(out).toContain('Hidden by your verdicts: 1 finding');
    expect(out).toContain('agent.correctness:parse:empty-ok');
    expect(out).toContain('Undo');
  });

  it('renders nothing without hidden repeats', () => {
    expect(html(<DismissedList view={{ ...view, dismissed: 0, dismissedKeys: [] }} onUndo={noop} />)).toBe('');
  });

  it('announces an error as an alert and keeps an empty live region otherwise', () => {
    expect(html(<LedgerNotice notice={{ tone: 'error', text: 'Not saved' }} onDismiss={noop} />)).toContain('role="alert"');
    expect(html(<LedgerNotice notice={null} onDismiss={noop} />)).toContain('role="status"');
  });
});

describe('VerifyBar', () => {
  it('shows busy with the elapsed time, aria-busy and no second start', () => {
    const out = html(<VerifyBar count={3} running summary={null} error={null} onVerify={noop} onDismissError={noop} />);
    expect(out).toContain('aria-busy="true"');
    expect(out).toContain('Verifying… 0 s');
    expect(out).toContain('aria-disabled="true"');
  });

  it('explains a 403 as an alert with a dismiss', () => {
    const out = html(<VerifyBar count={3} running={false} summary={null} error="Verification only starts from this computer." onVerify={noop} onDismissError={noop} />);
    expect(out).toContain('role="alert"');
    expect(out).toContain('Dismiss');
    expect(out).toContain('Verify the top 3');
  });

  it('says when nothing is left to verify', () => {
    expect(html(<VerifyBar count={0} running={false} summary={null} error={null} onVerify={noop} onDismissError={noop} />)).toContain('already tried');
  });
});
