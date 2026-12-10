import { type ClipboardEvent, type KeyboardEvent, type ReactNode } from 'react';
import type { GeneralSettingsView } from '@fluid-coding/contracts';
import { ChatField } from './ChatField';
import { MODE_HINT_ID } from './modeModel';
import { shouldSendOnEnter } from './composerModel';

interface AgentRunFormState {
  settings: GeneralSettingsView | null;
  prompt: string;
  busy: boolean;
  files: string[];
}

interface AgentRunFormActions {
  onPrompt(value: string): void;
  onAgent(agentId: string): void;
  onModel(model: string): void;
  onRun(): void;
  onStop(): void;
}

interface AgentRunFormProps {
  state: AgentRunFormState;
  actions: AgentRunFormActions;
  attachments?: ReactNode;
  attach?: ReactNode;
  onPaste?(event: ClipboardEvent<HTMLTextAreaElement>): void;
}

export function AgentRunForm({ state, actions, attachments, attach, onPaste }: AgentRunFormProps) {
  const submitShortcut = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (shouldSendOnEnter(event.key, event.shiftKey, event.nativeEvent.isComposing)) {
      event.preventDefault();
      actions.onRun();
    }
  };

  return (
    <ChatField
      attachments={attachments}
      attach={attach}
      onPaste={onPaste}
      view={{ value: state.prompt, label: 'Message to agent (Enter to send, Shift+Enter for a newline)',
        placeholder: 'Ask about the codebase, fix an issue, or review your changes…', describedBy: MODE_HINT_ID,
        busy: state.busy, canSend: Boolean(state.prompt.trim()) }}
      actions={{ onChange: actions.onPrompt, onSubmit: actions.onRun, onKeyDown: submitShortcut,
        onAgent: actions.onAgent, onModel: actions.onModel, onStop: actions.onStop }}
      controls={{ settings: state.settings, files: state.files }}
    />
  );
}
