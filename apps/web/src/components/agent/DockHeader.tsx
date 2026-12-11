import { ChevronDown, ChevronUp, Plus, Sparkles, X } from 'lucide-react';
import { Button } from '@/components/ui/button';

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
        <span className="assistant-mark" aria-hidden="true"><Sparkles className="size-[18px]" /></span>
        <div><strong>Fluid Agent</strong><span>
          <i data-state={configured ? 'ready' : 'idle'} /> {status} · {label}
        </span></div>
      </div>
      <div className="dock-head-actions">
        <Button type="button" variant="ghost" size="icon-sm" onClick={onNewConversation}
          aria-label="New conversation" title="New conversation"><Plus /></Button>
        <Button type="button" variant="ghost" size="icon-sm" className="dock-sheet-toggle in-data-[phone]:hidden" onClick={onToggleSheet}
          aria-pressed={sheetFull} title={sheetFull ? 'Show the page' : 'Expand'}
          aria-label={sheetFull ? 'Show the page behind the agent' : 'Expand the agent'}>
          {sheetFull ? <ChevronDown /> : <ChevronUp />}</Button>
        <Button type="button" variant="ghost" size="icon-sm" onClick={onClose} aria-label="Close agent dock">
          <X /></Button>
      </div>
    </header>
  );
}
