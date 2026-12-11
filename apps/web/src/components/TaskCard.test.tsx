import type { ChecksState, Task } from '@fluid-coding/contracts';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { TaskCard, type TaskCardSignals } from './TaskCard';

function task(overrides: Partial<Task>): Task {
  return {
    version: 1,
    key: 'local:10',
    source: 'local',
    number: 10,
    title: 'Inspect the worktree',
    body: '',
    status: 'todo',
    children: [],
    labels: [],
    assignees: [],
    autowork: false,
    createdAt: '2026-11-27T10:00:00Z',
    updatedAt: '2026-11-27T10:00:00Z',
    links: { changes: [], pullRequests: [] },
    ...overrides,
  };
}

function render(card: Task, checkState?: ChecksState, expanded = false, run?: TaskCardSignals['run']): string {
  return renderToStaticMarkup(
    <TaskCard
      task={card}
      selected={false}
      onSelect={() => undefined}
      signals={{ checks: checkState, run }}
      panels={{ expanded, onToggleExpand: () => undefined }}
      actions={{
        onAdvance: () => undefined,
        onDelete: () => undefined,
        onArchive: () => undefined,
        onReview: () => undefined,
      }}
    />,
  );
}

describe('TaskCard', () => {
  it('offers a Review action only for an in-review task with a branch', () => {
    expect(render(task({ status: 'in_review', branch: '10-inspect' }))).toContain('>Review<');
    expect(render(task({ status: 'in_review' }))).not.toContain('>Review<');
    expect(render(task({ status: 'todo', branch: '10-inspect' }))).not.toContain('>Review<');
  });

  it('keeps merging off the card: the decision lives on the Review page', () => {
    expect(render(task({ status: 'in_review', branch: '10-inspect' }))).not.toContain('Merge and close');
  });

  it('offers archive and trash in the done column, and the usual delete elsewhere', () => {
    const done = render(task({ status: 'done' }));
    expect(done).toContain('>Archive<');
    expect(done).toContain('>Trash<');
    expect(done).not.toContain('>Delete<');
    const todo = render(task({ status: 'todo' }));
    expect(todo).toContain('>Delete<');
    expect(render(task({ status: 'todo', source: 'local' }))).toContain('aria-label="Move on from');
    expect(todo).not.toContain('>Archive<');
  });

  it('can be dragged, and the arrow button is not offered once the task is done', () => {
    expect(render(task({ status: 'todo' }))).toContain('draggable="true"');
    expect(render(task({ status: 'done' }))).not.toContain('title="Move on from');
  });

  it('shows the CI icon only on a GitHub card with a state worth showing', () => {
    const github = task({ source: 'github', key: 'github:o/r#10' });
    expect(render(github, 'failure')).toContain('aria-label="CI checks failed"');
    expect(render(github, 'pending')).toContain('data-glyph="spinner"');
    expect(render(github, 'success')).toContain('aria-label="CI checks passed"');
    expect(render(github, 'none')).not.toContain('task-ci-icon');
    expect(render(github)).not.toContain('task-ci-icon');
    expect(render(task({ source: 'local' }), 'success')).not.toContain('task-ci-icon');
  });

  it('shows the agent run as a pill that names the state, and nothing when idle', () => {
    const long = task({ title: 'A very long title '.repeat(20) });
    const running = render(long, undefined, false, { state: 'running', conversationId: 'c1', agent: 'fluid', tail: 'Reading the diff', tools: { total: 0, searches: 0, edits: 0 }, steps: [] });
    expect(running).toContain('data-run="running"');
    expect(running).toContain('>Running<');
    expect(running).toContain('aria-label="Running: open the conversation of A very long title');
    expect(render(long, undefined, false, { state: 'waiting', conversationId: 'c1', agent: 'fluid', tail: 'Reading the diff', tools: { total: 0, searches: 0, edits: 0 }, steps: [] })).toContain(
      '>Waiting for your answer<',
    );
    expect(render(long, undefined, false, { state: 'failed', conversationId: 'c1', agent: 'fluid', tail: 'Reading the diff', tools: { total: 0, searches: 0, edits: 0 }, steps: [] })).toContain('>Run failed<');
    // The activity panel is closed until the card is expanded: only its trigger renders.
    expect(running).toContain('>Activity<');
    expect(running).not.toContain('Reading the diff');
    expect(render(long)).not.toContain('task-run-pill');
  });

  const parent = task({
    childCounts: { total: 5, done: 2, inProgress: 1 },
    childItems: [{ key: 'local:11', number: 11, title: 'First child', status: 'done' }],
  });

  it('shows a progress bar and a collapsed toggle on a parent, and nothing on a flat card', () => {
    const html = render(parent);
    expect(html).toContain('role="progressbar"');
    expect(html).toContain('aria-valuenow="2"');
    expect(html).toContain('aria-valuemax="5"');
    expect(html).toContain('aria-valuetext="2 of 5 sub-tasks done"');
    expect(html).toContain('2/5 done');
    expect(html).toContain('aria-expanded="false"');
    expect(html).toContain('aria-label="Show 5 sub-tasks"');
    expect(html).not.toContain('task-child-row');
    expect(render(task({}))).not.toContain('progressbar');
    expect(render(task({ childCounts: { total: 0, done: 0, inProgress: 0 } }))).not.toContain('progressbar');
  });

  it('lists the child rows when expanded', () => {
    const html = render(parent, undefined, true);
    expect(html).toContain('aria-expanded="true"');
    expect(html).toContain('aria-label="#11 First child, Done"');
    expect(html).toContain('4 more not listed here');
  });

  it('puts a parent chip on a sub-task: a button on the board, plain text off it', () => {
    const child = task({ parent: 'local:3', parentTitle: 'Export orders', parentStatus: 'todo' });
    expect(render(child)).toContain('title="Sub-task of local:3: Export orders"');
    expect(render(child)).not.toContain('data-plain');
    expect(render(child)).toContain('↳ local:3 Export orders');
    expect(render(child)).not.toContain('sub of');
    const orphan = task({ parent: 'github:o/r#9' });
    expect(render(orphan)).toContain('data-plain="true"');
    expect(render(orphan)).toContain('↳ #9');
  });
});
