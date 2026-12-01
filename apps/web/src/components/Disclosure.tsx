import type { ReactNode } from 'react';

interface DisclosureProps {
  children: ReactNode;
  /** Summary text; defaults to "Details". */
  label?: string;
  /** Short hint after the label, hidden on narrow screens. */
  note?: string;
  className?: string;
}

/** The one collapsed-by-default "Details" section: native `<details>`, so Enter and Space toggle it. */
export function Disclosure({ children, label = 'Details', note, className }: DisclosureProps) {
  return (
    <details className={`setup-details ${className ?? ''}`.trim()}>
      <summary className="setup-details-summary">
        {label}
        {note ? <span className="panel-note">{note}</span> : null}
      </summary>
      <div className="setup-details-body">{children}</div>
    </details>
  );
}
