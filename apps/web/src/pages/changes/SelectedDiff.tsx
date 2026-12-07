import type { AnnotationSource } from '../../components/diff/useDiffAnnotations';
import { DiffView } from '../../components/DiffView';
import { EmptyState } from '../../components/EmptyState';
import type { FileChange } from '../../mock/data';
import { statusOf, type ProgressMap } from './model';

interface SelectedDiffProps {
  file: FileChange | undefined;
  statuses: ProgressMap;
  source: AnnotationSource;
  onRetry: () => void;
}

/** The diff of the selected file, or the empty state; remounted per file so folds start collapsed. */
export function SelectedDiff({ file, statuses, source, onRetry }: SelectedDiffProps) {
  if (!file) return <EmptyState title="No diff" detail="The working tree matches the base ref." />;
  return (
    <DiffView
      key={file.path}
      file={file}
      source={source}
      changedSinceViewed={statusOf(statuses, file.path) === 'changed'}
      onRetry={onRetry}
    />
  );
}
