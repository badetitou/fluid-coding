import type { ReactNode } from 'react';
import {
  agentTrustModeSchema,
  llmProviderIdSchema,
  type AgentTrustMode,
  type GeneralSettingsView,
  type LlmProviderId,
} from '@fluid-coding/contracts';
import { DEFAULT_MODEL, providerModel } from '../../settings/model';
import { Icon } from '../Icon';
import { Disclosure } from '../Disclosure';

export interface AgentControlsState {
  /** Run-level trust for this turn; distinct from the project default stored in the manifest. */
  trust: AgentTrustMode;
  settings: GeneralSettingsView | null;
  files: number;
  busy: boolean;
  canSend: boolean;
  contextOpen: boolean;
  settingsOpen: boolean;
  /** Home shows its intake hint here; the dock leaves it empty. */
  status?: string;
  /** Intake always proposes a draft and sends no files: keep the chips visible but honest. */
  trustDisabled?: boolean;
  contextDisabled?: boolean;
  sendTitle?: string;
  sendAriaLabel?: string;
  /** The dock's team picker chips; Home intake has none. */
  teamChips?: ReactNode;
  /** A team is chosen: the lead's own provider and model run, so those two selects do not apply. */
  teamActive?: boolean;
}

export interface AgentControlsActions {
  onTrust(value: AgentTrustMode): void;
  onProvider(id: LlmProviderId): void;
  onModel(model: string): void;
  onToggleContext(): void;
  onToggleSettings(): void;
  onRun(): void;
  /** Shown in place of Send while a run is busy; absent where a run cannot be stopped. */
  onStop?(): void;
}

interface AgentControlsProps { state: AgentControlsState; actions: AgentControlsActions; }

/** Same three values as `projectTrustSchema`, but this select changes only the current run. */
const modes: { value: AgentTrustMode; label: string }[] = [
  { value: 'propose', label: 'propose' },
  { value: 'edit', label: 'edit' },
  { value: 'auto', label: 'auto' },
];

/** Compact terminal-style status row: mode, provider, model, context and send. */
export function AgentControls({ state, actions }: AgentControlsProps) {
  const {
    trust, settings, files, busy, canSend, contextOpen, settingsOpen,
    status, trustDisabled, contextDisabled, sendTitle, sendAriaLabel, teamChips, teamActive,
  } = state;
  const overridden = teamActive ? 'The chosen team runs its lead with the lead\'s own provider and model' : undefined;
  const provider = settings?.providers.find((item) => item.id === settings.selected);
  const models = provider?.models ?? [];
  const model = provider ? providerModel(provider) : null;

  return (
    <div className="composer-meta">
      <div className="composer-lead">
        {status ? <span className="composer-chip composer-chip-status">{status}</span> : null}
        <Disclosure className="composer-details">
      <div className="composer-chips">
        <label className="composer-chip composer-chip-select" data-kind="mode">
          <select
            aria-label="Agent mode"
            value={trust}
            disabled={trustDisabled}
            title={trustDisabled ? 'Intake always proposes a draft for your review' : undefined}
            onChange={(event) => actions.onTrust(agentTrustModeSchema.parse(event.target.value))}
          >
            {modes.map((mode) => (
              <option key={mode.value} value={mode.value}>{mode.label}</option>
            ))}
          </select>
        </label>
        <label className="composer-chip composer-chip-select" data-kind="provider" data-overridden={teamActive || undefined}
          title={overridden}>
          <select
            aria-label="LLM provider"
            value={settings?.selected ?? ''}
            disabled={!settings || teamActive}
            onChange={(event) => actions.onProvider(llmProviderIdSchema.parse(event.target.value))}
          >
            {!settings ? <option value="">loading…</option> : null}
            {settings && !settings.selected ? <option value="">choose provider</option> : null}
            {settings?.providers.map((item) => (
              <option key={item.id} value={item.id}>{item.label}</option>
            ))}
          </select>
        </label>
        <label className="composer-chip composer-chip-select" data-kind="model" data-overridden={teamActive || undefined}
          title={overridden}>
          <select
            aria-label="Model"
            value={model ?? DEFAULT_MODEL}
            disabled={models.length === 0 || teamActive}
            onChange={(event) => actions.onModel(event.target.value)}
          >
            <option value={DEFAULT_MODEL}>default</option>
            {models.map((item) => <option key={item} value={item}>{item}</option>)}
          </select>
        </label>
        {teamChips}
        <button type="button" className="composer-chip composer-chip-context" data-active={contextOpen}
          aria-label="Workspace context" aria-pressed={contextOpen} disabled={contextDisabled}
          title={contextDisabled ? 'Intake sends no files; context applies to coding runs' : undefined}
          onClick={actions.onToggleContext}>
          <span aria-hidden="true"><Icon name="context" size={14} /></span> {files}
        </button>
      </div>
        </Disclosure>
      </div>
      <div className="composer-meta-actions">
        <button type="button" className="composer-icon" aria-label="Task and agent settings"
          aria-pressed={settingsOpen} title="Task and agent settings" onClick={actions.onToggleSettings}><Icon name="settings" size={16} /></button>
        {busy && actions.onStop ? (
          <button type="button" className="send-button stop-button" aria-label="Stop the running agent"
            title="Stop the running agent" onClick={actions.onStop}>■</button>
        ) : (
          <button type="submit" className="send-button" disabled={busy || !canSend}
            aria-label={sendAriaLabel ?? 'Send message'}
            title={sendTitle ?? 'Send with Enter · Shift+Enter for a newline'}>
            {busy ? '•••' : <Icon name="send" size={16} />}
          </button>
        )}
      </div>
    </div>
  );
}
