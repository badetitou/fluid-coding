import { type KeyboardEvent, type ReactNode } from 'react';
import type { GeneralSettingsView, LlmProviderId } from '@fluid-coding/contracts';
import { useTeamPicker } from '../../hooks/useTeamPicker';
import { ChatField } from './ChatField';
import { TeamPicker } from './TeamPicker';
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
  onProvider(id: LlmProviderId): void;
  onModel(model: string): void;
  onRun(): void;
  onStop(): void;
}

interface AgentRunFormProps { state: AgentRunFormState; actions: AgentRunFormActions; attach?: ReactNode; }

export function AgentRunForm({ state, actions, attach }: AgentRunFormProps) {
  const team = useTeamPicker();
  const submitShortcut = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (shouldSendOnEnter(event.key, event.shiftKey, event.nativeEvent.isComposing)) {
      event.preventDefault();
      actions.onRun();
    }
  };

  return (
    <ChatField
      attach={attach}
      view={{ value: state.prompt, label: 'Message to agent (Enter to send, Shift+Enter for a newline)',
        placeholder: 'Ask about the codebase, fix an issue, or review your changes…', describedBy: MODE_HINT_ID,
        busy: state.busy, canSend: Boolean(state.prompt.trim()) }}
      actions={{ onChange: actions.onPrompt, onSubmit: actions.onRun, onKeyDown: submitShortcut,
        onProvider: actions.onProvider, onModel: actions.onModel, onStop: actions.onStop }}
      controls={{ settings: state.settings, files: state.files,
        teamChips: <TeamPicker picker={team} />, teamActive: team.team !== null }}
    />
  );
}
