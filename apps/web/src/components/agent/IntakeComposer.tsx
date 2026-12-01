import { useEffect, useRef, type KeyboardEvent, type RefObject } from 'react';
import type { AgentTrustMode } from '@fluid-coding/contracts';
import { useWorkspaceFiles } from '../../hooks/useWorkspaceFiles';
import type { ChatSettingsController } from '../../hooks/useChatSettings';
import type { TaskComposerController } from '../../pages/now/useTaskComposer';
import { canSend, hasProposal, sendLabel, sendTitle, shortcutSends } from '../../pages/now/taskComposer';
import { ChatField } from './ChatField';
import { INTENT_HINT_ID } from './intakeModel';

interface IntakeComposerProps {
  controller: TaskComposerController;
  chat: ChatSettingsController;
  inputRef: RefObject<HTMLTextAreaElement | null>;
}

/** The panel field while Create a task is selected: it sends to the intake, not to a coding run. */
export function IntakeComposer({ controller, chat, inputRef }: IntakeComposerProps) {
  const { phase, offline, draft, set } = controller;
  const questions = controller.questions ?? [];
  const workspace = useWorkspaceFiles();
  const proposed = hasProposal(draft, set);
  const hadDraft = useRef(false);
  // The intake endpoint always runs in propose mode with no attached files; keep those chips honest.
  const trust: AgentTrustMode = 'propose';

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
      {chat.error ? <p className="dock-notice" role="alert">{chat.error}</p> : null}
      <ChatField
        view={{ value: controller.input, label: 'Describe a task (Cmd or Ctrl Enter to send)',
          placeholder: offline ? 'Connect to the fluid-coding server to use this' : 'Describe a task for this project…',
          disabled: offline, busy: phase === 'asking',
          canSend: canSend(controller.input, phase, offline, questions.length),
          inputRef, describedBy: INTENT_HINT_ID, trustDisabled: true, contextDisabled: true, sendAriaLabel: sendLabel(phase),
          sendTitle: sendTitle(offline, questions.length) }}
        actions={{ onChange: controller.setInput, onSubmit: controller.send, onKeyDown,
          onTrust: () => undefined, onProvider: chat.setProvider, onModel: chat.setModel }}
        controls={{ trust, settings: chat.settings, files: workspace.files.map((file) => file.path),
          command: chat.settings?.effectiveCommand ?? '' }}
      />
    </>
  );
}
