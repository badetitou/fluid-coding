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
      onAdvance={() => undefined}
      onDelete={() => undefined}
      onReview={() => undefined}
    />,
  );
}

describe('TaskCard', () => {
  it('offers a Review action only for an in-review task with a branch', () => {
    expect(render(task({ status: 'in_review', branch: '10-inspect' }))).toContain('>Review<');
    expect(render(task({ status: 'in_review' }))).not.toContain('>Review<');
    expect(render(task({ status: 'todo', branch: '10-inspect' }))).not.toContain('>Review<');
  });
});
