import type { FileChange } from '../../mock/data';
import type { PillTone } from '../Pill';
import { Pill } from '../Pill';

const statusTone: Record<FileChange['status'], PillTone> = {
  added: 'good',
  modified: 'warn',
  deleted: 'danger',
};

interface DiffHeaderProps {
  file: FileChange;
  wrap: boolean;
  onWrap: (wrap: boolean) => void;
}

/** Path, status, +/- totals and the scroll/wrap switch. */
export function DiffHeader({ file, wrap, onWrap }: DiffHeaderProps) {
  return (
    <header className="diff-head">
      <div className="diff-path">
        <code title={file.path}>{file.path}</code>
        <Pill tone={statusTone[file.status]}>{file.status}</Pill>
      </div>
      <div className="diff-totals">
        <span className="diff-add">+{file.additions}</span>
        <span className="diff-del">−{file.deletions}</span>
      </div>
      <div className="segmented diff-layout" role="group" aria-label="Diff line layout">
        <button type="button" aria-pressed={!wrap} onClick={() => onWrap(false)}>
          Scroll
        </button>
        <button type="button" aria-pressed={wrap} onClick={() => onWrap(true)}>
          Wrap
        </button>
      </div>
    </header>
  );
}
