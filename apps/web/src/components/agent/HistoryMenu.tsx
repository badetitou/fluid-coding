import { useState, type ReactNode } from 'react';
import { Link } from 'react-router-dom';
import { analysisHref } from '../../lib/analysisUrl';
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu';

interface HistoryMenuProps {
  id: string;
  open: boolean;
  /** The "⋯" button: the menu anchors to it, whether opened by click, keyboard or right-click. */
  trigger: ReactNode;
  onOpenChange(open: boolean): void;
  onRename(id: string): void;
  onDelete(id: string): void;
}

/** Action menu for one conversation row (Radix: Escape, outside click, arrows and focus return built in). */
export function HistoryMenu({ id, open, trigger, onOpenChange, onRename, onDelete }: HistoryMenuProps) {
  const [confirming, setConfirming] = useState(false);
  return (
    <DropdownMenu open={open} onOpenChange={(next) => { if (!next) setConfirming(false); onOpenChange(next); }}>
      <DropdownMenuTrigger asChild>{trigger}</DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="min-w-36">
        <DropdownMenuItem asChild><Link to={analysisHref([id])}>Analyze</Link></DropdownMenuItem>
        <DropdownMenuItem onSelect={() => onRename(id)}>Rename</DropdownMenuItem>
        {confirming ? (
          <DropdownMenuItem variant="destructive" onSelect={() => onDelete(id)}>Confirm delete</DropdownMenuItem>
        ) : (
          <DropdownMenuItem variant="destructive" onSelect={(event) => { event.preventDefault(); setConfirming(true); }}>
            Delete
          </DropdownMenuItem>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
