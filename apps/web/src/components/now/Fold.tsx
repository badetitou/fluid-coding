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
    <section className="now-fold" id={id} aria-label={title} tabIndex={id ? -1 : undefined}>
      <h2 className="now-fold-title">{title}</h2>
      <span className="now-fold-text">{text}</span>
      {action ? <span className="now-fold-action">{action}</span> : null}
    </section>
  );
}
