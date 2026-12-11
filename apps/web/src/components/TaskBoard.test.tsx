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
    links: { changes: [], pullRequests: [] },
  };
}

describe('TaskBoard', () => {
  it('marks running, ready and done as drop targets and leaves todo and needs you out', () => {
    const markup = renderToStaticMarkup(
      <TaskBoard
        tasks={[task('local:1', 'todo')]}
        selectedKey={null}
        onSelect={noop}
        onDrop={noop}
        actions={{ onAdvance: noop, onDelete: noop, onArchive: noop, onReview: noop }}
      />,
    );
    expect(markup).toContain('data-column="todo" data-droppable="false"');
    expect(markup).toContain('data-column="needs_you" data-droppable="false"');
    expect(markup).toContain('data-column="running" data-droppable="true"');
    expect(markup).toContain('data-column="ready" data-droppable="true"');
    expect(markup).toContain('data-column="done" data-droppable="true"');
  });

  it('passes one grouped check state down to the matching GitHub card', () => {
    const github = { ...task('github:o/r#1', 'in_progress'), source: 'github' as const };
    const markup = renderToStaticMarkup(
      <TaskBoard
        tasks={[github]}
        selectedKey={null}
        onSelect={noop}
        onDrop={noop}
        actions={{ onAdvance: noop, onDelete: noop, onArchive: noop, onReview: noop }}
        signals={{ checks: { 'github:o/r#1': 'success' } }}
      />,
    );
    expect(markup).toContain('aria-label="CI checks passed"');
  });

  it('places a card by its agent run and keeps Done collapsed', () => {
    const run = { state: 'waiting' as const, conversationId: 'c', agent: 'fluid', tail: 'Which branch?', tools: { total: 0, searches: 0, edits: 0 }, steps: [] };
    const markup = renderToStaticMarkup(
      <TaskBoard
        tasks={[task('local:1', 'in_progress'), task('local:2', 'done')]}
        selectedKey={null}
        onSelect={noop}
        onDrop={noop}
        actions={{ onAdvance: noop, onDelete: noop, onArchive: noop, onReview: noop }}
        signals={{ runs: { 'local:1': run } }}
      />,
    );
    const needsYou = markup.slice(markup.indexOf('data-column="needs_you"'), markup.indexOf('data-column="running"'));
    expect(needsYou).toContain('Task local:1');
    expect(needsYou).toContain('Waiting for your answer');
    expect(markup.slice(markup.indexOf('data-column="done"'))).not.toContain('Task local:2');
  });

  it('shows skeletons while loading with no task yet', () => {
    const markup = renderToStaticMarkup(
      <TaskBoard tasks={[]} selectedKey={null} onSelect={noop} onDrop={noop} actions={{ onAdvance: noop, onDelete: noop, onArchive: noop, onReview: noop }} display={{ loading: true }} />,
    );
    expect(markup).toContain('data-slot="skeleton"');
    expect(markup).not.toContain('Nothing to review yet');
  });
});
