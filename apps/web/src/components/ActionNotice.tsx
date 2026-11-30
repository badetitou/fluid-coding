import { Icon } from './Icon';

interface ActionNoticeProps {
  message: string | null;
  onDismiss: () => void;
}

/** A failed board action, shown bottom-right until the user dismisses it. Renders nothing without one. */
export function ActionNotice({ message, onDismiss }: ActionNoticeProps) {
  if (!message) return null;
  return (
    <div className="action-notice" role="alert">
      <p>{message}</p>
      <button type="button" className="action-notice-close" aria-label="Dismiss notification" onClick={onDismiss}>
        <Icon name="close" size={14} />
      </button>
    </div>
  );
}
