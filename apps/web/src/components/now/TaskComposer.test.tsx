import { renderToStaticMarkup } from 'react-dom/server';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it } from 'vitest';
import type { TaskIntakeQuestion } from '@fluid-coding/contracts';
import { initialComposerState } from '../../pages/now/taskComposer';
import type { TaskComposerController } from '../../pages/now/useTaskComposer';
import { WorkspaceFilesContext } from '../../hooks/useWorkspaceFiles';
import type { ChatSettingsController } from '../../hooks/useChatSettings';
import { mockGeneralView } from '../../lib/settingsMock';
import { TaskComposer } from './TaskComposer';

const controller: TaskComposerController = {
  ...initialComposerState,
  offline: false,
  setInput: () => undefined, send: () => undefined, answerQuestions: () => undefined,
  create: () => undefined, discard: () => undefined,
};
const chat: ChatSettingsController = {
  settings: mockGeneralView(), error: null, setProvider: () => undefined, setModel: () => undefined,
};
const workspace = {
  files: [{ path: 'apps/web/src/App.tsx', source: '' }],
  setSource: () => undefined,
  applyPatch: () => undefined,
  restoreSnapshot: () => null,
};

const markup = renderToStaticMarkup(
  <MemoryRouter>
    <WorkspaceFilesContext.Provider value={workspace}>
      <TaskComposer controller={controller} projectName="fluid-coding" chat={chat} />
    </WorkspaceFilesContext.Provider>
  </MemoryRouter>,
);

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

function renderWithQuestions() {
  return renderToStaticMarkup(
    <MemoryRouter>
      <WorkspaceFilesContext.Provider value={workspace}>
        <TaskComposer controller={{ ...controller, questions }} projectName="fluid-coding" chat={chat} />
      </WorkspaceFilesContext.Provider>
    </MemoryRouter>,
  );
}

describe('TaskComposer', () => {
  it('uses the shared agent field with its mode, provider and model selects', () => {
    expect(markup).toContain('aria-label="New task"');
    expect(markup).toContain('class="composer-input"');
    for (const label of ['Agent mode', 'LLM provider', 'Model', 'Workspace context', 'Task and agent settings']) {
      expect(markup).toContain(`aria-label="${label}"`);
    }
    expect(markup).toContain('aria-label="Send"');
    expect(markup).toContain('aria-label="Describe a task for this project"');
    expect(markup).toContain('placeholder="Describe a task for this project…"');
    expect(markup).toContain('class="composer-chip composer-chip-status">Creates in fluid-coding · ⌘ Enter');
  });

  it('stays an intake bar: no chat shell, history or new-conversation control', () => {
    expect(markup).not.toContain('aria-label="New conversation"');
    expect(markup).not.toContain('role="tablist"');
    expect(markup).not.toContain('history-view');
    expect(markup).toContain('class="task-intake-log home-composer-log"');
  });

  it('shows the question card and disables the text send while questions are open', () => {
    const html = renderWithQuestions();
    expect(html).toContain('aria-label="Answer the agent');
    expect(html).toContain('Answer the questions below');
    expect(html).toMatch(/class="send-button" disabled="" aria-label="Send"/);
    expect(html).toMatch(/<button type="submit" class="question-submit" disabled/);
  });
});
