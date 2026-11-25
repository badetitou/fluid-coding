import { taskStatusLabels, type Task, type TaskBrief, type TaskContext } from '@fluid-coding/contracts';

// Same extraction as `fluid_core::tasks::brief::make_brief`, for mock mode.

export function section(body: string, name: string): string {
  const lines = body.split('\n');
  const heading = `## ${name.toLowerCase()}`;
  const start = lines.findIndex((line) => line.trim().toLowerCase() === heading);
  if (start < 0) return '';
  const collected: string[] = [];
  for (const line of lines.slice(start + 1)) {
    if (line.trimStart().startsWith('## ')) break;
    collected.push(line);
  }
  return collected.join('\n').trim();
}

export function slugify(value: string): string {
  let slug = '';
  let previousDash = false;
  for (const char of value) {
    if (/[a-zA-Z0-9]/.test(char)) {
      slug += char.toLowerCase();
      previousDash = false;
    } else if (!previousDash && slug.length > 0) {
      slug += '-';
      previousDash = true;
    }
  }
  return slug.replace(/-+$/, '') || 'tag';
}

export function taskBrief(task: Task, context: TaskContext = {
  filesToRead: [],
  commands: [],
  rules: [],
}): TaskBrief {
  return {
    key: task.key,
    shortId: task.number ? `#${task.number}` : task.key,
    title: task.title,
    status: taskStatusLabels[task.status],
    context: section(task.body, 'Context'),
    acceptance: section(task.body, 'Acceptance criteria')
      .split('\n')
      .flatMap((line) => {
        const trimmed = line.trim();
        const match = /^- \[([ xX])\] (.+)$/.exec(trimmed);
        return match ? [{ text: match[2] ?? '', done: match[1]?.toLowerCase() === 'x' }] : [];
      }),
    outOfScope: section(task.body, 'Out of scope'),
    branch: task.branch ?? `${task.number ?? 0}-${slugify(task.title)}`,
    commitFooter: `Refs #${task.number ?? 0}`,
    filesToRead: context.filesToRead,
    commands: context.commands,
    rules: context.rules,
  };
}
