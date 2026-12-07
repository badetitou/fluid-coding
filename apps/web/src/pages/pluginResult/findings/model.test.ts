import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { ledgerFindingsSchema, ledgerResponseSchema, verifyResponseSchema, type LedgerFindings, type LedgerResponse } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import {
  applyOptimistic,
  diffLink,
  keyAction,
  ledgerCodeText,
  openRules,
  ruleCount,
  shownState,
  summariseVerify,
  topIds,
  undoOps,
  verdictOf,
  verdictOp,
  verifyCodeText,
  withheldLine,
  withheldTotal,
} from './model';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../../../../../../fixtures/contracts');
const fixture = (name: string) => JSON.parse(readFileSync(resolve(root, name), 'utf8')) as Record<string, unknown>;
const ledgerFixture = fixture('ledger.json');
const verifyFixture = fixture('verify.json');
const ledger: LedgerResponse = ledgerResponseSchema.parse(ledgerFixture['ledger']);
const view: LedgerFindings = ledgerFindingsSchema.parse(ledgerFixture['view']);
const finding = view.findings[0]!;
const none = { ctrl: false, meta: false, alt: false };

describe('keyAction', () => {
  it('maps the documented letters, in either case', () => {
    expect(keyAction('u', none)).toEqual({ kind: 'verdict', verdict: 'useful' });
    expect(keyAction('N', none)).toEqual({ kind: 'verdict', verdict: 'notUseful' });
    expect(keyAction('p', none)).toEqual({ kind: 'verdict', verdict: 'notAProblem' });
    expect(keyAction('v', none)).toEqual({ kind: 'verify' });
    expect(keyAction('o', none)).toEqual({ kind: 'open' });
    expect(keyAction('j', none)).toEqual({ kind: 'move', by: 1 });
    expect(keyAction('k', none)).toEqual({ kind: 'move', by: -1 });
  });

  it('leaves other keys and modified keys to the browser', () => {
    expect(keyAction('Enter', none)).toBeNull();
    expect(keyAction('u', { ...none, meta: true })).toBeNull();
    expect(keyAction('n', { ...none, ctrl: true })).toBeNull();
  });
});

describe('ledger ops', () => {
  it('records a verdict with the rule and repeat key, and takes the same one back', () => {
    expect(verdictOp(finding, null, 'notUseful')).toEqual({
      op: 'record',
      findingId: finding.id,
      rule: finding.rule,
      repeatKey: finding.repeatKey,
      verdict: 'notUseful',
    });
    expect(verdictOp(finding, 'notUseful', 'notUseful')).toEqual({ op: 'clear', findingId: finding.id });
    expect(verdictOp(finding, 'useful', 'notUseful').op).toBe('record');
  });

  it('reads the verdict of a finding from the entries', () => {
    expect(verdictOf(ledger, 'f-7c1d')).toBe('useful');
    expect(verdictOf(ledger, 'nope')).toBeNull();
  });

  it('applies ops to a copy and keeps the revision for the server', () => {
    const next = applyOptimistic(ledger, [
      verdictOp(finding, 'useful', 'notAProblem'),
      { op: 'clear', findingId: 'f-9a02' },
      { op: 'setBlindFirst', on: false },
    ]);
    expect(verdictOf(next, 'f-7c1d')).toBe('notAProblem');
    expect(verdictOf(next, 'f-9a02')).toBeNull();
    expect(next.blindFirst).toBe(false);
    expect(next.revision).toBe(ledger.revision);
    expect(ledger.entries).toHaveLength(2);
  });

  it('forgets every verdict of a reset rule', () => {
    const next = applyOptimistic(ledger, [{ op: 'clearRule', rule: 'agent.correctness' }]);
    expect(next.entries).toHaveLength(0);
  });

  it('undoes a dismissal by clearing the verdicts that hid it', () => {
    expect(undoOps(view.dismissedKeys[0]!)).toEqual([{ op: 'clear', findingId: 'f-9a02' }]);
  });
});

describe('words', () => {
  it('says "N of M" per rule and counts withheld findings', () => {
    expect(view.rules.map(ruleCount)).toEqual(['1 of 1', '0 of 1']);
    expect(withheldLine(2)).toBe('2 findings withheld until you mark this file viewed');
    expect(withheldLine(1)).toBe('1 finding withheld until you mark this file viewed');
    expect(withheldTotal(view)).toBe(2);
  });

  it('explains every typed error in plain English and keeps unknown ones', () => {
    for (const code of ['timeout', 'agent_unavailable', 'no_test_command', 'test_infra_error', 'loopback_only', 'verification_busy']) {
      const text = verifyCodeText(code, 'raw');
      expect(text).not.toBe('raw');
      expect(text).not.toContain(code);
    }
    expect(verifyCodeText('loopback_only', '')).toContain('this computer');
    expect(verifyCodeText('mystery', 'raw words')).toBe('raw words');
    expect(verifyCodeText(null, 'raw words')).toBe('raw words');
    expect(ledgerCodeText('revision_conflict', '')).toContain('reloaded');
    expect(ledgerCodeText(null, 'x')).toBe('x');
  });
});

describe('verification', () => {
  const response = verifyResponseSchema.parse(verifyFixture['response']);

  it('summarises the budget and lists the failed attempts in words', () => {
    const summary = summariseVerify(response);
    expect(summary.tested).toBe('1 tested, 1 not attempted');
    expect(summary.failed).toEqual([]);
    const withError = summariseVerify({ ...response, results: [{ ...response.results[0]!, error: { code: 'timeout', message: 'x' } }] });
    expect(withError.failed[0]?.text).toContain('time limit');
  });

  it('shows the verification result over the plugin state, and says when none was run', () => {
    expect(shownState(finding, undefined)).toMatchObject({ state: 'verified', reason: null, attempted: false });
    const result = response.results[1]!;
    expect(shownState(finding, result)).toMatchObject({ state: 'unverified', attempted: false });
    expect(shownState(finding, result).reason).toContain('not attempted');
  });

  it('picks the first listed findings that were not tried yet', () => {
    const results = new Map(response.results.map((r) => [r.id, r]));
    expect(topIds(view, new Map(), 5)).toEqual(['f-7c1d']);
    expect(topIds(view, new Map([['f-7c1d', { ...response.results[0]!, id: 'f-7c1d' }]]), 5)).toEqual([]);
    expect(topIds(view, results, 0)).toEqual([]);
  });
});

describe('links and groups', () => {
  it('builds the diff link in the diff path form', () => {
    const url = diffLink({ path: 'web/src/a b.ts', line: 31, side: 'new' });
    expect(url).toBe('/review/changes?file=web%2Fsrc%2Fa+b.ts&line=31&side=new');
    expect(new URL(url, 'http://x').searchParams.get('file')).toBe('web/src/a b.ts');
  });

  it('opens rules in order up to a budget, never a collapsed one, always at least the first', () => {
    const rules = [
      { ...view.rules[0]!, rule: 'a', shown: 40 },
      { ...view.rules[0]!, rule: 'b', shown: 30 },
      { ...view.rules[1]!, rule: 'c' },
      { ...view.rules[0]!, rule: 'd', shown: 1 },
    ];
    expect([...openRules(rules, 60)]).toEqual(['a']);
    expect([...openRules(rules, 100)]).toEqual(['a', 'b', 'd']);
    expect([...openRules([{ ...view.rules[0]!, shown: 500 }], 10)]).toHaveLength(1);
  });
});
