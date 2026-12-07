import { statusLetter, statusOf, type ProgressMap } from './model';
import { ProgressTag, ViewedCheck } from './ViewedCheck';
import type { FileChange } from '../../mock/data';

interface FileListProps {
  files: readonly FileChange[];
  selectedPath: string;
  statuses: ProgressMap;
  onSelect(path: string): void;
  onToggle(path: string): void;
}

/** Flat list: one row per changed file, a viewed checkbox beside each. */
export function FileList({ files, selectedPath, statuses, onSelect, onToggle }: FileListProps) {
  return (
    <ul className="file-list">
      {files.map((file) => {
        const status = statusOf(statuses, file.path);
        return (
          <li key={file.path} className="file-row" data-progress={status}>
            <ViewedCheck path={file.path} status={status} onToggle={onToggle} />
            <button
              type="button"
              className="file-item"
              aria-current={file.path === selectedPath ? 'true' : undefined}
              title={file.path}
              onClick={() => onSelect(file.path)}
            >
              <span className={`file-status is-${file.status}`} aria-hidden="true">
                {statusLetter[file.status]}
              </span>
              <span className="file-path">{file.path}</span>
              <ProgressTag status={status} />
              <span className="file-stats">
                <span className="diff-add">+{file.additions}</span>
                <span className="diff-del">−{file.deletions}</span>
              </span>
            </button>
          </li>
        );
      })}
    </ul>
  );
}
