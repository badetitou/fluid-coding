import type { PluginFindings, VerifyResponse } from '@fluid-coding/contracts';
import { ApiRequestError } from '../api/client';
import { fault } from './faults';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** Mock-mode `POST /api/review/verify`: the first finding is tested, the rest are grounded or not attempted. */
export async function mockVerify(answer: PluginFindings, findingIds: string[]): Promise<VerifyResponse> {
  await wait(fault() === 'slow' ? 60_000 : 1400);
  if (fault() === 'loopback') throw new ApiRequestError('/review/verify failed: finding verification can only be started from this computer', 'loopback_only');
  if (fault() === 'busy') throw new ApiRequestError('/review/verify failed: verification_busy', 'verification_busy');
  const ids = findingIds.length > 0 ? findingIds : answer.findings.map((f) => f.id);
  const results = ids.map((id, index) => {
    const finding = answer.findings.find((f) => f.id === id);
    const where = finding ? `${finding.path}:${finding.line}` : id;
    if (index === 0 && fault() === 'timeout') {
      return { id, state: 'grounded' as const, attempted: true, reason: `the test run on the branch timed out; the anchor ${where} resolves in the Model`, error: { code: 'timeout' as const, message: 'the test run on the branch timed out' } };
    }
    if (index === 0) {
      return { id, state: 'verified' as const, attempted: true, reason: `a test written for this finding fails on the branch and passes on the base; the anchor ${where} resolves in the Model` };
    }
    if (index === 1) {
      return { id, state: 'grounded' as const, attempted: false, reason: `not attempted: the run tests at most 1 findings; the anchor ${where} resolves in the Model` };
    }
    return { id, state: 'unverified' as const, attempted: false, reason: 'not attempted: the run tests at most 1 findings; the anchor does not resolve in the Model' };
  });
  return {
    scope: `${ids.length} of ${answer.findings.length} findings considered, at most 1 tested (300s each, 900s in all)`,
    budget: { maxFindings: 1, findingTimeoutSecs: 300, totalTimeoutSecs: 900 },
    attempted: 1,
    results,
  };
}
