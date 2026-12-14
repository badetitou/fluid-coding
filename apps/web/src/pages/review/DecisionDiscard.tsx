import type { Task } from '@fluid-coding/contracts';
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from '@/components/ui/alert-dialog';
import { Button } from '@/components/ui/button';
import { discardConfirmation } from './model';

interface DecisionDiscardProps {
  task: Task;
  busy: boolean;
  discarding: boolean;
  onDiscard: () => void;
}

/** Discard the branch behind a confirmation dialog. */
export function DecisionDiscard({ task, busy, discarding, onDiscard }: DecisionDiscardProps) {
  const confirmation = discardConfirmation(task);
  return (
    <AlertDialog>
      <AlertDialogTrigger asChild>
        <Button type="button" variant="destructive" className="max-[720px]:min-h-11 max-[720px]:flex-auto" disabled={busy}>
          {discarding ? 'Discarding…' : 'Discard branch'}
        </Button>
      </AlertDialogTrigger>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{confirmation.title}</AlertDialogTitle>
          <AlertDialogDescription>{confirmation.message}</AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Cancel</AlertDialogCancel>
          <AlertDialogAction variant="destructive" onClick={onDiscard}>
            {confirmation.confirmLabel}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
