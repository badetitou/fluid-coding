import { miller } from './miller';
import type { WorkspaceFile } from '../lib/patches';

const applyTagSource = miller.code.map((line) => line.text).join('\n');

const orphanSource = [
  "import type { TagAssignment } from '@fluid-coding/contracts';",
  '',
  'export function findOrphans(tags: TagAssignment[], keys: Set<string>): TagAssignment[] {',
  '  return tags.filter((tag) => !keys.has(tag.target.key));',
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

const pharoSource = [
  'TagStore >> applyTag: aTag [',
  '  | accepted |',
  '  accepted := aTag status = #rejected',
  '    ifTrue: [ aTag ]',
  '    ifFalse: [ aTag copy status: #accepted ].',
  '  ^ accepted',
  ']',
].join('\n');

/** Files exposed by the mock editor surface and by deterministic agent patches. */
export const mockEditorFiles: WorkspaceFile[] = [
  { path: 'src/tags/applyTag.ts', source: applyTagSource },
  { path: 'src/tags/orphans.ts', source: orphanSource },
  { path: 'src/review/ChangeReview.java', source: javaSource },
  { path: 'src/pharo/TagStore.class.st', source: pharoSource },
];
