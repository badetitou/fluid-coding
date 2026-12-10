import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { AgentQuestion, ToolActivity } from '@fluid-coding/contracts';
import { QuestionCard } from './QuestionCard';
import { ToolCalls } from './ToolCalls';

const question: AgentQuestion = { id: 'q1', items: [
  { key: 'a', header: 'Pick', question: 'Which one?', multiple: false, custom: true,
    options: [{ value: 'x', label: 'Ex', description: 'first' }] },
  { key: 'b', header: 'Many', question: 'Which ones?', multiple: true, custom: false,
    options: [{ value: 'y', label: 'Why', description: '' }] },
] };

describe('QuestionCard', () => {
  it('renders labelled groups, radio and checkbox options, a custom input and a disabled submit', () => {
    const html = renderToStaticMarkup(<QuestionCard conversationId="c1" question={question} />);
    expect(html.match(/<fieldset/g)).toHaveLength(2);
    expect(html).toContain('<legend><strong>Pick</strong> Which one?</legend>');
    expect(html).toContain('type="radio"');
    expect(html).toContain('type="checkbox"');
    expect(html.match(/type="text"/g)).toHaveLength(1);
    expect(html).toMatch(/<button[^>]*type="submit"[^>]*disabled=""/);
  });
});

describe('ToolCalls with a question', () => {
  const tool = (status: ToolActivity['status']): ToolActivity =>
    ({ id: 't', name: 'question', summary: '', status, question, position: 0 });
  it('shows the card only while running and with a conversation', () => {
    const show = (t: ToolActivity, id?: string) =>
      renderToStaticMarkup(<ToolCalls tools={[t]} conversationId={id} />).includes('question-card');
    expect(show(tool('running'), 'c1')).toBe(true);
    expect(show(tool('done'), 'c1')).toBe(false);
    expect(show(tool('running'))).toBe(false);
  });
});
