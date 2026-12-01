import { DOCK_MODES, MODE_HINT_ID, modeHint, type DockMode } from './modeModel';

interface ModeSelectorProps {
  mode: DockMode;
  projectName: string;
  onChange(mode: DockMode): void;
}

/** auto · Ask · Create a task: the dock's one mode control. Tab reaches each button. */
export function ModeSelector({ mode, projectName, onChange }: ModeSelectorProps) {
  return (
    <div className="dock-mode">
      <div className="segmented dock-mode-switch" role="group" aria-label="Agent mode">
        {DOCK_MODES.map((item) => (
          <button key={item.id} type="button" className="filter-btn" data-mode={item.id}
            data-active={mode === item.id} aria-pressed={mode === item.id} onClick={() => onChange(item.id)}>
            {item.label}
          </button>
        ))}
      </div>
      <p className="dock-mode-hint" id={MODE_HINT_ID}>{modeHint(mode, projectName)}</p>
    </div>
  );
}
