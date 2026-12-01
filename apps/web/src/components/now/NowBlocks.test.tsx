import { renderToStaticMarkup } from 'react-dom/server';
import { MemoryRouter } from 'react-router-dom';
import type { Now } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { mockNow } from '../../mock/now';
import { NeedsYouBlock } from './NeedsYouBlock';
import { NextBlock } from './NextBlock';
import { NowSkeleton } from './NowSkeleton';
import { WorkingBlock } from './WorkingBlock';

const noop = () => undefined;
const nowMs = Date.parse('2026-11-25T10:08:00Z');

const emptyNow: Now = {
  ...mockNow,
  toReview: { ...mockNow.toReview, patches: { count: 0, items: [] } },
  reviewQueue: { proposedTags: { count: 0, items: [] }, inReviewTasks: { count: 0, items: [] } },
};

function html(node: React.ReactElement): string {
  return renderToStaticMarkup(<MemoryRouter>{node}</MemoryRouter>);
}

function working(agent: Now['currentAgent'], task: Now['currentTask'], error: string | null = null) {
  return html(
    <WorkingBlock agent={agent} task={task} error={error} nowMs={nowMs}
      onOpenConversation={noop} onRetry={noop} />,
  );
}

describe('WorkingBlock', () => {
  it('folds to one line with no panel when there is no agent and no task', () => {
    const out = working(null, null);
    expect(out).toContain('now-fold');
    expect(out).toContain('No agent run and no task in progress.');
    expect(out).not.toContain('panel-body');
    expect(out).not.toContain('not available yet');
  });

  it('shows the agent and the task together', () => {
    const out = working(mockNow.currentAgent, mockNow.currentTask);
    expect(out).toContain('Working');
    expect(out).toContain('Review the parser changes');
    expect(out).toContain('waiting on you');
    expect(out).toContain('href="#now-to-review"');
    expect(out).toContain('Open conversation');
    expect(out).toContain('Add task tracking to fluid-coding');
    expect(out).toContain('12-add-task-tracking');
    expect(out).toContain('Review');
    expect(out).toContain('href="/review/changes?worktree=');
    expect(out).not.toContain('not available yet');
  });

  it('keeps the block and shows Retry when the sessions failed to load', () => {
    const out = working(null, null, 'Could not read the agent sessions.');
    expect(out).toContain('Could not read the agent sessions.');
    expect(out).toContain('Retry');
  });
});

describe('NeedsYouBlock', () => {
  const render = (now: Now, applyingId: string | null = null) =>
    html(<NeedsYouBlock now={now} applyingId={applyingId} onApply={noop} />);

  it('folds to one line and keeps the review anchor when nothing waits', () => {
    const out = render(emptyNow);
    expect(out).toContain('id="now-to-review"');
    expect(out).toContain('Nothing waiting for review.');
    expect(out).not.toContain('panel-body');
  });

  it('shows patches, proposed tags and tasks in review under one heading', () => {
    const out = render({
      ...emptyNow,
      toReview: {
        ...emptyNow.toReview,
        patches: { count: 1, items: [{ id: 'p-1', taskKey: 'local:1', branch: null, summary: 'Add script', fileCount: 2 }] },
      },
      reviewQueue: {
        proposedTags: { count: 1, items: [{ id: 't1', targetKey: 'layer:index', targetName: '', confidence: 0.5 }] },
        inReviewTasks: { count: 0, items: [] },
      },
    });
    expect(out).toContain('2 to review');
    expect(out).toContain('Add script');
    expect(out).toContain('href="/changes?patch=p-1"');
    expect(out).toContain('Proposed tags');
    expect(out).not.toContain('Tasks in review');
  });

  it('disables only the patch being applied', () => {
    const patches = {
      count: 2,
      items: [
        { id: 'a', taskKey: 'local:1', branch: null, summary: 'A', fileCount: 1 },
        { id: 'b', taskKey: 'local:1', branch: null, summary: 'B', fileCount: 1 },
      ],
    };
    const out = render({ ...emptyNow, toReview: { ...emptyNow.toReview, patches } }, 'a');
    expect(out.match(/Applying…/g)).toHaveLength(1);
  });
});

describe('NextBlock', () => {
  const task = mockNow.nextTask!;
  const render = (props: Partial<Parameters<typeof NextBlock>[0]> = {}) =>
    html(<NextBlock task={task} promote={false} starting={false} startDisabledReason={null}
      onStart={noop} {...props} />);

  it('folds with a New task link when todo is empty', () => {
    const out = render({ task: null });
    expect(out).toContain('Nothing in todo.');
    expect(out).toContain('New task');
    expect(out).not.toContain('Start work');
  });

  it('shows Start work, primary only when nothing is in progress', () => {
    expect(render({ promote: true })).toContain('btn btn-primary');
    expect(render()).not.toContain('btn-primary');
    expect(render()).toContain('Start work');
  });

  it('disables Start work with the reason, or while starting', () => {
    expect(render({ startDisabledReason: 'Read-only' })).toContain('title="Read-only"');
    expect(render({ starting: true })).toContain('Starting…');
  });
});

describe('NowSkeleton', () => {
  it('renders three placeholder panels in a busy region', () => {
    const out = renderToStaticMarkup(<NowSkeleton />);
    expect(out).toContain('aria-busy="true"');
    expect(out.split('class="panel now-skel"')).toHaveLength(4);
  });
});
