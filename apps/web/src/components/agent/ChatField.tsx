import { useState, type ReactNode } from 'react';
import type { GeneralSettingsView, LlmProviderId } from '@fluid-coding/contracts';
import { AgentControls } from './AgentControls';
import { ChatComposer, type ChatComposerActions, type ChatComposerView } from './ChatComposer';

export interface ChatFieldView extends ChatComposerView {
  contextDisabled?: boolean;
  sendTitle?: string;
  sendAriaLabel?: string;
}

export interface ChatFieldActions extends ChatComposerActions {
  onProvider(id: LlmProviderId): void;
  onModel(model: string): void;
  onStop?(): void;
}

export interface ChatFieldControls {
  settings: GeneralSettingsView | null;
  files: string[];
  /** Team picker chips and whether a team is chosen (dock only). */
  teamChips?: ReactNode;
  teamActive?: boolean;
}

interface ChatFieldProps {
  view: ChatFieldView;
  actions: ChatFieldActions;
  controls: ChatFieldControls;
  /** Attachment control shown under the prompt line (the dock passes it; Home intake does not). */
  attach?: ReactNode;
}

/** The full terminal-style chat field: prompt line, context popover and agent chips. */
export function ChatField({ view, actions, controls, attach }: ChatFieldProps) {
  const [showContext, setShowContext] = useState(false);
  const { contextDisabled, sendTitle, sendAriaLabel, ...composerView } = view;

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
        <AgentControls
          state={{ settings: controls.settings, files: controls.files.length,
            busy: Boolean(view.busy), canSend: view.canSend ?? true,
            contextOpen: showContext,
            contextDisabled,
            teamChips: controls.teamChips, teamActive: controls.teamActive,
            sendTitle, sendAriaLabel }}
          actions={{ onProvider: actions.onProvider, onModel: actions.onModel,
            onToggleContext: () => setShowContext((open) => !open), onRun: actions.onSubmit,
            onStop: actions.onStop }}
        />
      </>}
    />
  );
}
