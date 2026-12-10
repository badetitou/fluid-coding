import { useCallback, useEffect, useMemo, useState } from 'react';
import { ChangeBriefPanel } from '../components/ChangeBriefPanel';
import { useDiffAnnotations } from '../components/diff/useDiffAnnotations';
import { EmptyState } from '../components/EmptyState';
import { Panel } from '../components/Panel';
import { ViewShell } from '../components/view/ViewShell';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Pill } from '../components/Pill';
import { formatSigned } from '../lib/format';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { ChangedSince } from './changes/ChangedSince';
import { ChangesTree } from './changes/ChangesTree';
import { SelectedDiff } from './changes/SelectedDiff';
import { FileList } from './changes/FileList';
import {
  expandedFor,
  nextUnviewedPath,
  progressCounts,
  statusOf,
  toggledFolder,
  toggleOp,
} from './changes/model';
import { useDiffFocus } from './changes/useDiffFocus';
import { ProgressSummary } from './changes/ProgressSummary';
import { useChangesViewMode } from './changes/useChangesViewMode';
import { useNextUnviewedKey } from './changes/useNextUnviewedKey';
import { useReviewProgress } from './changes/useReviewProgress';
import { ViewModeToggle } from './changes/ViewModeToggle';

export function ChangesPage() {
  const { fileChanges, fileTree, repo } = useWorkspace();
  const { mode, error, setMode } = useChangesViewMode();
  const [selectedPath, setSelectedPath] = useState(fileChanges[0]?.path ?? '');
  const [collapsed, setCollapsed] = useState<ReadonlySet<string>>(() => new Set<string>());
  const selected = fileChanges.find((file) => file.path === selectedPath) ?? fileChanges[0];
  const paths = useMemo(() => fileChanges.map((file) => file.path), [fileChanges]);
  const progress = useReviewProgress(paths);
  const [annotations, retryAnnotations] = useDiffAnnotations();
  const counts = useMemo(() => progressCounts(paths, progress.statuses), [paths, progress.statuses]);
  const changedSince = useMemo(
    () => paths.filter((path) => statusOf(progress.statuses, path) === 'changed'),
    [paths, progress.statuses],
  );
  const totals = fileChanges.reduce(
    (sum, file) => ({ additions: sum.additions + file.additions, deletions: sum.deletions + file.deletions }),
    { additions: 0, deletions: 0 },
  );
  const empty = mode === 'tree' ? fileTree.length === 0 : fileChanges.length === 0;

  const select = useCallback((path: string) => {
    setSelectedPath(path);
    setCollapsed((current) => expandedFor(current, path));
  }, []);
  const focus = useDiffFocus(paths, select);
  const toggle = useCallback(
    (path: string) => progress.apply([toggleOp(path, statusOf(progress.statuses, path))]),
    [progress],
  );
  const goNext = useCallback(() => {
    const next = nextUnviewedPath(paths, progress.statuses, selected?.path ?? '');
    if (next) select(next);
  }, [paths, progress.statuses, selected?.path, select]);
  useNextUnviewedKey(progress.phase === 'ready' && !empty, goNext);

  // Keep the row the reviewer jumped to in view; `nearest` does not scroll when it is already visible.
  useEffect(() => {
    document
      .querySelector('.files-panel [aria-current="true"], .files-panel [aria-selected="true"]')
      ?.scrollIntoView({ block: 'nearest' });
  }, [selectedPath]);

  return (
    <ViewShell
      actions={
        <div className="flex flex-wrap items-center gap-2.5">
          <Pill tone="warn" dot>
            {fileChanges.length} files
          </Pill>
          <Pill tone="good">{formatSigned(totals.additions)}</Pill>
          <Pill tone="danger">{formatSigned(-totals.deletions)}</Pill>
        </div>
      }
    >

      <div className="grid grid-cols-1 items-start gap-4 min-[721px]:grid-cols-[minmax(200px,0.7fr)_minmax(0,1.3fr)] min-[1401px]:grid-cols-[minmax(220px,0.7fr)_minmax(0,1.35fr)_minmax(280px,0.9fr)]">
        <Panel
          className="files-panel min-[721px]:sticky min-[721px]:top-0 [&>[data-slot=card-header]]:flex-wrap"
          title="Files"
          subtitle={`${fileChanges.length} changed · ${formatSigned(totals.additions - totals.deletions)} net`}
          actions={<ViewModeToggle mode={mode} onChange={setMode} />}
          flush
        >
          {error ? (
            <Alert variant="destructive" role="alert" className="rounded-none border-x-0 px-3 py-2">
              <AlertDescription>{error}</AlertDescription>
            </Alert>
          ) : null}
          {empty ? null : (
            <ProgressSummary
              counts={counts}
              loading={progress.phase === 'loading'}
              error={progress.error}
              recovered={progress.recovered}
              onNext={goNext}
              onRetry={progress.retry}
            />
          )}
          <ChangedSince paths={changedSince} onReview={select} />
          {empty ? (
            <EmptyState title="No changes" detail="The working tree matches the base ref." />
          ) : mode === 'tree' ? (
            <ChangesTree
              nodes={fileTree}
              collapsed={collapsed}
              selectedPath={selected?.path ?? ''}
              onToggle={(path) => setCollapsed((current) => toggledFolder(current, path))}
              onSelect={select}
              statuses={progress.statuses}
              onMark={toggle}
            />
          ) : (
            <FileList
              files={fileChanges}
              selectedPath={selected?.path ?? ''}
              statuses={progress.statuses}
              onSelect={select}
              onToggle={toggle}
            />
          )}
          <div className="flex justify-between gap-2 border-t px-3 py-2.5 text-sm text-muted-foreground">
            <span>base · {repo.base ?? '—'}</span>
            <span>head · working tree</span>
          </div>
        </Panel>

        <div className="min-w-0">
          <SelectedDiff focus={focus} file={selected} statuses={progress.statuses} source={annotations} onRetry={retryAnnotations} />
        </div>

        <aside className="min-w-0 min-[1401px]:col-auto max-[1400px]:min-[721px]:col-span-full" aria-label="Change brief">
          <div className="min-[1401px]:sticky min-[1401px]:top-0">
            <Panel title="Change brief" subtitle="facts before narrative" flush>
              <ChangeBriefPanel />
            </Panel>
          </div>
        </aside>
      </div>
    </ViewShell>
  );
}
