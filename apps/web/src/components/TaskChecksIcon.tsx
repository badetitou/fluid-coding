import type { ChecksState } from '@fluid-coding/contracts';
import { taskCheckPresentation } from './taskChecks/model';

interface TaskChecksIconProps {
  state: ChecksState | undefined;
}

/** Pure CI glyph for a card: no fetching, no click, no detail. Three states have an icon. */
export function TaskChecksIcon({ state }: TaskChecksIconProps) {
  const presentation = taskCheckPresentation(state);
  if (!presentation) return null;
  return (
    <span
      className="task-ci-icon"
      data-glyph={presentation.glyph}
      data-tone={presentation.tone}
      role="img"
      aria-label={presentation.label}
      title={presentation.label}
    >
      <svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">
        {presentation.glyph === 'check' ? <path d="m5 13 4 4L19 7" /> : null}
        {presentation.glyph === 'cross' ? (
          <>
            <path d="M6 6 18 18" />
            <path d="M18 6 6 18" />
          </>
        ) : null}
        {presentation.glyph === 'spinner' ? <circle cx="12" cy="12" r="8" /> : null}
      </svg>
    </span>
  );
}
