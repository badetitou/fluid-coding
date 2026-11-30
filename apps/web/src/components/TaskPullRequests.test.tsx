import type { LinkedPullRequest } from '@fluid-coding/contracts';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { PullRequestsSection } from './TaskPullRequests';

const open: LinkedPullRequest = {
  number: 96,
  title: 'Show linked PRs in the task panel',
  state: 'open',
  draft: false,
  conflicting: false,
  url: 'https://github.com/badetitou/fluid-coding/pull/96',
  checks: {
    state: 'failure',
    items: [
      { name: 'cargo test', status: 'passed', url: 'https://github.com/x/runs/1' },
      { name: 'pnpm test', status: 'failed' },
    ],
  },
};

const noChecks: LinkedPullRequest = {
  ...open,
  number: 102,
  title: 'Docs only',
  state: 'merged',
  checks: { state: 'none', items: [] },
};

describe('PullRequestsSection', () => {
  it('shows each linked request with its number, title, state and aggregated checks', () => {
    const html = renderToStaticMarkup(
      <PullRequestsSection taskKey="github:badetitou/fluid-coding#96" state={{ status: 'ready', pullRequests: [open] }} />,
    );
    expect(html).toContain('aria-label="Linked pull requests"');
    expect(html).toContain('#96 Show linked PRs in the task panel');
    expect(html).toContain('Open');
    expect(html).toContain('Checks failed');
    expect(html).toContain('cargo test');
    expect(html).toContain('pnpm test');
    expect(html).toContain('failed');
  });

  it('shows an explicit no-checks state for a request without checks', () => {
    const html = renderToStaticMarkup(
      <PullRequestsSection taskKey="github:badetitou/fluid-coding#96" state={{ status: 'ready', pullRequests: [noChecks] }} />,
    );
    expect(html).toContain('No checks');
    expect(html).toContain('Merged');
  });

  it('offers the merge conflict fix on a request that conflicts, and only then', () => {
    const conflicting = renderToStaticMarkup(
      <PullRequestsSection taskKey="github:x#96" state={{ status: 'ready', pullRequests: [{ ...open, conflicting: true }] }} />,
    );
    expect(conflicting).toContain('aria-label="Fix merge conflict"');
    const clean = renderToStaticMarkup(
      <PullRequestsSection taskKey="github:x#96" state={{ status: 'ready', pullRequests: [open] }} />,
    );
    expect(clean).not.toContain('Fix merge conflict');
  });

  it('renders no section at all when nothing is linked', () => {
    expect(renderToStaticMarkup(<PullRequestsSection taskKey="github:badetitou/fluid-coding#96" state={{ status: 'ready', pullRequests: [] }} />)).toBe('');
  });

  it('shows a visible error without hiding the rest of the panel', () => {
    const html = renderToStaticMarkup(
      <PullRequestsSection taskKey="github:badetitou/fluid-coding#96" state={{ status: 'error', message: 'forge request failed' }} />,
    );
    expect(html).toContain('role="alert"');
    expect(html).toContain('Linked pull requests unavailable: forge request failed');
  });
});
