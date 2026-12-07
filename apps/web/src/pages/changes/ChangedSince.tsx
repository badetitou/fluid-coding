interface ChangedSinceProps {
  paths: readonly string[];
  onReview(path: string): void;
}

/** Files the reviewer had viewed that were edited again. Shown only when there are some. */
export function ChangedSince({ paths, onReview }: ChangedSinceProps) {
  const first = paths[0];
  if (first === undefined) return null;
  return (
    <div className="changed-since" role="status">
      <span>{paths.length === 1 ? '1 viewed file changed again' : `${paths.length} viewed files changed again`}</span>
      <button type="button" className="btn btn-small" onClick={() => onReview(first)}>
        Review the delta
      </button>
    </div>
  );
}
