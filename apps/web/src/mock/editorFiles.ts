import type { WorkspaceFile } from '../lib/patches';

const parserSource = [
  'export function parse(input: string): string[] {',
  "  return input.split('\\n').filter((line) => line.trim().length > 0);",
  '}',
].join('\n');

const javaSource = [
  'package fluid.review;',
  '',
  'public final class ChangeReview {',
  '  private final String path;',
  '',
  '  public ChangeReview(String path) {',
  '    this.path = path;',
  '  }',
  '',
  '  public int score() {',
  '    return path.length();',
  '  }',
  '}',
].join('\n');

/** Files used by mock mode and by deterministic agent patches. */
export const mockEditorFiles: WorkspaceFile[] = [
  { path: 'src/review/parse.ts', source: parserSource },
  { path: 'src/review/ChangeReview.java', source: javaSource },
];
