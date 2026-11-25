import { useState } from 'react';
import { ChangeBriefPanel } from '../components/ChangeBriefPanel';
import { DiffView } from '../components/DiffView';
import { EmptyState } from '../components/EmptyState';
import { PageHeader } from '../components/PageHeader';
import { Panel } from '../components/Panel';
import { Pill } from '../components/Pill';
import { formatSigned } from '../lib/format';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import type { FileChange } from '../mock/data';

const statusLetter: Record<FileChange['status'], string> = {
  added: 'A',
  modified: 'M',
  deleted: 'D',
};

export function ChangesPage() {
  const { fileChanges, repo } = useWorkspace();
  const [selectedPath, setSelectedPath] = useState(fileChanges[0]?.path ?? '');
  const selected = fileChanges.find((file) => file.path === selectedPath) ?? fileChanges[0];
  const totals = fileChanges.reduce(
    (sum, file) => ({
      additions: sum.additions + file.additions,
      deletions: sum.deletions + file.deletions,
    }),
    { additions: 0, deletions: 0 },
  );

  return (
    <div className="page">
      <PageHeader
        eyebrow={`${repo.base ?? 'base'} → working tree`}
        title="Changes"
        description="The unified diff, its structure impact and the tag proposals around it. Actions stay disabled in the read-only prototype."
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
          flush
        >
          <ul className="file-list">
            {fileChanges.map((file) => (
              <li key={file.path}>
                <button
                  type="button"
                  className="file-item"
                  aria-current={file.path === selected?.path ? 'true' : undefined}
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
