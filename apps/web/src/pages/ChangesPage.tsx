import { useState } from 'react';
import { useLocation } from 'react-router-dom';
import type { ChangesViewMode } from '@fluid-coding/contracts';
import { ChangeBriefPanel } from '../components/ChangeBriefPanel';
import { DiffView } from '../components/DiffView';
import { EmptyState } from '../components/EmptyState';
import { PageHeader } from '../components/PageHeader';
import { Panel } from '../components/Panel';
import { Pill } from '../components/Pill';
import { formatSigned } from '../lib/format';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import { ChangesTree } from './changes/ChangesTree';
import { reviewBranchFromSearch, statusLetter, toggledFolder } from './changes/model';
import { useChangesViewMode } from './changes/useChangesViewMode';
import { useReviewFromQuery } from './changes/useReviewFromQuery';

const modes: ChangesViewMode[] = ['list', 'tree'];

export function ChangesPage() {
  const { fileChanges, fileTree, repo } = useWorkspace();
  const { mode, error, setMode } = useChangesViewMode();
  const reviewError = useReviewFromQuery(reviewBranchFromSearch(useLocation().search));
  const [selectedPath, setSelectedPath] = useState(fileChanges[0]?.path ?? '');
  const [collapsed, setCollapsed] = useState<ReadonlySet<string>>(() => new Set<string>());
  const selected = fileChanges.find((file) => file.path === selectedPath) ?? fileChanges[0];
  const totals = fileChanges.reduce(
    (sum, file) => ({
      additions: sum.additions + file.additions,
      deletions: sum.deletions + file.deletions,
    }),
    { additions: 0, deletions: 0 },
  );
  const empty = mode === 'tree' ? fileTree.length === 0 : fileChanges.length === 0;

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
          actions={
            <div className="segmented" role="group" aria-label="Changes view mode">
              {modes.map((option) => (
                <button
                  key={option}
                  type="button"
                  className="filter-btn"
                  data-active={mode === option}
                  aria-pressed={mode === option}
                  title={option === 'list' ? 'One row per changed file' : 'Group files by folder'}
                  onClick={() => setMode(option)}
                >
                  {option === 'list' ? 'List' : 'Tree'}
                </button>
              ))}
            </div>
          }
          flush
        >
          {error ? <p className="settings-error" role="alert">{error}</p> : null}
          {reviewError ? <p className="settings-error" role="alert">{reviewError}</p> : null}
          {empty ? (
            <EmptyState title="No changes" detail="The working tree matches the base ref." />
          ) : mode === 'tree' ? (
            <ChangesTree
              nodes={fileTree}
              collapsed={collapsed}
              selectedPath={selected?.path ?? ''}
              onToggle={(path) => setCollapsed((current) => toggledFolder(current, path))}
              onSelect={setSelectedPath}
            />
          ) : (
            <ul className="file-list">
              {fileChanges.map((file) => (
                <li key={file.path}>
                  <button
                    type="button"
                    className="file-item"
                    aria-current={file.path === selected?.path ? 'true' : undefined}
                    title={file.path}
                    onClick={() => setSelectedPath(file.path)}
                  >
                    <span className={`file-status is-${file.status}`} aria-hidden="true">
                      {statusLetter[file.status]}
                    </span>
                    <span className="file-path">{file.path}</span>
                    <span className="file-stats">
                      <span className="diff-add">+{file.additions}</span>
                      <span className="diff-del">−{file.deletions}</span>
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          )}
          <div className="file-list-foot">
            <span>base · {repo.base ?? '—'}</span>
            <span>head · working tree</span>
          </div>
        </Panel>

        <div className="diff-column">
          {selected ? (
            <DiffView file={selected} />
          ) : (
            <EmptyState title="No diff" detail="The working tree matches the base ref." />
          )}
        </div>

        <aside className="brief-column" aria-label="Change brief">
          <div className="brief-sticky">
            <Panel title="Change brief" subtitle="facts before narrative" flush>
              <ChangeBriefPanel showActions />
            </Panel>
          </div>
        </aside>
      </div>
    </div>
  );
}
