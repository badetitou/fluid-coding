import type { ReactNode } from 'react';
import type { GeneralSettingsView } from '@fluid-coding/contracts';
import { agentOptions } from '../../settings/agentOptions';
import { DEFAULT_MODEL, providerModel } from '../../settings/model';
import { Icon } from '../Icon';

export interface AgentControlsState {
  settings: GeneralSettingsView | null;
  files: number;
  busy: boolean;
  canSend: boolean;
  contextOpen: boolean;
  /** Intake sends no files: keep the context chip visible but honest. */
  contextDisabled?: boolean;
  sendTitle?: string;
  sendAriaLabel?: string;
}

interface AgentControlsActions {
  onAgent(agentId: string): void;
  onModel(model: string): void;
  onToggleContext(): void;
  onRun(): void;
  /** Shown in place of Send while a run is busy; absent where a run cannot be stopped. */
  onStop?(): void;
}

interface AgentControlsProps { state: AgentControlsState; actions: AgentControlsActions; attach?: ReactNode; }

/** Compact terminal-style status row: provider, model, context, attach and send. The dock's mode selector sits above. */
export function AgentControls({ state, actions, attach }: AgentControlsProps) {
  const {
    settings, files, busy, canSend, contextOpen,
    contextDisabled, sendTitle, sendAriaLabel,
  } = state;
  const provider = settings?.providers.find((item) => item.id === settings.selected);
  const models = provider?.models ?? [];
  const model = provider ? providerModel(provider) : null;

  return (
    <div className="composer-meta">
      <div className="composer-chips">
        <label className="composer-chip composer-chip-select" data-kind="provider">
          <select
            aria-label="Agent"
            value={settings?.defaultAgent ?? ''}
            disabled={!settings}
            onChange={(event) => actions.onAgent(event.target.value)}
          >
            {!settings ? <option value="">loading…</option> : null}
            {settings
              ? agentOptions(settings.agents, settings.defaultAgent).map((item) => (
                  <option key={item.id} value={item.id} disabled={item.id === ''}>{item.label}</option>
                ))
              : null}
          </select>
        </label>
        <label className="composer-chip composer-chip-select" data-kind="model">
          <select
            aria-label="Model"
            value={model ?? DEFAULT_MODEL}
            disabled={models.length === 0}
            onChange={(event) => actions.onModel(event.target.value)}
          >
            <option value={DEFAULT_MODEL}>default</option>
            {models.map((item) => <option key={item} value={item}>{item}</option>)}
          </select>
        </label>
        <button type="button" className="composer-chip composer-chip-context" data-active={contextOpen}
          aria-label="Workspace context" aria-pressed={contextOpen} disabled={contextDisabled}
          title={contextDisabled ? 'Intake sends no files; context applies to coding runs' : undefined}
          onClick={actions.onToggleContext}>
          <span aria-hidden="true"><Icon name="context" size={14} /></span> {files}
        </button>
        {attach}
      </div>
      <div className="composer-meta-actions">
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
