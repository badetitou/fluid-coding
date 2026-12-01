import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { ModeSelector } from './ModeSelector';
import { MODE_HINT_ID } from './modeModel';

const render = (mode: 'auto' | 'ask' | 'task') =>
  renderToStaticMarkup(<ModeSelector mode={mode} projectName="demo" onChange={() => undefined} />);

describe('ModeSelector', () => {
  it('shows auto, Ask and Create a task as one group of pressed-state buttons', () => {
    const html = render('task');
    expect(html).toContain('role="group" aria-label="Agent mode"');
    const labels = [...html.matchAll(/<button[^>]*>([^<]+)<\/button>/g)].map((match) => match[1]);
    expect(labels).toEqual(['auto', 'Ask', 'Create a task']);
    expect(html.match(/aria-pressed="true"/g)).toHaveLength(1);
    expect(html).toMatch(/aria-pressed="true"[^>]*>Create a task</);
    expect(html).toContain(`id="${MODE_HINT_ID}"`);
    expect(html).toContain('drafts a task for demo');
  });

  it('presses the chosen agent chat mode and says what it does', () => {
    expect(render('ask')).toMatch(/aria-pressed="true"[^>]*>Ask</);
    expect(render('auto')).toMatch(/aria-pressed="true"[^>]*>auto</);
    expect(render('auto')).toContain('without asking');
  });

  it('reports the clicked mode', () => {
    const onChange = vi.fn();
    const tree = ModeSelector({ mode: 'task', projectName: 'demo', onChange });
    const group = tree.props.children[0];
    const buttons = group.props.children as Array<{ props: { onClick(): void } }>;
    buttons.forEach((button) => button.props.onClick());
    expect(onChange.mock.calls).toEqual([['auto'], ['ask'], ['task']]);
  });
});
