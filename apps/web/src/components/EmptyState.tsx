import type { ReactNode } from 'react';

interface EmptyStateProps {
  title: string;
  detail?: string;
  action?: ReactNode;
}

export function EmptyState({ title, detail, action }: EmptyStateProps) {
  return (
    <div className="empty-state">
      <span className="empty-mark" aria-hidden="true" />
      <strong>{title}</strong>
      {detail ? <p>{detail}</p> : null}
      {action ? <div className="empty-action">{action}</div> : null}
    </div>
  );
}
