import type { TaskWarning } from '@fluid-coding/contracts';

export interface WarningRow {
  /** Stable React key: the file path plus its position among that file's warnings. */
  id: string;
  /** File name without its directory, e.g. `1-demo-videos.md`. */
  file: string;
  path: string;
  message: string;
}

export interface WarningSummary {
  count: number;
  headline: string;
  rows: WarningRow[];
}

/** The message repeats the path in backticks; the row already shows the file, so drop the echo. */
export function cleanMessage(warning: TaskWarning): string {
  return warning.message
    .replace(`invalid issue \`${warning.path}\`: `, 'invalid: ')
    .replace(`issue \`${warning.path}\`: `, '')
    .trim();
}

export function summarizeWarnings(warnings: TaskWarning[]): WarningSummary {
  const seen = new Map<string, number>();
  const rows = warnings.map((warning) => {
    const index = seen.get(warning.path) ?? 0;
    seen.set(warning.path, index + 1);
    return {
      id: `${warning.path}#${index}`,
      file: warning.path.split('/').pop() ?? warning.path,
      path: warning.path,
      message: cleanMessage(warning),
    };
  });
  const count = rows.length;
  const files = new Set(warnings.map((warning) => warning.path)).size;
  const headline =
    count === 0
      ? ''
      : `${count} problem${count === 1 ? '' : 's'} in ${files} issue file${files === 1 ? '' : 's'}`;
  return { count, headline, rows };
}
