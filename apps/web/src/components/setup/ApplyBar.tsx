interface ApplyBarProps {
  canApply: boolean;
  applying: boolean;
  reason?: string;
  onApply(): void;
}

export function ApplyBar({ canApply, applying, reason, onApply }: ApplyBarProps) {
  return (
    <section className="panel" aria-label="Apply setup">
      <div className="panel-body">
        <div className="page-actions">
          <button
            type="button"
            className="btn btn-primary"
            disabled={!canApply || applying}
            onClick={onApply}
          >
            {applying ? 'Creating…' : 'Create project'}
          </button>
          <span className="panel-note">
            {reason ?? 'Writes .fluid-coding/project.json, updates the index and opens the map.'}
          </span>
        </div>
      </div>
    </section>
  );
}
