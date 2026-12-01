interface MainDirtyAlertProps {
  files: string[];
  retrying: boolean;
  onRetry: () => void;
}

/** Shown above the decision bar when main has uncommitted changes: the task stays In review. */
export function MainDirtyAlert({ files, retrying, onRetry }: MainDirtyAlertProps) {
  return (
    <div className="settings-error decision-note decision-dirty" role="alert">
      <p>The main checkout has uncommitted changes, so nothing was merged. Commit or stash them, then retry. The task stays In review.</p>
      <ul>
        {files.map((file) => (
          <li key={file}>
            <code>{file}</code>
          </li>
        ))}
      </ul>
      <button type="button" className="btn btn-small" disabled={retrying} onClick={onRetry}>
        {retrying ? 'Retrying…' : 'Retry'}
      </button>
    </div>
  );
}
