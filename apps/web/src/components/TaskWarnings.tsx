import type { TaskWarning } from '@fluid-coding/contracts';
import { summarizeWarnings } from '../lib/taskWarnings';

interface TaskWarningsProps {
  warnings: TaskWarning[];
}

/** Strip above the board listing local issue files the server could not read cleanly. */
export function TaskWarnings({ warnings }: TaskWarningsProps) {
  const summary = summarizeWarnings(warnings);
  if (summary.count === 0) return null;
  return (
    <details className="task-warnings" role="status">
      <summary>{summary.headline}</summary>
      <ul>
        {summary.rows.map((row) => (
          <li key={row.id}>
            <code title={row.path}>{row.file}</code> {row.message}
          </li>
        ))}
      </ul>
    </details>
  );
}
