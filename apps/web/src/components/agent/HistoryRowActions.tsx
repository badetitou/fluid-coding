import { useState } from 'react';
import { Link } from 'react-router-dom';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator, DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { analysisHref } from '../../lib/analysisUrl';

interface HistoryRowActionsProps {
  id: string;
  title: string;
  open: boolean;
  onOpenChange(open: boolean): void;
  onOpen(id: string): void;
  onRename(): void;
  onDelete(id: string): void;
}

/**
 * The ⋯ menu of one conversation row. The same menu opens from the button, from a right-click on the
 * row, and from the keyboard. Delete asks once more, as before.
 */
export function HistoryRowActions({ id, title, open, onOpenChange, onOpen, onRename, onDelete }: HistoryRowActionsProps) {
  const [confirming, setConfirming] = useState(false);
  return (
    <DropdownMenu open={open} onOpenChange={(next) => { if (!next) setConfirming(false); onOpenChange(next); }}>
      <DropdownMenuTrigger asChild>
        <Button type="button" variant="ghost" size="icon-xs" aria-label={`Actions for ${title}`}
          className="text-muted-foreground opacity-0 pointer-coarse:opacity-100 group-hover/row:opacity-100 focus-visible:opacity-100 data-[state=open]:opacity-100 aria-expanded:opacity-100">
          ⋯
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="min-w-40">
        <DropdownMenuItem onSelect={() => onOpen(id)}>Open chat</DropdownMenuItem>
        <DropdownMenuItem asChild><Link to={analysisHref([id])}>Analyze</Link></DropdownMenuItem>
        <DropdownMenuItem onSelect={onRename}>Rename</DropdownMenuItem>
        <DropdownMenuSeparator />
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
