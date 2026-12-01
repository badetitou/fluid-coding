import { type KeyboardEvent, type ReactNode } from 'react';
import type {
  AgentTrustMode,
  GeneralSettingsView,
  LlmProviderId,
} from '@fluid-coding/contracts';
import type { AgentIdentity } from '../../lib/agentIdentity';
import { useTeamPicker } from '../../hooks/useTeamPicker';
import { ChatField } from './ChatField';
import { TeamPicker } from './TeamPicker';
import { INTENT_HINT_ID } from './intakeModel';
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
        placeholder: 'Ask about the codebase, fix an issue, or review your changes…', status: '', describedBy: INTENT_HINT_ID,
        busy: state.busy, canSend: Boolean(state.prompt.trim()) }}
      actions={{ onChange: actions.onPrompt, onSubmit: actions.onRun, onKeyDown: submitShortcut,
        onTrust: actions.onTrust, onProvider: actions.onProvider, onModel: actions.onModel, onStop: actions.onStop }}
      controls={{ trust: state.trust, settings: state.settings, files: state.files,
        command: state.identity.command,
        teamChips: <TeamPicker picker={team} />, teamActive: team.team !== null }}
      details={<label>Issue<input value={state.taskKey} onChange={(event) => actions.onTaskKey(event.target.value)} /></label>}
    />
  );
}
