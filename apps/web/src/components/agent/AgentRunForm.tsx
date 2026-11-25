import type { AgentTrustMode, PluginManifest } from '@fluid-coding/contracts';

export interface AgentRunFormState {
  plugins: PluginManifest[];
  pluginId: string;
  taskKey: string;
  prompt: string;
  trust: AgentTrustMode;
  busy: boolean;
}

export interface AgentRunFormActions {
  onPlugin(value: string): void;
  onTaskKey(value: string): void;
  onPrompt(value: string): void;
  onTrust(value: AgentTrustMode): void;
  onRun(): void;
}

interface AgentRunFormProps {
  state: AgentRunFormState;
  actions: AgentRunFormActions;
}

const trustModes: AgentTrustMode[] = ['propose', 'edit', 'auto'];

export function AgentRunForm({ state, actions }: AgentRunFormProps) {
  const plugins = state.plugins.length > 0 ? state.plugins : [{ id: state.pluginId, label: state.pluginId }];
  return (
    <form
      className="run-form"
      onSubmit={(event) => {
        event.preventDefault();
        actions.onRun();
      }}
    >
      <div className="run-row">
        <label className="field" htmlFor="agent-plugin">
          Agent plugin
          <select
            id="agent-plugin"
            className="field-select"
            value={state.pluginId}
            onChange={(event) => actions.onPlugin(event.target.value)}
          >
            {plugins.map((plugin) => (
              <option key={plugin.id} value={plugin.id}>
                {plugin.label}
              </option>
            ))}
          </select>
        </label>
        <label className="field" htmlFor="agent-task">
          Task key
          <input
            id="agent-task"
            className="search-input"
            value={state.taskKey}
            onChange={(event) => actions.onTaskKey(event.target.value)}
          />
        </label>
      </div>
      <label className="field" htmlFor="agent-prompt">
        Prompt
        <textarea
          id="agent-prompt"
          rows={3}
          value={state.prompt}
          onChange={(event) => actions.onPrompt(event.target.value)}
          placeholder="Describe the change you want proposed"
        />
      </label>
      <div className="run-row">
        <label className="field" htmlFor="agent-trust">
          Trust
          <select
            id="agent-trust"
            className="field-select"
            value={state.trust}
            onChange={(event) => actions.onTrust(event.target.value as AgentTrustMode)}
          >
            {trustModes.map((mode) => (
              <option key={mode} value={mode}>
                {mode}
              </option>
            ))}
          </select>
        </label>
        <button type="submit" className="btn btn-primary run-button" disabled={state.busy}>
          {state.busy ? 'Running…' : 'Run agent'}
        </button>
      </div>
    </form>
  );
}
