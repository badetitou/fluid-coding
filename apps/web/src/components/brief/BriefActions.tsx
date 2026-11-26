export function BriefActions() {
  return (
    <div className="brief-actions">
      <button
        type="button"
        className="btn btn-primary"
        disabled
        title="Read-only prototype: applying a patch lands with the Rust workspace server."
      >
        Apply patch
      </button>
      <button
        type="button"
        className="btn"
        disabled
        title="Read-only prototype: revert needs a server-side checkpoint."
      >
        Revert
      </button>
      <button
        type="button"
        className="btn"
        disabled
        title="Read-only prototype: agent chat is not wired in M0."
      >
        Ask agent
      </button>
    </div>
  );
}
