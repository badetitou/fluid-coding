import {
  AlertDialog, AlertDialogContent, AlertDialogDescription, AlertDialogFooter, AlertDialogHeader,
  AlertDialogTitle,
} from '@/components/ui/alert-dialog';
import { Button } from '@/components/ui/button';
import type { BranchDeleteDialogModel } from './model';

interface BranchDeleteDialogProps {
  model: BranchDeleteDialogModel;
  deleting: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}

/** Confirmation before a branch and its worktree are removed. Its lists inform; they do not block. */
export function BranchDeleteDialog({ model, deleting, onConfirm, onCancel }: BranchDeleteDialogProps) {
  return (
    <AlertDialog open onOpenChange={(open) => (open || deleting ? undefined : onCancel())}>
      <AlertDialogContent className="max-h-[calc(100dvh-2rem)] overflow-y-auto">
        <AlertDialogHeader>
          <AlertDialogTitle>{model.title}</AlertDialogTitle>
          <AlertDialogDescription>{model.warning}</AlertDialogDescription>
        </AlertDialogHeader>
        {model.lists.map((list) => (
          <div key={list.heading}>
            <p className="m-0 pb-1.5 text-sm text-muted-foreground">{list.heading}</p>
            <ul className="m-0 grid list-none gap-1 p-0 text-sm">
              {list.items.map((item) => (
                <li key={item}>
                  <code className="break-all">{item}</code>
                </li>
              ))}
              {list.hidden > 0 ? <li className="text-muted-foreground">and {list.hidden} more</li> : null}
            </ul>
          </div>
        ))}
        {model.note ? <p className="m-0 text-sm text-muted-foreground">{model.note}</p> : null}
        <AlertDialogFooter>
          <Button type="button" variant="outline" size="sm" autoFocus onClick={onCancel} disabled={deleting}>
            Cancel
          </Button>
          <Button type="button" variant="destructive" size="sm" onClick={onConfirm} disabled={deleting}>
            {deleting ? 'Deleting…' : model.confirmLabel}
          </Button>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
