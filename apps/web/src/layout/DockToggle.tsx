import type { Ref } from 'react';

interface DockToggleProps {
  open: boolean;
  onToggle: () => void;
  buttonRef?: Ref<HTMLButtonElement>;
}

/** Icon-only top-bar control that shows or hides the AI chat side panel. */
export function DockToggle({ open, onToggle, buttonRef }: DockToggleProps) {
  const label = open ? 'Hide the AI chat panel' : 'Show the AI chat panel';
  return (
    <button
      ref={buttonRef}
      type="button"
      className={`icon-btn dock-toggle${open ? ' is-open' : ''}`}
      onClick={onToggle}
      aria-pressed={open}
      aria-controls="agent-dock"
      aria-label={label}
      title={label}
    >
      <svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">
        <rect x="3" y="4" width="18" height="16" rx="2" />
        <path d="M14 4v16M17 9h1.5M17 12.5h1.5" />
      </svg>
    </button>
  );
}
