import type { ComponentProps } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { TaskIntakeQuestion } from '@fluid-coding/contracts';
import { TaskIntakeChatView } from './TaskIntakeChatView';

const questions: TaskIntakeQuestion[] = [{
  id: 'q1',
  items: [{
    key: 'screen', header: 'Screen', question: 'Where should it live?',
    multiple: true, custom: true,
    options: [
      { value: 'board', label: 'Task board', description: '' },
      { value: 'home', label: 'Now', description: '' },
    ],
  }],
}];

function render(overrides: Partial<ComponentProps<typeof TaskIntakeChatView>> = {}) {
  return renderToStaticMarkup(<TaskIntakeChatView
    messages={[{ role: 'assistant', content: 'Which screen?' }]}
    questions={questions}
    input="typed follow-up"
    pending={false}
    error={null}
    onInput={() => undefined}
    onSend={() => undefined}
    onAnswer={() => undefined}
    {...overrides}
  />);
}

describe('TaskIntakeChatView (Board)', () => {
  it('shows the question card and disables both submits until an answer is sent', () => {
    const html = render();
    expect(html).toContain('Which screen?');
    expect(html).toContain('aria-label="Answer the agent');
    expect(html).toContain('type="checkbox"');
    expect(html).toContain('type="text"');
    expect(html).toMatch(/<button type="submit" class="question-submit" disabled/);
    expect(html).toMatch(/<button type="button" class="btn btn-primary btn-small" disabled/);
    expect(html).toMatch(/<textarea[^>]*disabled=""/);
  });

  it('keeps the ordinary intake field when the agent asked no questions', () => {
    const html = render({ questions: [] });
    expect(html).not.toContain('Answer the agent');
    expect(html).not.toMatch(/<textarea[^>]*disabled=""/);
    expect(html).not.toMatch(/<button type="button" class="btn btn-primary btn-small" disabled/);
  });
});
