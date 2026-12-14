import { renderToStaticMarkup } from 'react-dom/server';
import type { Task } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { DecisionBar } from './DecisionBar';
import { decisionPlan, noForge, type ForgeLookup } from './model';

const task = {
  key: 'local:14',
  title: 'Fix login',
  source: 'local',
  status: 'in_review',
  branch: '14-fix-login',
  links: { changes: [], pullRequests: [] },
} as unknown as Task;

const idle: Parameters<typeof DecisionBar>[0]['decision'] = {
  busy: null,
  refusal: null,
  notice: null,
  dirtyFiles: null,
  comment: () => Promise.resolve(),
  merge: () => Promise.resolve(),
  openRequest: () => Promise.resolve(),
  discard: () => Promise.resolve(),
};

function render(t: Task, decision = idle, files = 2, lookup: ForgeLookup = noForge): string {
  return renderToStaticMarkup(<DecisionBar task={t} plan={decisionPlan(t, files, lookup)} decision={decision} onRetry={() => undefined} />);
}

describe('DecisionBar', () => {
  it('offers comment, merge and discard for a local task', () => {
    const html = render(task);
    expect(html).toContain('Comment');
    expect(html).toContain('Merge into main');
    expect(html).toContain('Discard');
  });
  it('links the pull request of a forge task and hides comment', () => {
    const forge = { ...task, source: 'github', links: { ...task.links, pullRequests: ['https://x/pull/1'] } } as Task;
    const html = render(forge);
    expect(html).toContain('href="https://x/pull/1"');
    expect(html).toContain('Open pull request');
    expect(html).not.toContain('>Comment<');
  });
  it('offers to open a pull request instead of merging when a forge account is linked', () => {
    const html = render(task, idle, 2, { status: 'ready', provider: 'gitlab', existing: null });
    expect(html).toContain('Open pull request');
    expect(html).not.toContain('Merge into main');
  });
  it('shows the existing pull request and its state instead of Open pull request', () => {
    const existing = { number: 17, url: 'https://github.com/o/r/pull/17', state: 'draft' as const };
    const html = render(task, idle, 2, { status: 'ready', provider: 'github', existing });
    expect(html).toContain('href="https://github.com/o/r/pull/17"');
    expect(html).toContain('#17');
    expect(html).toContain('draft');
    expect(html).not.toContain('Open pull request');
    expect(html).not.toContain('Merge into main');
  });
  it('says the status is unavailable with a retry, and offers neither merge nor open', () => {
    const html = render(task, idle, 2, { status: 'unavailable' });
    expect(html).toContain('PR status unavailable');
    expect(html).toContain('Retry');
    expect(html).not.toContain('Open pull request');
    expect(html).not.toContain('Merge into main');
  });
  it('disables merge and says why when no file changed', () => {
    const html = render(task, idle, 0);
    expect(html).toMatch(/<button[^>]*disabled=""[^>]*>Merge into main/);
    expect(html).toContain('Nothing to merge: no file changed');
  });
  it('lists the dirty files of main with a retry above the actions', () => {
    const html = render(task, { ...idle, dirtyFiles: ['src/a.ts', 'README.md'] });
    expect(html).toContain('role="alert"');
    expect(html).toContain('src/a.ts');
    expect(html).toContain('Retry');
    expect(html.indexOf('Retry')).toBeLessThan(html.indexOf('Merge into main'));
  });
  it('shows a refusal inline as an alert', () => {
    const html = render(task, { ...idle, refusal: 'The main checkout has uncommitted changes.' });
    expect(html).toContain('role="alert"');
    expect(html).toContain('uncommitted changes');
  });
  it('renders an expanded collapse toggle wired to the bar body', () => {
    const html = render(task);
    expect(html).toContain('aria-expanded="true"');
    expect(html).toContain('aria-controls="decision-bar-body"');
    expect(html).toContain('id="decision-bar-body"');
  });
});
