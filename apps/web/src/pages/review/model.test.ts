import { describe, expect, it } from 'vitest';
import { barNeedsAttention, barOpen, parseCollapsed, serializeCollapsed, decisionPlan, discardConfirmation, refusalMessage, serverReason, type ForgeLookup, type ForgeProvider } from './model';

const on = (provider: ForgeProvider | null, existing: Extract<ForgeLookup, { status: 'ready' }>['existing'] = null): ForgeLookup => ({
  status: 'ready',
  provider,
  existing,
});

const local = {
  source: 'local' as const,
  status: 'in_review' as const,
  branch: '14-x',
  links: { pullRequests: [] as string[] },
};

describe('decisionPlan', () => {
  it('merges a local task in review that changed files', () => {
    expect(decisionPlan(local, 3)).toEqual({ integration: { kind: 'merge' }, canComment: true, blocked: null, pending: false });
  });
  it('refuses to merge when nothing changed', () => {
    expect(decisionPlan(local, 0).blocked).toBe('Nothing to merge: no file changed');
  });
  it('waits while the scoped diff has not loaded instead of refusing', () => {
    const plan = decisionPlan(local, null);
    expect(plan.pending).toBe(true);
    expect(plan.blocked).toBeNull();
  });
  it('refuses a task that is not in review', () => {
    const plan = decisionPlan({ ...local, status: 'in_progress' }, 2);
    expect(plan.blocked).toMatch(/not in review/);
    expect(plan.canComment).toBe(false);
  });
  it('refuses a task without a branch', () => {
    expect(decisionPlan({ ...local, branch: undefined }, 2).blocked).toMatch(/no branch/);
  });
  it('offers the linked pull request for a forge task', () => {
    const plan = decisionPlan({ ...local, source: 'github', links: { pullRequests: ['https://x/pull/1'] } }, 0);
    expect(plan.integration).toEqual({ kind: 'pull-request', url: 'https://x/pull/1' });
    expect(plan.canComment).toBe(false);
    expect(plan.blocked).toBeNull();
  });
  it('has no url when a forge task has no pull request', () => {
    expect(decisionPlan({ ...local, source: 'gitlab' }, 1).integration).toEqual({ kind: 'pull-request', url: null });
  });
});

describe('decisionPlan with a forge account', () => {
  it('opens a pull request instead of merging', () => {
    expect(decisionPlan(local, 3, on('github'))).toEqual({
      integration: { kind: 'open', provider: 'github' },
      canComment: true,
      blocked: null,
      pending: false,
    });
  });
  it('still refuses an empty branch or a task not in review', () => {
    expect(decisionPlan(local, 0, on('gitlab')).blocked).toMatch(/Nothing to open a pull request/);
    expect(decisionPlan({ ...local, status: 'in_progress' }, 2, on('github')).blocked).toMatch(/not in review/);
  });
  it('links the request once it exists, whatever the forge', () => {
    const linked = { ...local, links: { pullRequests: ['https://x/pull/2'] } };
    expect(decisionPlan(linked, 3, on('github')).integration).toEqual({ kind: 'pull-request', url: 'https://x/pull/2' });
  });
  it('lets a forge task without a request open one', () => {
    expect(decisionPlan({ ...local, source: 'github' }, 1, on('github')).integration.kind).toBe('open');
  });
  it('shows the forge message of a refused request', () => {
    const message = '/tasks/x/pull-request failed: A pull request already exists for badetitou:work.';
    expect(refusalMessage('pull-request', message)).toBe('A pull request already exists for badetitou:work.');
    expect(refusalMessage('pull-request', '/t failed: could not push w: remote: denied')).toMatch(/could not be pushed. remote: denied/);
  });
});

describe('decisionPlan with an existing pull request', () => {
  const existing = { number: 17, url: 'https://github.com/o/r/pull/17', state: 'merged' as const };
  it('shows the request and its state instead of offering to open one', () => {
    const plan = decisionPlan(local, 3, on('github', existing));
    expect(plan.integration).toEqual({ kind: 'existing', request: existing });
    expect(plan.blocked).toBeNull();
    expect(plan.canComment).toBe(true);
  });
  it('shows it even when nothing changed or the task left review', () => {
    expect(decisionPlan({ ...local, status: 'in_progress' }, 0, on('github', existing)).integration.kind).toBe('existing');
  });
  it('waits for the forge answer before offering anything', () => {
    const plan = decisionPlan(local, 3, { status: 'loading' });
    expect(plan.pending).toBe(true);
    expect(plan.integration).toEqual({ kind: 'checking' });
  });
  it('offers neither merge nor open when the status cannot be read', () => {
    const plan = decisionPlan(local, 3, { status: 'unavailable' });
    expect(plan.integration).toEqual({ kind: 'unavailable' });
    expect(plan.pending).toBe(false);
    expect(plan.blocked).toBeNull();
  });
});

describe('refusalMessage', () => {
  it('strips the request path', () => {
    expect(serverReason('/tasks/local%3A14/merge failed: boom')).toBe('boom');
    expect(serverReason('plain')).toBe('plain');
  });
  it('explains a dirty main checkout', () => {
    const text = refusalMessage(
      'merge',
      '/tasks/x/merge failed: could not merge b: git could not merge: error: Your local changes to the following files would be overwritten by merge: a.rs. Please commit your changes or stash them',
    );
    expect(text).toMatch(/uncommitted changes/);
  });
  it('explains a merge in progress and a conflict', () => {
    expect(
      refusalMessage('merge', 'x failed: could not merge b: a merge is already in progress in the main checkout'),
    ).toMatch(/middle of a merge/);
    expect(refusalMessage('merge', 'x failed: could not merge b: git could not merge: CONFLICT (content): Merge conflict in a.rs')).toMatch(
      /conflicts with main/,
    );
  });
  it('does not read other words as a dirty checkout or a conflict', () => {
    expect(refusalMessage('merge', 'x failed: could not merge b: the repo is dirty-ish')).not.toMatch(/uncommitted/);
    expect(refusalMessage('merge', 'x failed: could not merge b: resolved conflicts earlier')).not.toMatch(/conflicts with main/);
  });
  it('maps a forge refusal', () => {
    expect(refusalMessage('merge', 'x failed: no open pull or merge request for b')).toMatch(/No open pull request/);
    expect(refusalMessage('merge', 'x failed: could not merge https://g/pull/1: 405')).toMatch(/refused/);
  });
  it('maps comment refusals and keeps unknown reasons', () => {
    expect(refusalMessage('comment', 'x failed: comment cannot be blank')).toMatch(/Write a comment/);
    expect(refusalMessage('comment', 'x failed: only a task in review takes a comment; send')).toMatch(/not in review/);
    expect(refusalMessage('discard', 'x failed: forge down')).toBe('forge down');
  });
});

describe('discardConfirmation', () => {
  it('archives a local task and closes a forge one', () => {
    const base = { key: 'local:1', title: 'T' };
    expect(discardConfirmation({ ...base, source: 'local' }).confirmLabel).toBe('Discard branch');
    expect(discardConfirmation({ ...base, source: 'github' }).confirmLabel).toBe('Close on GitHub');
    expect(discardConfirmation({ ...base, source: 'gitlab' }).message).toMatch(/GitLab/);
  });
});

describe('decision bar collapsed state', () => {
  it('parses and serialises the stored value, defaulting to expanded', () => {
    expect(parseCollapsed('1')).toBe(true);
    expect(parseCollapsed('0')).toBe(false);
    expect(parseCollapsed(null)).toBe(false);
    expect(parseCollapsed('garbage')).toBe(false);
    expect(parseCollapsed(serializeCollapsed(true))).toBe(true);
    expect(parseCollapsed(serializeCollapsed(false))).toBe(false);
  });
  it('stays open when a message or the comment box needs attention', () => {
    const quiet = { writing: false, refusal: null, notice: null, dirtyFiles: null };
    expect(barNeedsAttention(quiet)).toBe(false);
    expect(barNeedsAttention({ ...quiet, writing: true })).toBe(true);
    expect(barNeedsAttention({ ...quiet, refusal: 'no' })).toBe(true);
    expect(barNeedsAttention({ ...quiet, notice: 'ok' })).toBe(true);
    expect(barNeedsAttention({ ...quiet, dirtyFiles: ['a.ts'] })).toBe(true);
    expect(barOpen(true, false)).toBe(false);
    expect(barOpen(true, true)).toBe(true);
    expect(barOpen(false, false)).toBe(true);
  });
});
