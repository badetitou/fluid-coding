import { useEffect, useRef, type ClipboardEvent, type KeyboardEvent, type ReactNode, type RefObject } from 'react';
import { useWorkspaceFiles } from '../../hooks/useWorkspaceFiles';
import type { ChatSettingsController } from '../../hooks/useChatSettings';
import type { TaskComposerController } from '../../pages/now/useTaskComposer';
import { canSend, hasProposal, sendLabel, sendTitle, shortcutSends } from '../../pages/now/taskComposer';
import { ChatField } from './ChatField';
import { MODE_HINT_ID } from './modeModel';

interface IntakeComposerProps {
  controller: TaskComposerController;
  chat: ChatSettingsController;
  inputRef: RefObject<HTMLTextAreaElement | null>;
  attachments?: ReactNode;
  attach?: ReactNode;
  onPaste?(event: ClipboardEvent<HTMLTextAreaElement>): void;
}

/** The panel field while Create a task is selected: it sends to the intake, not to a coding run. */
export function IntakeComposer({ controller, chat, inputRef, attachments, attach, onPaste }: IntakeComposerProps) {
  const { phase, offline, draft, set } = controller;
  const questions = controller.questions ?? [];
  const workspace = useWorkspaceFiles();
  const proposed = hasProposal(draft, set);
  const hadDraft = useRef(false);

  // When the proposal leaves (created or discarded) its card unmounts: send focus back to the field.
  useEffect(() => {
    if (proposed) {
      hadDraft.current = true;
    } else if (hadDraft.current) {
      hadDraft.current = false;
      inputRef.current?.focus();
    }
  }, [proposed, inputRef]);

  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    const { key, metaKey, ctrlKey } = event;
    if (shortcutSends({ key, metaKey, ctrlKey, isComposing: event.nativeEvent.isComposing })) {
      event.preventDefault();
      controller.send();
    }
  };

  return (
    <>
      {chat.error ? <p className="mx-3.5 mt-2.5 rounded-md border border-destructive/45 bg-destructive/10 px-2.5 py-2 text-sm text-destructive" role="alert">{chat.error}</p> : null}
      <ChatField
        attachments={attachments}
        attach={attach}
        onPaste={onPaste}
        view={{ value: controller.input, label: 'Describe a task (Cmd or Ctrl Enter to send)',
          placeholder: offline ? 'Connect to the fluid-coding server to use this' : 'Describe a task for this project…',
          disabled: offline, busy: phase === 'asking',
          canSend: canSend(controller.input, phase, offline, questions.length),
          inputRef, describedBy: MODE_HINT_ID, contextDisabled: true, sendAriaLabel: sendLabel(phase),
          sendTitle: sendTitle(offline, questions.length) }}
        actions={{ onChange: controller.setInput, onSubmit: controller.send, onKeyDown,
          onAgent: chat.setAgent, onModel: chat.setModel }}
        controls={{ settings: chat.settings, files: workspace.files.map((file) => file.path) }}
      />
    </>
  );
}
