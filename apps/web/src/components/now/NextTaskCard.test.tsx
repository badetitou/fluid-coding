import { renderToStaticMarkup } from 'react-dom/server';
import { MemoryRouter } from 'react-router-dom';
import type { Now } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { NextTaskCard } from './NextTaskCard';

type NextTask = NonNullable<Now['nextTask']>;

const task: NextTask = {
  key: 'local:2',
  title: 'Persist local tasks to .claude/issues',
  source: 'local',
  milestone: 'M0',
  labels: ['backend', 'tasks'],
  bodyExcerpt: 'POST /api/tasks adds the task in memory only.',
  moreTodo: 3,
};

function render(props: Partial<Parameters<typeof NextTaskCard>[0]> = {}): string {
  return renderToStaticMarkup(
    <MemoryRouter>
      <NextTaskCard
        task={task}
        promote={false}
        starting={false}
        startDisabledReason={null}
        onStart={() => undefined}
        {...props}
      />
    </MemoryRouter>,
  );
}

describe('NextTaskCard', () => {
  it('shows the empty state with a link to create a task', () => {
    const html = render({ task: null });
    expect(html).toContain('Nothing in todo.');
    expect(html).toContain('href="/tasks"');
    expect(html).toContain('New task');
    expect(html).not.toContain('Start work');
  });

  it('shows the task key, title, milestone, labels and todo pill', () => {
    const html = render();
    expect(html).toContain('<code class="now-task-key">local:2</code>');
    expect(html).toContain('Persist local tasks to .claude/issues');
    expect(html).toContain('milestone M0');
    expect(html).toContain('backend');
    expect(html).toContain('tasks');
    expect(html).toContain('>todo<');
    expect(html).toContain('Open in board →');
  });

  it('promotes the start action to primary when no task is in progress', () => {
    const html = render({ promote: true });
    expect(html).toContain('class="btn btn-primary"');
    expect(html).toContain('Start work');
  });

  it('keeps the start action plain when a task is already in progress', () => {
    const html = render({ promote: false });
    expect(html).toContain('class="btn"');
    expect(html).not.toContain('btn btn-primary');
  });

  it('disables the start action with the reason as tooltip', () => {
    const html = render({ startDisabledReason: 'Remote task is read-only' });
    expect(html).toContain('disabled=""');
    expect(html).toContain('title="Remote task is read-only"');
  });

  it('shows the starting label and disables the action while starting', () => {
    const html = render({ starting: true });
    expect(html).toContain('Starting…');
    expect(html).toContain('disabled=""');
  });

  it('shows the count of further todo tasks when there are some', () => {
    expect(render()).toContain('3 more todo');
    expect(render({ task: { ...task, moreTodo: 0 } })).not.toContain('more todo');
  });
});
