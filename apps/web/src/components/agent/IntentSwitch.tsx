import { INTENTS, INTENT_HINT_ID, intentHint, type DockIntent } from './intakeModel';

interface IntentSwitchProps {
  intent: DockIntent;
  projectName: string;
  onChange(intent: DockIntent): void;
}

/** Ask or Create a task: two explicit intents for the one panel input. Tab reaches each button. */
export function IntentSwitch({ intent, projectName, onChange }: IntentSwitchProps) {
  return (
    <div className="dock-intent">
      <div className="segmented dock-intent-switch" role="group" aria-label="What should the agent do">
        {INTENTS.map((item) => (
          <button key={item.id} type="button" className="filter-btn" data-active={intent === item.id}
            aria-pressed={intent === item.id} onClick={() => onChange(item.id)}>
            {item.label}
          </button>
        ))}
      </div>
      <p className="dock-intent-hint" id={INTENT_HINT_ID}>{intentHint(intent, projectName)}</p>
    </div>
  );
}
