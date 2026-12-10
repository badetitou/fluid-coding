import type { DiffFocus } from '../../components/diff/model';
import type { AnnotationSource } from '../../components/diff/useDiffAnnotations';
import { notesLine } from '../../components/diff/DiffNotesBar';
import { DiffView } from '../../components/DiffView';
import { EmptyState } from '../../components/EmptyState';
import type { FileChange } from '../../mock/data';
import { statusOf, type ProgressMap } from './model';

interface SelectedDiffProps {
  file: FileChange | undefined;
  statuses: ProgressMap;
  source: AnnotationSource;
  onRetry: () => void;
  /** A finding's anchor the reviewer followed here. */
  focus?: DiffFocus | null;
}

/** The diff of the selected file, or the empty state; remounted per file so folds start collapsed. */
export function SelectedDiff({ file, statuses, source, onRetry, focus = null }: SelectedDiffProps) {
  if (!file) return <EmptyState title="No diff" detail="The working tree matches the base ref." />;
  return (
    <>
      {focus && focus.path !== file.path ? (
        <p className={notesLine} role="status">
          {focus.path} is not in this diff (another repository, or unchanged). Showing {file.path} instead.
        </p>
      ) : null}
      <DiffView
      key={file.path}
      focus={focus ?? undefined}
      file={file}
      source={source}
      changedSinceViewed={statusOf(statuses, file.path) === 'changed'}
      onRetry={onRetry}
      />
    </>
  );
}
