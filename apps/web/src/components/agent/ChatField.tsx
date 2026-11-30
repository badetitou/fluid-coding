import { useState, type ReactNode } from 'react';
import { Link } from 'react-router-dom';
import type { AgentTrustMode, GeneralSettingsView, LlmProviderId } from '@fluid-coding/contracts';
import { AgentControls } from './AgentControls';
import { ChatComposer, type ChatComposerActions, type ChatComposerView } from './ChatComposer';

export interface ChatFieldView extends ChatComposerView {
  trustDisabled?: boolean;
  contextDisabled?: boolean;
  sendTitle?: string;
  sendAriaLabel?: string;
}

export interface ChatFieldActions extends ChatComposerActions {
  onTrust(value: AgentTrustMode): void;
  onProvider(id: LlmProviderId): void;
  onModel(model: string): void;
  onStop?(): void;
}

export interface ChatFieldControls {
  trust: AgentTrustMode;
  settings: GeneralSettingsView | null;
  files: string[];
  command: string;
  /** Team picker chips and whether a team is chosen (dock only). */
  teamChips?: ReactNode;
  teamActive?: boolean;
}

interface ChatFieldProps {
  view: ChatFieldView;
  actions: ChatFieldActions;
  controls: ChatFieldControls;
  /** Extra rows in the gear popover; the dock adds its issue field, Home adds an intake note. */
  details?: ReactNode;
  /** Attachment control shown under the prompt line (the dock passes it; Home intake does not). */
  attach?: ReactNode;
}

/** The full terminal-style chat field: prompt line, context/settings popovers and agent chips. */
export function ChatField({ view, actions, controls, details, attach }: ChatFieldProps) {
  const [showContext, setShowContext] = useState(false);
  const [showSettings, setShowSettings] = useState(false);
  const { trustDisabled, contextDisabled, sendTitle, sendAriaLabel, ...composerView } = view;
  const command = controls.command || controls.settings?.effectiveCommand || '';

  return (
    <ChatComposer
      view={composerView}
      attach={attach}
      actions={{ onChange: actions.onChange, onSubmit: actions.onSubmit, onKeyDown: actions.onKeyDown }}
      meta={<>
        {showContext && !contextDisabled ? (
          <div className="composer-popover" aria-label="Attached context">
            <strong>Workspace context</strong>
            <span>{controls.files.length} indexed files are available to the agent.</span>
            <div className="context-file-list">
              {controls.files.length === 0 ? <code>no indexed files</code> : null}
              {controls.files.slice(0, 4).map((file) => <code key={file}>{file}</code>)}
            </div>
          </div>
        ) : null}
        {showSettings ? (
          <div className="composer-popover composer-agent" aria-label="Task and active command">
            <strong>Active command</strong>
            <code>{command || 'Choose a provider above.'}</code>
            {details}
            <Link to="/settings">More settings</Link>
          </div>
        ) : null}
        <AgentControls
          state={{ trust: controls.trust, settings: controls.settings, files: controls.files.length,
            busy: Boolean(view.busy), canSend: view.canSend ?? true,
            contextOpen: showContext, settingsOpen: showSettings,
            status: view.status, trustDisabled, contextDisabled,
            teamChips: controls.teamChips, teamActive: controls.teamActive,
            sendTitle: sendTitle ?? (view.status ? `Send · ${view.status}` : undefined), sendAriaLabel }}
          actions={{ onTrust: actions.onTrust, onProvider: actions.onProvider, onModel: actions.onModel,
            onToggleContext: () => setShowContext((open) => !open),
            onToggleSettings: () => setShowSettings((open) => !open), onRun: actions.onSubmit,
            onStop: actions.onStop }}
        />
      </>}
    />
  );
}
