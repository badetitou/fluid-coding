import type { ReactNode } from 'react';

interface FoldProps {
  title: string;
  /** The one line shown in place of an empty block. */
  text: string;
  action?: ReactNode;
  id?: string;
}

/** An empty block folds to a single line: title, short sentence, optional action. */
export function Fold({ title, text, action, id }: FoldProps) {
  return (
    <section
      data-slot="now-fold"
      className="flex min-w-0 scroll-mt-3 flex-wrap items-baseline gap-3 rounded-lg border border-dashed px-4 py-2.5"
      id={id}
      aria-label={title}
    >
      <h2 className="text-base font-bold text-muted-foreground">{title}</h2>
      <span className="min-w-0 text-base text-muted-foreground [overflow-wrap:anywhere]">{text}</span>
      {action ? <span className="ml-auto">{action}</span> : null}
    </section>
  );
}
