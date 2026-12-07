import type { LedgerFindings, LedgerRequest, LedgerResponse, PluginFindings, Verdict } from '@fluid-coding/contracts';
import { ApiRequestError } from '../api/client';
import { fault } from './faults';

// Mock-mode stand-in for the Rust ledger (ADR-0066, fluid_core::ledger). In-memory, per page load. The
// real rules live in Rust; this copy only lets the UI be driven without a server.
const PROBATION_MIN = 5;
const PROBATION_PERCENT = 60;
const PER_RULE = 30;
/** What "viewed" means in mock mode: the review marks of ADR-0065 are not mocked. */
const VIEWED = new Set(['src/tags/applyTag.ts', 'src/tags/orphans.ts']);

interface Entry { findingId: string; rule: string; repeatKey: string; verdict: Verdict; at: string }

const seed = (n: number, verdict: Verdict): Entry => ({
  findingId: `seed-${n}`,
  rule: 'agent.style',
  repeatKey: `agent.style:seed-${n}`,
  verdict,
  at: '2026-12-06T09:00:00Z',
});

let revision = 3;
let conflicted = false;
let blindFirst = true;
let entries: Entry[] = [seed(1, 'notUseful'), seed(2, 'notUseful'), seed(3, 'notUseful'), seed(4, 'notUseful'), seed(5, 'useful')];
const wait = () => new Promise((resolve) => setTimeout(resolve, 120));

function rulesOf(): LedgerResponse['rules'] {
  const names = [...new Set(entries.map((e) => e.rule))].sort();
  return names.map((rule) => {
    const own = entries.filter((e) => e.rule === rule);
    const count = (v: Verdict) => own.filter((e) => e.verdict === v).length;
    const notUseful = count('notUseful');
    const rate = own.length === 0 ? 0 : notUseful / own.length;
    const probation = own.length >= PROBATION_MIN && rate * 100 >= PROBATION_PERCENT;
    return {
      rule,
      useful: count('useful'),
      notUseful,
      notAProblem: count('notAProblem'),
      total: own.length,
      notUsefulRate: rate,
      probation: probation ? ('probation' as const) : ('active' as const),
      reason: probation ? `${notUseful} of ${own.length} verdicts on this rule were "not useful" (probation from ${PROBATION_PERCENT}% over at least ${PROBATION_MIN} verdicts)` : null,
    };
  });
}

function snapshot(): LedgerResponse {
  return { version: 1, revision, recovered: false, blindFirst, rules: rulesOf(), entries: entries.map((e) => ({ ...e })) };
}

export const mockLedger = {
  async get(): Promise<LedgerResponse> {
    await wait();
    if (fault() === 'ledger-error') throw new ApiRequestError('/review/ledger failed: 409 Conflict', 'ledger_unsupported');
    return snapshot();
  },

  async put(request: LedgerRequest): Promise<LedgerResponse> {
    await wait();
    if (fault() === 'conflict' && !conflicted) {
      conflicted = true;
      revision += 1;
      throw new ApiRequestError('/review/ledger failed: the ledger changed since it was read', 'revision_conflict');
    }
    if (request.ifRevision !== undefined && request.ifRevision !== revision) {
      throw new ApiRequestError('/review/ledger failed: the ledger changed since it was read', 'revision_conflict');
    }
    for (const op of request.ops) {
      if (op.op === 'record') {
        entries = [...entries.filter((e) => e.findingId !== op.findingId), { findingId: op.findingId, rule: op.rule, repeatKey: op.repeatKey, verdict: op.verdict, at: new Date().toISOString() }];
      } else if (op.op === 'clear') {
        entries = entries.filter((e) => e.findingId !== op.findingId);
      } else if (op.op === 'clearRule') {
        entries = entries.filter((e) => e.rule !== op.rule);
      } else {
        blindFirst = op.on;
      }
    }
    if (request.ops.length > 0) revision += 1;
    return snapshot();
  },

  async view(answer: PluginFindings): Promise<LedgerFindings> {
    await wait();
    const rules = rulesOf();
    const dismissed = new Map<string, Entry[]>();
    for (const e of entries) {
      if (e.verdict === 'useful') continue;
      dismissed.set(`${e.rule}\u0000${e.repeatKey}`, [...(dismissed.get(`${e.rule}\u0000${e.repeatKey}`) ?? []), e]);
    }
    const withheld = new Map<string, number>();
    const listed: PluginFindings['findings'] = [];
    for (const f of answer.findings) {
      if (dismissed.has(`${f.rule}\u0000${f.repeatKey}`)) continue;
      if (blindFirst && !VIEWED.has(f.path)) withheld.set(f.path, (withheld.get(f.path) ?? 0) + 1);
      else listed.push(f);
    }
    const names = answer.rules.map((r) => r.rule);
    const groups: LedgerFindings['rules'] = names.map((rule) => {
      const feedback = rules.find((r) => r.rule === rule) ?? { rule, useful: 0, notUseful: 0, notAProblem: 0, total: 0, notUsefulRate: 0, probation: 'active' as const, reason: null };
      const own = listed.filter((f) => f.rule === rule);
      const producer = answer.rules.find((r) => r.rule === rule)?.total ?? own.length;
      const cut = feedback.probation === 'probation';
      const kept = cut ? [] : own.slice(0, PER_RULE);
      return { rule, shown: kept.length, total: own.length + Math.max(0, producer - answer.findings.filter((f) => f.rule === rule).length), feedback, collapsedReason: cut ? feedback.reason : null, sample: cut ? own.slice(0, 3) : [] };
    });
    const findings = groups.flatMap((g) => listed.filter((f) => f.rule === g.rule).slice(0, g.shown));
    const keys = [...dismissed.entries()].map(([key, list]) => ({
      rule: key.split('\u0000')[0] as string,
      repeatKey: key.split('\u0000')[1] as string,
      count: answer.findings.filter((f) => f.repeatKey === key.split('\u0000')[1]).length,
      findingIds: list.map((e) => e.findingId),
    }));
    const shownKeys = keys.filter((k) => k.count > 0);
    return {
      scope: answer.scope,
      blindFirst,
      findings,
      shown: findings.length,
      total: answer.total,
      rules: groups,
      withheld: [...withheld.entries()].map(([path, count]) => ({ path, count })),
      dismissed: shownKeys.reduce((sum, k) => sum + k.count, 0),
      dismissedKeys: shownKeys,
    };
  },
};
