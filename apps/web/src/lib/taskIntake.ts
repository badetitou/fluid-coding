import type { TaskIntakeMessage } from '@fluid-coding/contracts';

/** Returns the transcript with one more turn; the input is never mutated. */
export function appendTurn(messages: TaskIntakeMessage[], message: TaskIntakeMessage): TaskIntakeMessage[] {
  return [...messages, message];
}

/**
 * The issue body with sub-tasks as a checklist. Forge issues have no sub-task API yet, so the
 * checklist is the only place they appear there.
 */
export function bodyWithSubtasks(body: string, subtasks: string[]): string {
  if (subtasks.length === 0) return body;
  const checklist = subtasks.map((subtask) => `- [ ] ${subtask}`).join('\n');
  return `${body.trimEnd()}\n\n## Sub-tasks\n${checklist}\n`;
}
