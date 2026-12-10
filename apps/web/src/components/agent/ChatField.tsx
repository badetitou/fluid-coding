import { useEffect, useState, type ClipboardEvent, type ReactNode } from 'react';
import type { GeneralSettingsView } from '@fluid-coding/contracts';
import { setAttachmentDrops } from '../../lib/nativeShell';
import { AgentControls } from './AgentControls';
import { ChatComposer, type ChatComposerActions, type ChatComposerView } from './ChatComposer';

const fileChip = 'max-w-full truncate rounded-sm bg-card px-1.5 py-0.5 text-primary';

export interface ChatFieldView extends ChatComposerView {
  contextDisabled?: boolean;
  sendTitle?: string;
  sendAriaLabel?: string;
}

export interface ChatFieldActions extends Omit<ChatComposerActions, 'onPaste'> {
  onAgent(agentId: string): void;
  onModel(model: string): void;
  onStop?(): void;
}

export interface ChatFieldControls {
  settings: GeneralSettingsView | null;
  files: string[];
}

interface ChatFieldProps {
  view: ChatFieldView;
  actions: ChatFieldActions;
  controls: ChatFieldControls;
  /** Attachment chips shown above the controls (read-only list). */
  attachments?: ReactNode;
  /** Attach action placed on the controls row, same level as agent/model/send. */
  attach?: ReactNode;
  /** A paste in the prompt line; the dock hands in the attachment controller's handler. */
  onPaste?(event: ClipboardEvent<HTMLTextAreaElement>): void;
}

/** The full terminal-style chat field: prompt line, context popover and agent chips. */
export function ChatField({ view, actions, controls, attachments, attach, onPaste }: ChatFieldProps) {
  const [showContext, setShowContext] = useState(false);
  const { contextDisabled, sendTitle, sendAriaLabel, ...composerView } = view;

  // While this field is on screen, a file dropped on the window belongs to its message (ADR-0069).
  useEffect(() => {
    setAttachmentDrops(true);
    return () => setAttachmentDrops(false);
  }, []);

  return (
    <ChatComposer
      view={composerView}
      attachments={attachments}
      actions={{ onChange: actions.onChange, onSubmit: actions.onSubmit, onKeyDown: actions.onKeyDown,
        onPaste }}
      meta={<>
        {showContext && !contextDisabled ? (
          <div className="grid gap-1 rounded-md border bg-muted p-2.5 text-sm text-muted-foreground" aria-label="Attached context">
            <strong className="text-foreground">Workspace context</strong>
            <span>{controls.files.length} indexed files are available to the agent.</span>
            <div className="mt-1 flex flex-wrap gap-1">
              {controls.files.length === 0 ? <code className={fileChip}>no indexed files</code> : null}
              {controls.files.slice(0, 4).map((file) => <code key={file} className={fileChip}>{file}</code>)}
            </div>
          </div>
        ) : null}
        <AgentControls
          attach={attach}
          state={{ settings: controls.settings, files: controls.files.length,
            busy: Boolean(view.busy), canSend: view.canSend ?? true,
            contextOpen: showContext,
            contextDisabled,
            sendTitle, sendAriaLabel }}
          actions={{ onAgent: actions.onAgent, onModel: actions.onModel,
            onToggleContext: () => setShowContext((open) => !open), onRun: actions.onSubmit,
            onStop: actions.onStop }}
        />
      </>}
    />
  );
}
