interface NowHeaderProps {
  title: string;
  refreshing: boolean;
  /** Opens the agent panel with Create a task selected. */
  onNewTask(): void;
}

export function NowHeader({ title, refreshing, onNewTask }: NowHeaderProps) {
  return (
    <header className="now-head">
      <div className="now-head-main">
        <h1 className="now-title" tabIndex={-1}>{title}</h1>
      </div>
      <div className="now-head-side">
        {refreshing ? (
          <span className="now-refresh" role="status">
            <span className="now-spinner" aria-hidden="true" />
            Refreshing
          </span>
        ) : null}
        <button type="button" className="btn btn-primary" onClick={onNewTask}>
          New task
        </button>
      </div>
    </header>
  );
}
