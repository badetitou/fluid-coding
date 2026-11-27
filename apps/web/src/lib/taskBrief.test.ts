import type { Task, TaskContext } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { section, taskBrief } from './taskBrief';

function task(overrides: Partial<Task>): Task {
  return {
    version: 1,
    key: 'local:12',
    source: 'local',
    number: 12,
    title: 'Add task tracking',
    body: '',
    status: 'in_progress',
    children: [],
    labels: [],
    assignees: [],
    autowork: false,
    createdAt: '2026-11-25T10:00:00Z',
    updatedAt: '2026-11-25T10:00:00Z',
    links: { symbols: [], cells: [], changes: [], pullRequests: [] },
    ...overrides,
  };
}

const context: TaskContext = {
  filesToRead: ['AGENTS.md', 'crates/fluid-core/src/tasks'],
  commands: ['cargo test --workspace'],
  rules: ['one issue, one branch'],
};

describe('section', () => {
  const body = [
    '# Add task tracking',
    '',
    '## Context',
    'One board across three providers.',
    '',
    '## Acceptance criteria',
    '- [ ] Wire the board',
    '',
    '## Out of scope',
    'Chat editing.',
    '',
  ].join('\n');

  it('extracts a named section and stops at the next level-two heading', () => {
    expect(section(body, 'Context')).toBe('One board across three providers.');
    expect(section(body, 'Out of scope')).toBe('Chat editing.');
  });

  it('matches headings case-insensitively and tolerates surrounding whitespace', () => {
    expect(section('## CONTEXT  \n  Indented note\n', 'context')).toBe('Indented note');
  });

  it('returns an empty string when the heading is missing or has no content', () => {
    expect(section('no headings here', 'Context')).toBe('');
    expect(section('## Context\n\n## Acceptance criteria\n- [ ] Later\n', 'Context')).toBe('');
  });
});

describe('taskBrief acceptance criteria', () => {
  it('parses checkbox lines, keeps their order and ignores prose', () => {
    const brief = taskBrief(
      task({
        body: [
          '## Context',
          'Build the board.',
          '',
          '## Acceptance criteria',
          'These items matter:',
          '- [x] Normalized task model',
          '- [ ] API routes',
          '- [X] Tasks page',
          '- prose without a checkbox',
          '',
          '## Out of scope',
          'Hosted sync.',
        ].join('\n'),
      }),
      context,
    );

    expect(brief.context).toBe('Build the board.');
    expect(brief.outOfScope).toBe('Hosted sync.');
    expect(brief.acceptance).toEqual([
      { text: 'Normalized task model', done: true },
      { text: 'API routes', done: false },
      { text: 'Tasks page', done: true },
    ]);
  });

  it('produces an empty acceptance list when the section is absent or has no checkboxes', () => {
    expect(taskBrief(task({ body: '## Context\nOnly context.' })).acceptance).toEqual([]);
    expect(taskBrief(task({ body: '## Acceptance criteria\n\n' })).acceptance).toEqual([]);
  });
});

describe('taskBrief branch fallback', () => {
  it('keeps an explicit branch', () => {
    expect(taskBrief(task({ branch: '12-add-task-tracking' })).branch).toBe('12-add-task-tracking');
  });

  it('derives a slug from the number and title when no branch is set', () => {
    const brief = taskBrief(task({ number: 42, title: 'Créer le pont d’API !' }), context);

    expect(brief.branch).toBe('42-cr-er-le-pont-d-api');
    expect(brief.commitFooter).toBe('Refs #42');
    expect(brief.shortId).toBe('#42');
    expect(brief.key).toBe(task({}).key);
    expect(brief.filesToRead).toEqual(context.filesToRead);
    expect(brief.commands).toEqual(context.commands);
    expect(brief.rules).toEqual(context.rules);
  });

  it('uses the same status label and branch fallback as Rust', () => {
    const brief = taskBrief(task({ status: 'in_review', title: '!!!' }), context);
    expect(brief.status).toBe('In Review');
    expect(brief.branch).toBe('12-tag');
  });

  it('falls back to zero and the task key when number and branch are absent', () => {
    const brief = taskBrief(task({ key: 'local:root', number: undefined, title: 'Root task' }));

    expect(brief.branch).toBe('0-root-task');
    expect(brief.commitFooter).toBe('Refs #0');
    expect(brief.shortId).toBe('local:root');
  });
});
