import { CircleAlert } from 'lucide-react';
import { Alert, AlertDescription, AlertTitle } from '../ui/alert';
import { Button } from '../ui/button';

interface NowErrorBannerProps {
  message: string;
  onRetry: () => void;
}

/** Whole-request failure: shown instead of the cards when `/api/now` has no data to fall back on. */
export function NowErrorBanner({ message, onRetry }: NowErrorBannerProps) {
  return (
    <Alert variant="destructive" className="grid-cols-[1rem_1fr_auto] items-center gap-x-3 border-destructive bg-destructive/10 px-4 py-3.5">
      <CircleAlert />
      <div className="col-start-2 min-w-0">
        <AlertTitle className="line-clamp-none">Could not load /api/now</AlertTitle>
        <AlertDescription className="text-muted-foreground [overflow-wrap:anywhere]">
          <p>{message}</p>
        </AlertDescription>
      </div>
      <Button variant="outline" onClick={onRetry}>
        Retry
      </Button>
    </Alert>
  );
}
