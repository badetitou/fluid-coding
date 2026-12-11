import type { Task, TaskDropResponse } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { dropColumnFor, dropNotice } from './taskDrop';

const task: Task = {
  version: 1,
  key: 'local:7',
  source: 'local',
  number: 7,
  title: 'Drop me',
  body: '',
  status: 'in_progress',
  children: [],
  labels: [],
  assignees: [],
  autowork: false,
  createdAt: '2026-11-27T10:00:00Z',
  updatedAt: '2026-11-27T10:00:00Z',
  links: { changes: [], pullRequests: [] },
};

describe('board drop columns', () => {
  it('maps doing, review and done to their actions and leaves todo without one', () => {
    expect(dropColumnFor('in_progress')).toBe('doing');
    expect(dropColumnFor('in_review')).toBe('review');
    expect(dropColumnFor('done')).toBe('done');
    expect(dropColumnFor('todo')).toBeNull();
  });
});

describe('drop notice', () => {
  it('names what a drop did and stays silent when nothing happened', () => {
    const response = (value: Partial<TaskDropResponse>): TaskDropResponse => ({ action: 'none', task, ...value });
    expect(dropNotice(response({ action: 'none' }))).toBeNull();
    expect(dropNotice(response({ action: 'review', reviewBranch: '7-drop-me' }))).toBe('Opened 7-drop-me in Changes.');
    expect(dropNotice(response({ action: 'orchestrate', orchestration: { parent: 'local:7', child: 'local:8' } }))).toBe(
      'Started sub-task local:8 of local:7 on its own branch.',
    );
    expect(
      dropNotice(response({ action: 'orchestrate', orchestration: { parent: 'local:7', idle: 'busy', message: 'Busy.' } })),
    ).toBe('Busy.');
    expect(dropNotice(response({ action: 'merge' }))).toBe('Merged the work of local:7 and closed it.');
    expect(dropNotice(response({ action: 'merge', openChildren: 3 }))).toBe(
      'Merged the work of local:7 and closed it. 3 sub-tasks still open.',
    );
    expect(dropNotice(response({ action: 'none', openChildren: 1 }))).toBe('1 sub-task still open.');
  });
});
