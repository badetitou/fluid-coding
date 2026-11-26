import { useState, type KeyboardEvent } from 'react';
import { Link } from 'react-router-dom';
import type {
  AgentTrustMode,
  GeneralSettingsView,
  LlmProviderId,
} from '@fluid-coding/contracts';
import type { AgentIdentity } from '../../lib/agentIdentity';
import { AgentControls } from './AgentControls';
import { shouldSendOnEnter } from './composerModel';

export interface AgentRunFormState {
  identity: AgentIdentity;
  settings: GeneralSettingsView | null;
  taskKey: string;
  prompt: string;
  trust: AgentTrustMode;
  busy: boolean;
  files: string[];
}

export interface AgentRunFormActions {
  onTaskKey(value: string): void;
  onPrompt(value: string): void;
  onTrust(value: AgentTrustMode): void;
  onProvider(id: LlmProviderId): void;
  onModel(model: string): void;
  onRun(): void;
}

interface AgentRunFormProps { state: AgentRunFormState; actions: AgentRunFormActions; }

export function AgentRunForm({ state, actions }: AgentRunFormProps) {
  const [showContext, setShowContext] = useState(false);
  const [showSettings, setShowSettings] = useState(false);
  const submitShortcut = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (shouldSendOnEnter(event.key, event.shiftKey, event.nativeEvent.isComposing)) {
      event.preventDefault();
      actions.onRun();
    }
  };

  return (
    <form className="agent-composer agent-dock-composer"
      onSubmit={(event) => { event.preventDefault(); actions.onRun(); }}>
      <div className="composer-input">
        <span className="composer-prompt-mark" aria-hidden="true">›</span>
        <textarea
          aria-label="Message to agent (Enter to send, Shift+Enter for a newline)"
          rows={2}
          value={state.prompt}
          onChange={(event) => actions.onPrompt(event.target.value)}
          onKeyDown={submitShortcut}
          placeholder="Ask about the codebase, fix an issue, or review your changes…"
        />
      </div>
      {showContext ? (
        <div className="composer-popover" aria-label="Attached context">
          <strong>Workspace context</strong>
          <span>{state.files.length} indexed files are available to the agent.</span>
          <div className="context-file-list">
            {state.files.slice(0, 4).map((file) => <code key={file}>{file}</code>)}
          </div>
        </div>
      ) : null}
      {showSettings ? (
        <div className="composer-popover composer-agent" aria-label="Task and active command">
          <strong>Active command</strong>
          <code>{state.identity.command || 'Choose a provider above.'}</code>
          <label>Issue<input value={state.taskKey} onChange={(event) => actions.onTaskKey(event.target.value)} /></label>
          <Link to="/settings">More settings</Link>
        </div>
      ) : null}
      <AgentControls
        state={{ trust: state.trust, settings: state.settings, files: state.files.length,
          busy: state.busy, canSend: Boolean(state.prompt.trim()),
          contextOpen: showContext, settingsOpen: showSettings }}
        actions={{ onTrust: actions.onTrust, onProvider: actions.onProvider, onModel: actions.onModel,
          onToggleContext: () => setShowContext((open) => !open),
          onToggleSettings: () => setShowSettings((open) => !open), onRun: actions.onRun }}
      />
    </form>
  );
}
