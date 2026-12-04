import type { WorkspaceData } from '../data/workspace';
import type { CheckResult } from '../mock/data';

export type RiskLevel = 'low' | 'medium' | 'high';

export interface CheckCounts {
  pass: number;
  warn: number;
  fail: number;
}

export interface BriefFacts {
  checks: CheckResult[];
  checkCounts: CheckCounts;
  risk: RiskLevel;
  riskFactors: string[];
  intent: { source: 'agent' | 'commit' | 'user'; text: string };
  files: number;
  additions: number;
  deletions: number;
}

function countChecks(rows: CheckResult[]): CheckCounts {
  return rows.reduce<CheckCounts>(
    (counts, check) => {
      if (check.status === 'pass') counts.pass += 1;
      if (check.status === 'warn') counts.warn += 1;
      if (check.status === 'fail') counts.fail += 1;
      return counts;
    },
    { pass: 0, warn: 0, fail: 0 },
  );
}

export function buildBriefFacts(ws: WorkspaceData): BriefFacts {
  const checkCounts = countChecks(ws.checks);

  const risk: RiskLevel =
    checkCounts.fail > 0 || checkCounts.warn >= 2
      ? 'medium'
      : checkCounts.warn > 0
        ? 'low'
        : 'low';

  const riskFactors = ws.checks
    .filter((check) => check.status !== 'pass')
    .map((check) => `${check.label}: ${check.message}`);

  const reviewSession =
    ws.sessions.find((session) => session.status === 'review') ?? ws.sessions[0];

  return {
    checks: ws.checks,
    checkCounts,
    risk,
    riskFactors,
    intent: {
      source: reviewSession ? 'agent' : 'user',
      text: reviewSession ? reviewSession.title : 'Unattributed working tree change',
    },
    files: ws.fileChanges.length,
    additions: ws.fileChanges.reduce((sum, file) => sum + file.additions, 0),
    deletions: ws.fileChanges.reduce((sum, file) => sum + file.deletions, 0),
  };
}
