import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';

interface MainDirtyAlertProps {
  files: string[];
  retrying: boolean;
  onRetry: () => void;
}

/** Shown above the decision bar when main has uncommitted changes: the task stays In review. */
export function MainDirtyAlert({ files, retrying, onRetry }: MainDirtyAlertProps) {
  return (
    <Alert variant="destructive" role="alert" className="px-3 py-2">
      <AlertDescription className="grid justify-items-start gap-1.5">
        <p>The main checkout has uncommitted changes, so nothing was merged. Commit or stash them, then retry. The task stays In review.</p>
        <ul className="m-0 max-h-30 list-disc overflow-auto pl-4.5">
          {files.map((file) => (
            <li key={file}>
              <code>{file}</code>
            </li>
          ))}
        </ul>
        <Button type="button" variant="outline" size="xs" disabled={retrying} onClick={onRetry}>
          {retrying ? 'Retrying…' : 'Retry'}
        </Button>
      </AlertDescription>
    </Alert>
  );
}
