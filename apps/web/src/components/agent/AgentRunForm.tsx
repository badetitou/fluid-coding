import { useState, type KeyboardEvent } from 'react';
import type { AgentTrustMode, PluginManifest } from '@fluid-coding/contracts';

export interface AgentRunFormState {
  plugins: PluginManifest[];
  pluginId: string;
  taskKey: string;
  prompt: string;
  trust: AgentTrustMode;
  busy: boolean;
  files: string[];
}

export interface AgentRunFormActions {
  onPlugin(value: string): void;
  onTaskKey(value: string): void;
  onPrompt(value: string): void;
  onTrust(value: AgentTrustMode): void;
  onRun(): void;
}

interface AgentRunFormProps { state: AgentRunFormState; actions: AgentRunFormActions; }

const modes: { id: string; label: string; trust: AgentTrustMode }[] = [
  { id: 'ask', label: 'Ask', trust: 'propose' },
  { id: 'edit', label: 'Edit', trust: 'edit' },
  { id: 'review', label: 'Review', trust: 'propose' },
];

export function AgentRunForm({ state, actions }: AgentRunFormProps) {
  const [mode, setMode] = useState('ask');
  const [showContext, setShowContext] = useState(false);
  const [showSettings, setShowSettings] = useState(false);
  const plugins = state.plugins.length > 0 ? state.plugins : [{ id: state.pluginId, label: state.pluginId }];
  const submitShortcut = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.key === 'Enter' && (event.metaKey || event.ctrlKey)) {
      event.preventDefault();
      actions.onRun();
    }
  };

  return (
    <form className="agent-composer" onSubmit={(event) => { event.preventDefault(); actions.onRun(); }}>
      <div className="composer-modes" role="tablist" aria-label="Conversation mode">
        {modes.map((item) => (
          <button key={item.id} type="button" role="tab" aria-selected={mode === item.id}
            onClick={() => { setMode(item.id); actions.onTrust(item.trust); }}>
            {item.label}
          </button>
        ))}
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
        <div className="composer-popover composer-settings">
          <label>Agent<select value={state.pluginId} onChange={(event) => actions.onPlugin(event.target.value)}>
            {plugins.map((plugin) => <option key={plugin.id} value={plugin.id}>{plugin.label}</option>)}
          </select></label>
          <label>Issue<input value={state.taskKey} onChange={(event) => actions.onTaskKey(event.target.value)} /></label>
        </div>
      ) : null}
      <textarea aria-label="Message to agent" rows={3} value={state.prompt}
        onChange={(event) => actions.onPrompt(event.target.value)} onKeyDown={submitShortcut}
        placeholder="Ask about the codebase, fix an issue, or review your changes…" />
      <div className="composer-actions">
        <div className="composer-tools">
          <button type="button" className="composer-icon" title="Attach workspace context"
            aria-pressed={showContext} onClick={() => setShowContext((open) => !open)}>＋</button>
          <button type="button" className="context-chip" onClick={() => setShowContext((open) => !open)}>
            <span aria-hidden="true">◇</span> Workspace <b>{state.files.length}</b>
          </button>
          <button type="button" className="composer-icon" title="Agent and issue settings"
            aria-pressed={showSettings} onClick={() => setShowSettings((open) => !open)}>⚙</button>
        </div>
        <button type="submit" className="send-button" disabled={state.busy || !state.prompt.trim()}
          aria-label="Send message" title="Send (⌘ Enter)">{state.busy ? '•••' : '↑'}</button>
      </div>
      <div className="composer-status">
        <span>{state.pluginId}</span><span>·</span><span>{mode}</span><span>·</span><span>⌘ Enter to send</span>
      </div>
    </form>
  );
}
