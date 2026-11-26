import type { ReactNode } from 'react';

interface SetupDetailsProps {
  children: ReactNode;
}

/** Collapsed by default: opening it never changes the proposal that Create applies. */
export function SetupDetails({ children }: SetupDetailsProps) {
  return (
    <details className="setup-details">
      <summary className="setup-details-summary">
        Details
        <span className="panel-note">name, plugins, questions, or describe it in words</span>
      </summary>
      <div className="setup-details-body">{children}</div>
    </details>
  );
}
