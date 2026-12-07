import { useCallback, useEffect, useMemo, useState } from 'react';
import '../styles/diff-notes.css';
import '../styles/review-progress.css';
import { ChangeBriefPanel } from '../components/ChangeBriefPanel';
import { useDiffAnnotations } from '../components/diff/useDiffAnnotations';
import { EmptyState } from '../components/EmptyState';
import { PageHeader } from '../components/PageHeader';
import { Panel } from '../components/Panel';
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
    <div className="page">
      <PageHeader
        title="Changes"
        actions={
          <div className="header-pills">
            <Pill tone="warn" dot>
              {fileChanges.length} files
            </Pill>
            <Pill tone="good">{formatSigned(totals.additions)}</Pill>
            <Pill tone="danger">{formatSigned(-totals.deletions)}</Pill>
          </div>
        }
      />

      <div className="changes-layout">
        <Panel
          className="files-panel"
          title="Files"
          subtitle={`${fileChanges.length} changed · ${formatSigned(totals.additions - totals.deletions)} net`}
          actions={<ViewModeToggle mode={mode} onChange={setMode} />}
          flush
        >
          {error ? <p className="settings-error" role="alert">{error}</p> : null}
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
          <div className="file-list-foot">
            <span>base · {repo.base ?? '—'}</span>
            <span>head · working tree</span>
          </div>
        </Panel>

        <div className="diff-column">
          <SelectedDiff focus={focus} file={selected} statuses={progress.statuses} source={annotations} onRetry={retryAnnotations} />
        </div>

        <aside className="brief-column" aria-label="Change brief">
          <div className="brief-sticky">
            <Panel title="Change brief" subtitle="facts before narrative" flush>
              <ChangeBriefPanel />
            </Panel>
          </div>
        </aside>
      </div>
    </div>
  );
}
