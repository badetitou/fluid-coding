import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { ArchivedTasks } from './ArchivedTasks';

describe('ArchivedTasks', () => {
  it('shows an empty state and lists archived tasks with a restore action', () => {
    expect(renderToStaticMarkup(<ArchivedTasks tasks={[]} onRestore={() => undefined} />)).toContain(
      'No archived tasks.',
    );
    const markup = renderToStaticMarkup(
      <ArchivedTasks
        tasks={[
          {
            version: 1, key: 'local:3', source: 'local', number: 3, title: 'Old idea', body: '',
            status: 'archived', children: [], labels: [], assignees: [], autowork: false,
            createdAt: 'x', updatedAt: 'x', links: { symbols: [], cells: [], changes: [], pullRequests: [] },
          },
        ]}
        onRestore={() => undefined}
      />,
    );
    expect(markup).toContain('Old idea');
    expect(markup).toContain('>Restore<');
  });
});
