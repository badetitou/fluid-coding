import type { Task } from '@fluid-coding/contracts';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { TaskBreadcrumb } from './TaskBreadcrumb';
import { TaskNestingPanel, type TaskNesting } from './TaskNestingPanel';

function task(overrides: Partial<Task>): Task {
  return {
    version: 1,
    key: 'local:1',
    source: 'local',
    number: 1,
    title: 'Export orders',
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

const nesting = (overrides: Partial<TaskNesting>): TaskNesting => ({
  parent: null,
  state: 'ready',
  canBack: false,
  onOpen: () => undefined,
  onBack: () => undefined,
  onRetry: () => undefined,
  ...overrides,
});

const items = Array.from({ length: 14 }, (_, index) => ({
  key: `local:${index + 2}`,
  number: index + 2,
  title: `Child ${index + 2}`,
  status: 'todo' as const,
}));

describe('TaskNestingPanel', () => {
  it('lists the sub-tasks of a parent, 10 first and then Show all', () => {
    const parent = task({ childCounts: { total: 14, done: 2, inProgress: 0 }, childItems: items });
    const html = renderToStaticMarkup(<TaskNestingPanel task={parent} nesting={nesting({})} />);
    expect(html).toContain('Sub-tasks');
    expect(html).toContain('2/14');
    expect(html.match(/class="task-child-row"/g)).toHaveLength(10);
    expect(html).toContain('Show all 14');
  });

  it('shows the parent row and the siblings, marking the current one', () => {
    const parent = task({ childCounts: { total: 14, done: 2, inProgress: 0 }, childItems: items });
    const child = task({ key: 'local:3', number: 3, parent: 'local:1', parentTitle: 'Export orders' });
    const html = renderToStaticMarkup(<TaskNestingPanel task={child} nesting={nesting({ parent })} />);
    expect(html).toContain('task-parent-row');
    expect(html).toContain('2/14 done');
    expect(html).toContain('Siblings');
    expect(html).toContain('aria-current="true"');
  });

  it('renders a skeleton while loading and an inline error with Retry', () => {
    const child = task({ parent: 'local:9' });
    const loading = renderToStaticMarkup(<TaskNestingPanel task={child} nesting={nesting({ state: 'loading' })} />);
    expect(loading.match(/task-skeleton-row/g)).toHaveLength(3);
    const failed = renderToStaticMarkup(<TaskNestingPanel task={child} nesting={nesting({ state: 'error' })} />);
    expect(failed).toContain('Sub-tasks unavailable');
    expect(failed).toContain('>Retry<');
  });

  it('renders nothing for a flat task or an empty parent', () => {
    expect(renderToStaticMarkup(<TaskNestingPanel task={task({})} nesting={nesting({ state: 'hidden' })} />)).toBe('');
  });
});

describe('TaskBreadcrumb', () => {
  const child = task({ key: 'local:3', number: 3, parent: 'local:1', parentTitle: 'Export orders', parentStatus: 'todo' });

  it('shows the parent title and the number, with Back only after navigating', () => {
    const plain = renderToStaticMarkup(<TaskBreadcrumb task={child} canBack={false} onOpen={() => undefined} onBack={() => undefined} />);
    expect(plain).toContain('Export orders');
    expect(plain).toContain('#3');
    expect(plain).not.toContain('Back');
    const back = renderToStaticMarkup(<TaskBreadcrumb task={child} canBack onOpen={() => undefined} onBack={() => undefined} />);
    expect(back).toContain('Back (Alt+Left)');
  });

  it('is absent for a flat task', () => {
    expect(renderToStaticMarkup(<TaskBreadcrumb task={task({})} canBack={false} onOpen={() => undefined} onBack={() => undefined} />)).toBe('');
  });
});
