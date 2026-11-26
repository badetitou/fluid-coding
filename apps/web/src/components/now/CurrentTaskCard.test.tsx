import { renderToStaticMarkup } from 'react-dom/server';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it } from 'vitest';
import { mockNow } from '../../mock/now';
import { CurrentTaskCard } from './CurrentTaskCard';

function render(task: typeof mockNow.currentTask, nextTaskKey: string | null) {
  return renderToStaticMarkup(
    <MemoryRouter>
      <CurrentTaskCard task={task} nextTaskKey={nextTaskKey} />
    </MemoryRouter>,
  );
}

describe('CurrentTaskCard', () => {
  it('shows the empty state and points at the next task card', () => {
    const html = render(null, 'local:13');
    expect(html).toContain('Current task');
    expect(html).toContain('No task in progress.');
    expect(html).toContain('Start work from the next task card.');
  });

  it('says nothing is in todo when there is no next task', () => {
    const html = render(null, null);
    expect(html).toContain('Nothing in todo.');
    expect(html).not.toContain('Start work from the next task card.');
  });

  it('shows the key fields, the short worktree and the deferred lines', () => {
    const html = render(mockNow.currentTask, 'local:13');
    expect(html).toContain('local:12');
    expect(html).toContain('Add task tracking to fluid-coding');
    expect(html).toContain('in progress');
    expect(html).toContain('M1');
    expect(html).toContain('12-add-task-tracking');
    expect(html).toContain('title="/work/.fluid-coding/worktrees/local-12-1a2b3c4d"');
    expect(html).toContain('…/.fluid-coding/worktrees/local-12-1a2b3c4d');
    expect(html).toContain('>Copy<');
    expect(html).toContain('changed files: not available yet');
    expect(html).toContain('checkpoint: not available yet');
    expect(html).not.toContain('Reveal in Finder');
    expect(html).not.toContain('Mark in review');
  });

  it('links the worktree diff to the changes page', () => {
    const html = render(mockNow.currentTask, null);
    expect(html).toContain('Open worktree diff');
    expect(html).toContain(
      'href="/changes?worktree=%2Fwork%2F.fluid-coding%2Fworktrees%2Flocal-12-1a2b3c4d"',
    );
  });

  it('shows the in review pill for a task under review', () => {
    const task = mockNow.currentTask && { ...mockNow.currentTask, status: 'in_review' as const };
    const html = render(task, null);
    expect(html).toContain('in review');
    expect(html).not.toContain('in progress');
  });
});
