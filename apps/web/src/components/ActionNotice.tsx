import { CircleAlert, X } from 'lucide-react';
import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';

interface ActionNoticeProps {
  message: string | null;
  onDismiss: () => void;
}

/** A failed board action, shown bottom-right until the user dismisses it. Renders nothing without one. */
export function ActionNotice({ message, onDismiss }: ActionNoticeProps) {
  if (!message) return null;
  return (
    <Alert
      variant="destructive"
      className="fixed right-5 bottom-5 z-[60] w-auto max-w-[min(360px,calc(100vw-2.5rem))] grid-cols-[1rem_1fr_auto] border-destructive/45 bg-popover shadow-lg animate-in fade-in-0 slide-in-from-bottom-2 motion-reduce:animate-none max-sm:right-3 max-sm:bottom-3"
    >
      <CircleAlert />
      <AlertDescription className="text-destructive [overflow-wrap:anywhere]">
        <p>{message}</p>
      </AlertDescription>
      <Button
        type="button"
        variant="ghost"
        size="icon-xs"
        className="-my-1 -mr-1.5 text-current"
        aria-label="Dismiss notification"
        onClick={onDismiss}
      >
        <X />
      </Button>
    </Alert>
  );
}
