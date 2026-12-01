import { renderToStaticMarkup } from 'react-dom/server';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it } from 'vitest';
import type { TaskIntakeQuestion } from '@fluid-coding/contracts';
import { initialComposerState } from '../../pages/now/taskComposer';
import type { TaskComposerController } from '../../pages/now/useTaskComposer';
import { IntakePane } from './IntakePane';
import { IntentSwitch } from './IntentSwitch';

const controller: TaskComposerController = {
  ...initialComposerState,
  offline: false,
  setInput: () => undefined, send: () => undefined, answerQuestions: () => undefined,
  create: () => undefined, discard: () => undefined,
};

const render = (patch: Partial<TaskComposerController>) => renderToStaticMarkup(
  <MemoryRouter><IntakePane controller={{ ...controller, ...patch }} agentLabel="Fluid Agent" /></MemoryRouter>,
);

describe('IntentSwitch', () => {
  it('shows both intents as pressed-state buttons', () => {
    const html = renderToStaticMarkup(<IntentSwitch intent="create" projectName="demo" onChange={() => undefined} />);
    expect(html).toContain('Ask');
    expect(html).toContain('Create a task');
    expect(html).toContain('aria-pressed="true"');
    expect(html).toContain('aria-pressed="false"');
    expect(html).toContain('drafts a task for demo');
  });
});

describe('IntakePane', () => {
  it('starts with an invitation, and says when the server is needed', () => {
    expect(render({})).toContain('Describe a task');
    expect(render({ offline: true })).toContain('Connect to the fluid-coding server');
  });

  it('renders the transcript and a proposed issue card with its actions', () => {
    const html = render({
      phase: 'proposed',
      messages: [{ role: 'user', content: 'Fix the redirect loop' }, { role: 'assistant', content: 'Here is a task.' }],
      draft: { title: 'Fix login redirect', body: 'Users loop.', subtasks: [] },
    });
    expect(html).toContain('Fix the redirect loop');
    expect(html).toContain('Fix login redirect');
    expect(html).toContain('Create task');
    expect(html).toContain('Discard');
    expect(html).toContain('aria-live="polite"');
  });

  it('renders the questions of the agent (ADR-0051) and the created notice with a board link', () => {
    const questions: TaskIntakeQuestion[] = [{
      id: 'q1',
      items: [{ key: 'screen', header: 'Screen', question: 'Where should it live?', multiple: false, custom: true,
        options: [{ value: 'board', label: 'Task board', description: '' }] }],
    }];
    const html = render({ questions, notice: { text: 'Created local:14.', key: 'local:14' } });
    expect(html).toContain('Where should it live?');
    expect(html).toContain('Created local:14.');
    expect(html).toContain('href="/tasks"');
  });
});
