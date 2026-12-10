/** A small indeterminate ring shown in the status bar while the Model processes a version (no fraction is known). */
export function ModelProgress() {
  return (
    <span role="status" aria-label="Model is processing a version" title="Model is processing a version" className="inline-flex items-center">
      <svg viewBox="0 0 16 16" className="size-3.5 text-primary motion-safe:animate-spin" aria-hidden="true">
        <circle cx="8" cy="8" r="6" fill="none" stroke="currentColor" strokeOpacity="0.25" strokeWidth="2" />
        <path d="M14 8a6 6 0 0 0-6-6" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" />
      </svg>
    </span>
  );
}
