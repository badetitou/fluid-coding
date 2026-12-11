import type { ChatSessionSummary, Task } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import {
  autoworkDisabledReason,
  creationNotice,
  groupByStatus,
  latestSessionForTask,
  nextStatus,
  openCount,
  parentLabel,
  sourceMark,
  taskDescription,
  taskOpenUrl,
  taskStatuses,
} from './tasks';

function task(overrides: Partial<Task>): Task {
  return {
    version: 1,
    key: 'local:1',
    source: 'local',
    number: 1,
    title: 'A task',
    body: '',
    status: 'todo',
    children: [],
    labels: [],
    assignees: [],
    autowork: false,
    createdAt: '2026-11-25T10:00:00Z',
    updatedAt: '2026-11-25T10:00:00Z',
    links: { changes: [], pullRequests: [] },
    ...overrides,
  };
}

describe('groupByStatus', () => {
  it('places every task in its status column and keeps all four columns', () => {
    const board = groupByStatus([
      task({ key: 'local:2', number: 2, status: 'todo' }),
      task({ key: 'local:3', number: 3, status: 'done' }),
      task({ key: 'local:4', number: 4, status: 'in_progress' }),
      task({ key: 'local:5', number: 5, status: 'in_review' }),
    ]);

    expect(Object.keys(board)).toEqual(taskStatuses);
    expect(board.todo.map((item) => item.key)).toEqual(['local:2']);
    expect(board.in_progress.map((item) => item.key)).toEqual(['local:4']);
    expect(board.in_review.map((item) => item.key)).toEqual(['local:5']);
    expect(board.done.map((item) => item.key)).toEqual(['local:3']);
  });

  it('sorts each column by task number, treating a missing number as zero', () => {
    const board = groupByStatus([
      task({ key: 'local:30', number: 30, status: 'todo' }),
      task({ key: 'local:10', number: 10, status: 'todo' }),
      task({ key: 'local:20', number: 20, status: 'todo' }),
      task({ key: 'local:without-number', number: undefined, status: 'todo' }),
    ]);

    expect(board.todo.map((item) => item.key)).toEqual([
      'local:without-number',
      'local:10',
      'local:20',
      'local:30',
    ]);
    expect(board.in_progress).toEqual([]);
  });
});

describe('sourceMark', () => {
  it('maps each source to its compact glyph', () => {
    expect(sourceMark('local')).toBe('⌂');
    expect(sourceMark('github')).toBe('◇');
    expect(sourceMark('gitlab')).toBe('◆');
  });
});

describe('taskDescription', () => {
  it('takes the first prose paragraph without Markdown headings', () => {
    expect(
      taskDescription(
        '## Context\nOne board across local, GitHub and GitLab.\nmore context\n\n## Acceptance criteria\n- [ ] API routes',
      ),
    ).toBe('One board across local, GitHub and GitLab. more context');
  });

  it('strips a leading checklist marker and returns empty for a headings-only body', () => {
    expect(taskDescription('- [x] Normalized task model\n- [ ] API routes')).toBe(
      'Normalized task model',
    );
    expect(taskDescription('## Context\n\n## Out of scope')).toBe('');
  });
});

describe('taskOpenUrl', () => {
  it('keeps http(s) issue URLs', () => {
    expect(taskOpenUrl('https://github.com/a/b/issues/12')).toBe(
      'https://github.com/a/b/issues/12',
    );
    expect(taskOpenUrl(undefined)).toBeNull();
  });

  it('refuses other schemes and malformed URLs', () => {
    expect(taskOpenUrl('javascript:alert(1)')).toBeNull();
    expect(taskOpenUrl('not a url')).toBeNull();
  });
});

describe('openCount', () => {
  it('counts every task that is not done', () => {
    expect(
      openCount([
        task({ key: 'local:1', status: 'todo' }),
        task({ key: 'local:2', status: 'in_progress' }),
        task({ key: 'local:3', status: 'in_review' }),
        task({ key: 'local:4', status: 'done' }),
      ]),
    ).toBe(3);
  });

  it('returns zero for an empty board or a fully done board', () => {
    expect(openCount([])).toBe(0);
    expect(openCount([task({ status: 'done' })])).toBe(0);
  });
});

describe('nextStatus', () => {
  it('advances one column at a time', () => {
    expect(nextStatus('todo')).toBe('in_progress');
    expect(nextStatus('in_progress')).toBe('in_review');
    expect(nextStatus('in_review')).toBe('done');
  });

  it('keeps done tasks in the last column', () => {
    expect(nextStatus('done')).toBe('done');
    expect(taskStatuses.at(-1)).toBe(nextStatus(taskStatuses.at(-1) ?? 'todo'));
  });
});

describe('latestSessionForTask', () => {
  const session = (id: string, taskKey: string, updatedAt: string): ChatSessionSummary => ({
    id,
    title: id,
    updatedAt,
    taskKey,
    agent: 'fluid',
    turnCount: 1,
    running: false,
    runState: 'idle',
    lastMessageTail: '',
    lastRunTools: { total: 0, searches: 0, edits: 0 }, lastRunSteps: [],
  });

  it('picks the newest conversation of the reviewed task only', () => {
    const sessions = [
      session('old', 'local:1', '2026-11-26T10:00:00Z'),
      session('other', 'local:2', '2026-11-27T10:00:00Z'),
      session('latest', 'local:1', '2026-11-27T09:00:00Z'),
    ];
    expect(latestSessionForTask(sessions, 'local:1')?.id).toBe('latest');
    expect(latestSessionForTask(sessions, 'local:3')).toBeNull();
  });
});

describe('creationNotice', () => {
  it('names the local board for a local issue', () => {
    expect(creationNotice(task({ key: 'local:14', source: 'local' }))).toBe(
      'Created local:14 in the local board.',
    );
  });

  it('names the forge for a remote issue', () => {
    expect(creationNotice(task({ key: 'github:o/r#4', source: 'github' }))).toBe(
      'Created github:o/r#4 on GitHub.',
    );
    expect(creationNotice(task({ key: 'gitlab:g/p#2', source: 'gitlab' }))).toBe(
      'Created gitlab:g/p#2 on GitLab.',
    );
  });
});

describe('archived tasks', () => {
  it('stay out of the board columns and the open count', () => {
    const tasks = [task({ key: 'local:1' }), task({ key: 'local:2', number: 2, status: 'archived' })];
    const board = groupByStatus(tasks);
    expect(Object.values(board).flat().map((item) => item.key)).toEqual(['local:1']);
    expect(openCount(tasks)).toBe(1);
    expect(nextStatus('archived')).toBe('archived');
  });
});

describe('autoworkDisabledReason', () => {
  it('allows autowork on local tasks in any status', () => {
    expect(autoworkDisabledReason({ source: 'local', status: 'in_progress' })).toBeNull();
  });

  it('allows autowork on an open Todo forge issue, whatever its labels or brief', () => {
    expect(autoworkDisabledReason({ source: 'github', status: 'todo' })).toBeNull();
    expect(autoworkDisabledReason({ source: 'gitlab', status: 'todo' })).toBeNull();
  });

  it('refuses closed or in-flight forge issues', () => {
    expect(autoworkDisabledReason({ source: 'github', status: 'done' })).toMatch(/open Todo/);
    expect(autoworkDisabledReason({ source: 'github', status: 'in_progress' })).toMatch(/open Todo/);
  });
});

describe('parentLabel', () => {
  it('shows the issue number of a forge parent and the key of a local one', () => {
    expect(parentLabel('github:badetitou/fluid-coding#135')).toBe('#135');
    expect(parentLabel('local:12')).toBe('local:12');
  });
});
