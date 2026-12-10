import { CircleAlert } from 'lucide-react';
import { Alert, AlertDescription } from './ui/alert';

interface TaskStatusStripProps {
  /** Why CI states are missing, if the grouped read failed. */
  checksError: string | null;
  /** Why agent states may be stale, if the runs read failed. */
  runsError: string | null;
}

/** Quiet inline warnings above the board: the board stays usable, only some signals are missing. */
export function TaskStatusStrip({ checksError, runsError }: TaskStatusStripProps) {
  const rows = [
    checksError ? `CI status unavailable: ${checksError}` : null,
    runsError ? `Agent states may be stale: ${runsError}` : null,
  ].filter((row): row is string => row !== null);
  return (
    <>
      {rows.map((row) => (
        <Alert key={row} variant="destructive" className="px-3 py-2">
          <CircleAlert />
          <AlertDescription className="text-destructive">{row}</AlertDescription>
        </Alert>
      ))}
    </>
  );
}
