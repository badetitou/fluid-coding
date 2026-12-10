import { cva } from 'class-variance-authority';

/** Row of the file list and the tree: a viewed checkbox cell and the file button. */
export const fileRow = cva('grid grid-cols-[32px_minmax(0,1fr)] items-stretch border-b border-line-soft', {
  variants: {
    progress: {
      changed: 'bg-warning/10 shadow-[inset_3px_0_0_var(--color-warning)]',
      viewed: '',
      skimmed: '',
      unviewed: '',
    },
  },
  defaultVariants: { progress: 'unviewed' },
});

export const fileItem = cva(
  'grid min-w-0 w-full cursor-pointer items-center gap-2 border-0 bg-transparent px-3 py-2 text-left text-sm outline-none hover:bg-secondary focus-visible:bg-secondary focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:ring-inset aria-[current=true]:bg-secondary aria-selected:bg-secondary',
  {
    variants: {
      layout: {
        list: 'grid-cols-[18px_minmax(0,1fr)_auto_auto]',
        tree: 'grid-cols-[14px_18px_minmax(0,1fr)_auto_auto]',
      },
    },
    defaultVariants: { layout: 'list' },
  },
);

export const fileStatus = cva('grid size-4 place-items-center rounded-sm font-mono text-xs font-bold', {
  variants: {
    kind: {
      added: 'bg-success/15 text-success',
      modified: 'bg-warning/15 text-warning',
      deleted: 'bg-destructive/15 text-destructive',
      folder: 'bg-info/15 text-info',
    },
  },
});

export const progressTag = cva('rounded-sm px-1.5 py-px text-xs whitespace-nowrap', {
  variants: {
    tone: {
      plain: 'bg-secondary text-(--ink-2)',
      changed: 'bg-warning/15 text-warning',
      skimmed: 'bg-info/15 text-info',
    },
  },
  defaultVariants: { tone: 'plain' },
});

export const fileList = 'max-h-[45vh] overflow-auto min-[721px]:max-h-[70vh]';
export const fileLabel = 'min-w-0 truncate font-mono text-sm';
export const fileStats = 'flex gap-1.5 text-xs whitespace-nowrap';
