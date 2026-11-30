import type { Task } from '@fluid-coding/contracts';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { TaskDetail } from './TaskDetail';

function task(status: string): Task {
  return {
    version: 1,
    key: 'local:7',
    source: 'local',
    number: 7,
    title: 'Merge the search work',
    body: '',
    status,
    children: [],
    labels: [],
    assignees: [],
    autowork: false,
    createdAt: '2026-11-27T10:00:00Z',
    updatedAt: '2026-11-27T10:00:00Z',
    links: { symbols: [], cells: [], changes: [], pullRequests: [] },
  } as Task;
}

function render(status: string): string {
  const noop = () => undefined;
  return renderToStaticMarkup(
    <TaskDetail
      task={task(status)}
      brief={null}
      onMove={noop}
      onStart={noop}
      onReview={noop}
      onAnalyse={noop}
      onComment={noop}
    />,
  );
}

describe('TaskDetail merge conflict fix button', () => {
  it('is shown only on a task whose status is merge conflict', () => {
    expect(render('merge_conflict')).toContain('aria-label="Fix merge conflict"');
    for (const status of ['todo', 'in_progress', 'in_review', 'done', 'archived']) {
      expect(render(status)).not.toContain('Fix merge conflict');
    }
  });
});
