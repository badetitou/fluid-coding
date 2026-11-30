import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { TaskIntakeQuestion } from '@fluid-coding/contracts';
import { IntakeQuestionCard } from './IntakeQuestionCard';

const questions: TaskIntakeQuestion[] = [{
  id: 'q1',
  items: [
    {
      key: 'screen', header: 'Screen', question: 'Where should it live?',
      multiple: true, custom: true,
      options: [
        { value: 'board', label: 'Task board', description: 'Near the filters' },
        { value: 'home', label: 'Now', description: '' },
      ],
    },
    {
      key: 'format', header: 'Format', question: 'Which format?',
      multiple: false, custom: false,
      options: [
        { value: 'csv', label: 'CSV', description: '' },
        { value: 'tsv', label: 'TSV', description: '' },
      ],
    },
  ],
}];

describe('IntakeQuestionCard', () => {
  it('renders radios, checkboxes and custom text with one disabled submit', () => {
    const html = renderToStaticMarkup(<IntakeQuestionCard questions={questions} onSubmit={() => undefined} />);
    expect(html).toContain('aria-label="Answer the agent');
    expect(html).toContain('<legend><strong>Screen</strong> Where should it live?</legend>');
    expect(html).toContain('type="checkbox"');
    expect(html).toContain('type="radio"');
    expect(html).toContain('Near the filters');
    expect(html.match(/type="text"/g)).toHaveLength(1);
    expect(html.match(/class="question-submit"/g)).toHaveLength(1);
    expect(html).toMatch(/<button type="submit" class="question-submit" disabled/);
  });

  it('hides itself when there is no question and freezes the fields while sending', () => {
    expect(renderToStaticMarkup(<IntakeQuestionCard questions={[]} onSubmit={() => undefined} />)).toBe('');
    const html = renderToStaticMarkup(
      <IntakeQuestionCard questions={questions} disabled onSubmit={() => undefined} />,
    );
    expect(html.match(/disabled=""/g)).toBeTruthy();
    expect(html).toContain('Sending…');
  });
});
