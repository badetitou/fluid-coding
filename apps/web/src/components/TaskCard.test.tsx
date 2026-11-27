import type { Task } from '@fluid-coding/contracts';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { TaskCard } from './TaskCard';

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
    links: { symbols: [], cells: [], changes: [], pullRequests: [] },
    ...overrides,
  };
}

function render(card: Task): string {
  return renderToStaticMarkup(
    <TaskCard
      task={card}
      selected={false}
      onSelect={() => undefined}
      actions={{
        onAdvance: () => undefined,
        onDelete: () => undefined,
        onArchive: () => undefined,
        onReview: () => undefined,
        onMerge: () => undefined,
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

  it('offers an icon-only merge-and-close action only for a local in-review task with a branch', () => {
    const mergeLabel = 'aria-label="Merge and close"';
    expect(render(task({ status: 'in_review', branch: '10-inspect' }))).toContain(mergeLabel);
    expect(render(task({ status: 'in_review' }))).not.toContain(mergeLabel);
    expect(render(task({ status: 'in_progress', branch: '10-inspect' }))).not.toContain(mergeLabel);
    expect(
      render(task({ source: 'github', key: 'github:o/r#10', status: 'in_review', branch: '10-inspect' })),
    ).not.toContain(mergeLabel);
  });

  it('offers archive and trash in the done column, and the usual delete elsewhere', () => {
    const done = render(task({ status: 'done' }));
    expect(done).toContain('>Archive<');
    expect(done).toContain('>Trash<');
    expect(done).not.toContain('>Supprimer<');
    const todo = render(task({ status: 'todo' }));
    expect(todo).toContain('>Supprimer<');
    expect(todo).not.toContain('>Archive<');
  });

  it('can be dragged, and the arrow button is not offered once the task is done', () => {
    expect(render(task({ status: 'todo' }))).toContain('draggable="true"');
    expect(render(task({ status: 'done' }))).not.toContain('title="Move from');
  });
});
