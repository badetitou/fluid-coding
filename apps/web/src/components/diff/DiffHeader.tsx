import type { FileChange } from '../../mock/data';
import type { PillTone } from '../Pill';
import { Pill } from '../Pill';
import { Segmented, type SegmentedOption } from '@/components/ui/segmented';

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

const layouts: SegmentedOption<'scroll' | 'wrap'>[] = [
  { value: 'scroll', label: 'Scroll' },
  { value: 'wrap', label: 'Wrap' },
];

/** Path, status, +/- totals and the scroll/wrap switch. */
export function DiffHeader({ file, wrap, onWrap }: DiffHeaderProps) {
  return (
    <header className="flex flex-wrap items-center justify-between gap-3 border-b border-line-soft px-3.5 py-2.5">
      <div className="flex min-w-0 items-center gap-2 font-mono">
        <code className="truncate" title={file.path}>
          {file.path}
        </code>
        <Pill tone={statusTone[file.status]}>{file.status}</Pill>
      </div>
      <div className="flex gap-2.5 text-sm">
        <span className="text-success">+{file.additions}</span>
        <span className="text-destructive">−{file.deletions}</span>
      </div>
      <Segmented value={wrap ? 'wrap' : 'scroll'} options={layouts} label="Diff line layout" onChange={(value) => onWrap(value === 'wrap')} />
    </header>
  );
}
