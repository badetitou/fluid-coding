import { describe, expect, it } from 'vitest';
import { appendTurn, bodyWithSubtasks } from './taskIntake';

describe('task intake helpers', () => {
  it('appends a turn without mutating the transcript', () => {
    const first = [{ role: 'user' as const, content: 'Add export' }];
    const next = appendTurn(first, { role: 'assistant', content: 'Which format?' });
    expect(next).toHaveLength(2);
    expect(first).toHaveLength(1);
  });

  it('leaves the body alone when there are no sub-tasks', () => {
    expect(bodyWithSubtasks('## Context\n', [])).toBe('## Context\n');
  });

  it('adds sub-tasks as an unchecked checklist after the body', () => {
    expect(bodyWithSubtasks('## Context\n\n', ['Add button', 'Test export'])).toBe(
      '## Context\n\n## Sub-tasks\n- [ ] Add button\n- [ ] Test export\n',
    );
  });
});
