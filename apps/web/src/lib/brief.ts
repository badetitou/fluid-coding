import { cells, checks, fileChanges, glyphs, sessions, tags } from '../mock/data';
import type { Cell, CheckResult, TagRow } from '../mock/data';

export type RiskLevel = 'low' | 'medium' | 'high';

export interface CheckCounts {
  pass: number;
  warn: number;
  fail: number;
}

export interface BriefFacts {
  changedCells: Cell[];
  impactedCells: Cell[];
  touchedTags: TagRow[];
  proposedTags: TagRow[];
  orphanedTags: TagRow[];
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

function computeBrief(): BriefFacts {
  const changedCells = cells.filter((cell) => cell.changed === true);
  const impactedCells = cells.filter(
    (cell) => cell.changed !== true && cell.distance !== undefined,
  );

  const changedFiles = new Set(
    changedCells.flatMap((cell) => (glyphs[cell.id] ?? []).map((glyph) => glyph.file)),
  );
  const touchedTags = tags.filter(
    (tag) => tag.status === 'accepted' && changedFiles.has(tag.file),
  );
  const proposedTags = tags.filter((tag) => tag.status === 'proposed');
  const orphanedTags = tags.filter((tag) => tag.status === 'orphaned');
  const checkCounts = countChecks(checks);

  const risk: RiskLevel =
    checkCounts.fail > 0 || checkCounts.warn >= 2
      ? 'medium'
      : checkCounts.warn > 0
        ? 'low'
        : 'low';

  const riskFactors = checks
    .filter((check) => check.status !== 'pass')
    .map((check) => `${check.label}: ${check.message}`);

  const reviewSession = sessions.find((session) => session.status === 'review') ?? sessions[0];

  return {
    changedCells,
    impactedCells,
    touchedTags,
    proposedTags,
    orphanedTags,
    checks,
    checkCounts,
    risk,
    riskFactors,
    intent: {
      source: reviewSession ? 'agent' : 'user',
      text: reviewSession ? reviewSession.title : 'Unattributed working tree change',
    },
    files: fileChanges.length,
    additions: fileChanges.reduce((sum, file) => sum + file.additions, 0),
    deletions: fileChanges.reduce((sum, file) => sum + file.deletions, 0),
  };
}

export const briefFacts: BriefFacts = computeBrief();
