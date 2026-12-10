import { statusLetter, statusOf, type ProgressMap } from './model';
import { ProgressTag, ViewedCheck } from './ViewedCheck';
import { fileItem, fileLabel, fileList, fileRow, fileStats, fileStatus } from './rowStyles';
import { cn } from '@/lib/utils';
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
    <ul className={fileList}>
      {files.map((file) => {
        const status = statusOf(statuses, file.path);
        return (
          <li key={file.path} className={fileRow({ progress: status })} data-progress={status}>
            <ViewedCheck path={file.path} status={status} onToggle={onToggle} />
            <button
              type="button"
              className={fileItem()}
              aria-current={file.path === selectedPath ? 'true' : undefined}
              title={file.path}
              onClick={() => onSelect(file.path)}
            >
              <span className={fileStatus({ kind: file.status })} aria-hidden="true">
                {statusLetter[file.status]}
              </span>
              <span className={cn(fileLabel, status === 'viewed' && 'text-muted-foreground')}>{file.path}</span>
              <ProgressTag status={status} />
              <span className={fileStats}>
                <span className="text-success">+{file.additions}</span>
                <span className="text-destructive">−{file.deletions}</span>
              </span>
            </button>
          </li>
        );
      })}
    </ul>
  );
}
