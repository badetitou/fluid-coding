import { describe, expect, it } from 'vitest';
import { taskDropRequestSchema, taskDropResponseSchema, taskPatchSchema, taskSchema } from './tasks';

const task = {
  version: 1,
  key: 'local:7',
  source: 'local',
  number: 7,
  title: 'Drop me',
  status: 'in_progress',
  createdAt: '2026-11-27T10:00:00Z',
  updatedAt: '2026-11-27T10:00:00Z',
};

describe('task drop contract', () => {
  it('accepts only the three action columns and defaults the handoff context', () => {
    expect(taskDropRequestSchema.parse({ column: 'doing' })).toEqual({
      column: 'doing',
      files: [],
      commands: [],
      rules: [],
    });
    expect(taskDropRequestSchema.safeParse({ column: 'todo' }).success).toBe(false);
    expect(taskDropRequestSchema.safeParse({ column: 'in_progress' }).success).toBe(false);
  });

  it('parses a started run and a review move, and refuses an unknown action', () => {
    const started = taskDropResponseSchema.parse({
      action: 'start',
      task,
      started: {
        branch: '7-drop-me',
        created: true,
        reused: false,
        worktree: '/tmp/worktree',
        conversationId: 'conv-1',
        agent: 'fluid',
      },
    });
    expect(started.started?.conversationId).toBe('conv-1');
    expect(taskDropResponseSchema.parse({ action: 'review', task, reviewBranch: '7-drop-me' }).reviewBranch).toBe(
      '7-drop-me',
    );
    const idle = taskDropResponseSchema.parse({
      action: 'orchestrate',
      task,
      orchestration: { parent: 'local:7', idle: 'busy', message: 'A sub-task is already in progress.' },
    });
    expect(idle.orchestration?.idle).toBe('busy');
    expect(taskPatchSchema.parse({ orchestration: 'stacked' }).orchestration).toBe('stacked');
    expect(taskSchema.parse(task).orchestration).toBeUndefined();
    expect(taskPatchSchema.safeParse({ orchestration: 'sideways' }).success).toBe(false);
    expect(taskDropResponseSchema.safeParse({ action: 'delete', task }).success).toBe(false);
  });
});
