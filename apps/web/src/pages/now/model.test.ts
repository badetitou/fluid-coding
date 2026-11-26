import { describe, expect, it } from 'vitest';
import { mockNow } from '../../mock/now';
import {
  NOW_MIN_REFETCH_MS,
  eyebrowLabel,
  startDisabledReason,
  agentPill,
  confidencePercent,
  diffHref,
  elapsedLabel,
  fieldError,
  headerTitle,
  modelHealthSummary,
  modelHealthTone,
  queueEmpty,
  shortWorktree,
  shouldRefetch,
} from './model';

const base = Date.parse('2026-11-25T10:00:00Z');

describe('shouldRefetch', () => {
  it('uses a 10 s throttle', () => {
    expect(NOW_MIN_REFETCH_MS).toBe(10_000);
  });

  it('fetches when nothing was fetched yet', () => {
    expect(shouldRefetch(null, base, false)).toBe(true);
  });

  it('is throttled below 10 s', () => {
    expect(shouldRefetch(base, base + 9_999, false)).toBe(false);
    expect(shouldRefetch(base, base, false)).toBe(false);
  });

  it('allows a refetch at exactly 10 s', () => {
    expect(shouldRefetch(base, base + 10_000, false)).toBe(true);
  });

  it('lets a forced (user Retry) refetch run immediately', () => {
    expect(shouldRefetch(base, base + 1, true)).toBe(true);
    expect(shouldRefetch(null, base, true)).toBe(true);
  });
});

describe('headerTitle', () => {
  it('uses the current task title', () => {
    expect(headerTitle(mockNow)).toBe('Add task tracking to fluid-coding');
  });

  it('falls back when there is no current task', () => {
    expect(headerTitle({ ...mockNow, currentTask: null })).toBe('Pick the next task');
  });
});

describe('elapsedLabel', () => {
  const from = '2026-11-25T10:00:00Z';
  const at = (seconds: number) => Date.parse(from) + seconds * 1000;

  it('reads just now for the first seconds', () => {
    expect(elapsedLabel(from, at(0))).toBe('just now');
    expect(elapsedLabel(from, at(9))).toBe('just now');
  });

  it('counts seconds, minutes, hours and days', () => {
    expect(elapsedLabel(from, at(40))).toBe('40 s ago');
    expect(elapsedLabel(from, at(4 * 60))).toBe('4 min ago');
    expect(elapsedLabel(from, at(3 * 3600))).toBe('3 h ago');
    expect(elapsedLabel(from, at(2 * 86400))).toBe('2 d ago');
  });

  it('clamps future timestamps to just now', () => {
    expect(elapsedLabel(from, at(-30))).toBe('just now');
  });

  it('returns an empty string for an invalid date', () => {
    expect(elapsedLabel('not a date', at(0))).toBe('');
  });
});

describe('agentPill', () => {
  it('maps waiting to a warn tone', () => {
    expect(agentPill('waiting')).toEqual({ tone: 'warn', label: 'waiting on you' });
  });

  it('maps done to a good tone', () => {
    expect(agentPill('done')).toEqual({ tone: 'good', label: 'done' });
  });
});

describe('fieldError', () => {
  it('returns null when there is no error for the field', () => {
    expect(fieldError(mockNow, 'currentAgent')).toBeNull();
  });

  it('returns the matching error message', () => {
    const now = { ...mockNow, errors: [{ field: 'currentAgent' as const, message: 'sessions unreadable' }] };
    expect(fieldError(now, 'currentAgent')).toBe('sessions unreadable');
  });
});

describe('modelHealth', () => {
  it('uses the singular for one warning', () => {
    expect(modelHealthSummary(1)).toBe('cycle analysis not available yet · 1 warning');
  });

  it('uses the plural for two warnings', () => {
    expect(modelHealthSummary(2)).toBe('cycle analysis not available yet · 2 warnings');
  });

  it('uses the plural for zero warnings', () => {
    expect(modelHealthSummary(0)).toBe('cycle analysis not available yet · 0 warnings');
  });

  it('is warn only when there are warnings', () => {
    expect(modelHealthTone(1)).toBe('warn');
    expect(modelHealthTone(0)).toBe('neutral');
  });
});

describe('queueEmpty', () => {
  const empty = {
    ...mockNow,
    reviewQueue: {
      proposedTags: { count: 0, items: [] },
      inReviewTasks: { count: 0, items: [] },
    },
  };

  it('is true when no tag and no task waits', () => {
    expect(queueEmpty(empty)).toBe(true);
  });

  it('is false when a proposed tag waits', () => {
    expect(queueEmpty({ ...empty, reviewQueue: { ...empty.reviewQueue, proposedTags: { count: 1, items: [] } } })).toBe(false);
  });

  it('is false when an in-review task waits', () => {
    expect(queueEmpty({ ...empty, reviewQueue: { ...empty.reviewQueue, inReviewTasks: { count: 1, items: [] } } })).toBe(false);
  });
});

describe('shortWorktree', () => {
  it('keeps the last three segments of a long path', () => {
    expect(shortWorktree('/work/.fluid-coding/worktrees/local-12-1a2b3c4d')).toBe(
      '…/.fluid-coding/worktrees/local-12-1a2b3c4d',
    );
  });

  it('keeps a path of three segments or fewer unchanged', () => {
    expect(shortWorktree('/work/repo')).toBe('/work/repo');
    expect(shortWorktree('a/b/c')).toBe('a/b/c');
  });
});

describe('diffHref', () => {
  it('encodes the worktree path in the query', () => {
    expect(diffHref('/work/a b/x')).toBe('/changes?worktree=%2Fwork%2Fa%20b%2Fx');
  });

  it('falls back to /changes without a worktree', () => {
    expect(diffHref(null)).toBe('/changes');
    expect(diffHref('')).toBe('/changes');
  });
});

describe('confidencePercent', () => {
  it('rounds 0..1 to a whole percentage', () => {
    expect(confidencePercent(0.82)).toBe(82);
    expect(confidencePercent(0.745)).toBe(75);
    expect(confidencePercent(0)).toBe(0);
    expect(confidencePercent(1)).toBe(100);
  });

  it('returns null without a confidence', () => {
    expect(confidencePercent(null)).toBeNull();
  });

  it('clamps out-of-range values', () => {
    expect(confidencePercent(1.4)).toBe(100);
    expect(confidencePercent(-0.2)).toBe(0);
  });
});

describe('startDisabledReason', () => {
  it('allows starting local tasks', () => {
    expect(startDisabledReason('local')).toBeNull();
  });

  it('explains why remote tasks cannot start', () => {
    expect(startDisabledReason('github')).toBe('Remote tasks are read-only; open it on the forge');
    expect(startDisabledReason('gitlab')).toBe('Remote tasks are read-only; open it on the forge');
  });
});

describe('eyebrowLabel', () => {
  it('joins the project and the branch of the main checkout', () => {
    expect(eyebrowLabel('fluid-coding', 'main')).toBe('fluid-coding · main');
  });

  it('shows the project alone when the branch is unknown', () => {
    expect(eyebrowLabel('fluid-coding', null)).toBe('fluid-coding');
  });

  it('falls back when no project is loaded', () => {
    expect(eyebrowLabel(null, 'main')).toBe('Workbench / Home');
  });
});
