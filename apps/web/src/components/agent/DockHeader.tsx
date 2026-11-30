import { Icon } from '../Icon';

interface DockHeaderProps {
  configured: boolean;
  label: string;
  status: string;
  sheetFull: boolean;
  onNewConversation(): void;
  onToggleSheet(): void;
  onClose(): void;
}

/** Header of the agent dock: identity, new conversation, sheet toggle and close. */
export function DockHeader({ configured, label, status, sheetFull, onNewConversation, onToggleSheet, onClose }: DockHeaderProps) {
  return (
    <header className="dock-head">
      <div className="dock-identity">
        <span className="assistant-mark" aria-hidden="true"><Icon name="sparkle" size={18} /></span>
        <div><strong>Fluid Agent</strong><span>
          <i data-state={configured ? 'ready' : 'idle'} /> {status} · {label}
        </span></div>
      </div>
      <div className="dock-head-actions">
        <button type="button" className="icon-btn" onClick={onNewConversation}
          aria-label="New conversation" title="New conversation"><Icon name="plus" size={16} /></button>
        <button type="button" className="icon-btn dock-sheet-toggle" onClick={onToggleSheet}
          aria-pressed={sheetFull} title={sheetFull ? 'Show the page' : 'Expand'}
          aria-label={sheetFull ? 'Show the page behind the agent' : 'Expand the agent'}>
          <Icon name={sheetFull ? 'chevron-down' : 'chevron-up'} size={16} /></button>
        <button type="button" className="icon-btn" onClick={onClose} aria-label="Close agent dock">
          <Icon name="close" size={16} /></button>
      </div>
    </header>
  );
}
