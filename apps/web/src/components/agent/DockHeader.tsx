import { Plus, Sparkles } from 'lucide-react';
import { Button } from '@/components/ui/button';

interface DockHeaderProps {
  configured: boolean;
  label: string;
  status: string;
  onNewConversation(): void;
}

/** Header of the agent dock: identity and new conversation. */
export function DockHeader({ configured, label, status, onNewConversation }: DockHeaderProps) {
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
      </div>
    </header>
  );
}
