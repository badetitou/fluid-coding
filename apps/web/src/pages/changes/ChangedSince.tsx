import { Button } from '@/components/ui/button';

interface ChangedSinceProps {
  paths: readonly string[];
  onReview(path: string): void;
}

/** Files the reviewer had viewed that were edited again. Shown only when there are some. */
export function ChangedSince({ paths, onReview }: ChangedSinceProps) {
  const first = paths[0];
  if (first === undefined) return null;
  return (
    <div className="flex flex-wrap items-center justify-between gap-2 border-b bg-warning/10 px-3 py-2 text-sm text-warning max-[720px]:flex-nowrap max-[720px]:py-1" role="status">
      <span className="max-[720px]:min-w-0 max-[720px]:truncate">{paths.length === 1 ? '1 viewed file changed again' : `${paths.length} viewed files changed again`}</span>
      <Button type="button" variant="outline" size="xs" onClick={() => onReview(first)}>
        Review the delta
      </Button>
    </div>
  );
}
