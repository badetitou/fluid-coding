import type { Task } from '@fluid-coding/contracts';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { TaskBoard } from './TaskBoard';

const noop = () => undefined;

function task(key: string, status: Task['status']): Task {
  return {
    version: 1,
    key,
    source: 'local',
    number: Number(key.split(':')[1]),
    title: `Task ${key}`,
    body: '',
    status,
    children: [],
    labels: [],
    assignees: [],
    autowork: false,
    createdAt: '2026-11-27T10:00:00Z',
    updatedAt: '2026-11-27T10:00:00Z',
    links: { symbols: [], cells: [], changes: [], pullRequests: [] },
  };
}

describe('TaskBoard', () => {
  it('marks doing, review and done as drop targets and leaves todo out', () => {
    const markup = renderToStaticMarkup(
      <TaskBoard
        tasks={[task('local:1', 'todo')]}
        selectedKey={null}
        onSelect={noop}
        onDrop={noop}
        actions={{ onAdvance: noop, onDelete: noop, onArchive: noop, onReview: noop, onMerge: noop }}
      />,
    );
    expect(markup).toContain('data-status="todo" data-droppable="false"');
    expect(markup).toContain('data-status="in_progress" data-droppable="true"');
    expect(markup).toContain('data-status="in_review" data-droppable="true"');
    expect(markup).toContain('data-status="done" data-droppable="true"');
  });

  it('passes one grouped check state down to the matching GitHub card', () => {
    const github = { ...task('github:o/r#1', 'in_progress'), source: 'github' as const };
    const markup = renderToStaticMarkup(
      <TaskBoard
        tasks={[github]}
        selectedKey={null}
        onSelect={noop}
        onDrop={noop}
        actions={{ onAdvance: noop, onDelete: noop, onArchive: noop, onReview: noop, onMerge: noop }}
        checks={{ 'github:o/r#1': 'success' }}
      />,
    );
    expect(markup).toContain('aria-label="CI checks passed"');
  });
});
