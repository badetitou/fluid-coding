import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { ModeSelector } from './ModeSelector';

const render = (mode: 'auto' | 'ask' | 'task') =>
  renderToStaticMarkup(<ModeSelector mode={mode} projectName="demo" onChange={() => undefined} />);

describe('ModeSelector', () => {
  it('shows auto, Ask and Create a task as one group with a single selected choice', () => {
    const html = render('task');
    expect(html).toContain('aria-label="Agent mode"');
    const labels = [...html.matchAll(/<button[^>]*>([^<]+)<\/button>/g)].map((match) => match[1]);
    expect(labels).toEqual(['Auto', 'Ask', 'Create a task']);
    expect(html.match(/aria-checked="true"/g)).toHaveLength(1);
    expect(html).toMatch(/aria-checked="true"[^>]*>Create a task</);
  });

  it('selects the chosen agent chat mode', () => {
    expect(render('ask')).toMatch(/aria-checked="true"[^>]*>Ask</);
    expect(render('auto')).toMatch(/aria-checked="true"[^>]*>Auto</);
  });

  it('keeps the same bottom gap above the input in every mode', () => {
    for (const mode of ['auto', 'ask', 'task'] as const) {
      expect(render(mode)).toMatch(/^<div class="[^"]*\bpb-1\b[^"]*"/);
    }
  });

  it('reports the chosen mode and ignores a deselect', () => {
    const onChange = vi.fn();
    const tree = ModeSelector({ mode: 'task', projectName: 'demo', onChange });
    const group = tree.props.children as { props: { onValueChange(value: string): void } };
    ['auto', 'ask', '', 'task'].forEach((value) => group.props.onValueChange(value));
    expect(onChange.mock.calls).toEqual([['auto'], ['ask'], ['task']]);
  });
});
