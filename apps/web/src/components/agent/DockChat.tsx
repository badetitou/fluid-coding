import type { RefObject } from 'react';
import type { AgentWorkbenchController } from '../../hooks/useAgentWorkbench';
import { useWorkspace } from '../../app/WorkspaceDataProvider';
import { useWorkspaceFiles } from '../../hooks/useWorkspaceFiles';
import { agentIdentity, displayAgent } from '../../lib/agentIdentity';
import type { TaskComposerController } from '../../pages/now/useTaskComposer';
import { Icon } from '../Icon';
import { AgentActivity } from './AgentActivity';
import { AgentRunForm } from './AgentRunForm';
import { AttachControl } from './AttachControl';
import { ChatWelcome } from './ChatWelcome';
import { ContextRing } from './ContextRing';
import { contextFill } from './contextModel';
import { IntakeComposer } from './IntakeComposer';
import { IntakePane } from './IntakePane';
import { ModeSelector } from './ModeSelector';
import { agentLabel } from './intakeModel';
import { isIntakeMode, type DockMode } from './modeModel';

interface DockChatProps {
  workbench: AgentWorkbenchController;
  intake: TaskComposerController;
  mode: DockMode;
  onMode(mode: DockMode): void;
  /** The Create a task field; the dock focuses it when Home or the Board ask for a new task. */
  inputRef: RefObject<HTMLTextAreaElement | null>;
  onShowChanges(): void;
}

/**
 * The Chat tab: one input, three modes. Create a task shows the intake; Ask and auto show the agent chat.
 * Both conversations stay alive while the mode changes.
 */
export function DockChat({ workbench, intake, mode, onMode, inputRef, onShowChanges }: DockChatProps) {
  const { repo } = useWorkspace();
  const workspace = useWorkspaceFiles();
  const { state } = workbench;
  const patches = state.response?.patches ?? [];
  const identity = agentIdentity(state.settings);
  // A Start work run keeps its conversation pending after the request returned: that is still work.
  const running = state.busy || Boolean(state.turns.at(-1)?.pending);
  const intakeShown = isIntakeMode(mode);

  return (
    <>
      <div className="dock-scroll chat-scroll">
        {intakeShown ? (
          <IntakePane controller={intake} agentLabel={agentLabel(state.settings)} />
        ) : (
          <>
            {state.turns.length === 0 && !state.submittedPrompt ? <ChatWelcome /> : null}
            <AgentActivity turns={state.turns} pendingPrompt={state.submittedPrompt}
              agent={displayAgent(state.response?.agent ?? state.settings?.defaultAgent ?? undefined, identity)} busy={running}
              conversationId={state.activeConversationId} />
            {patches.length > 0 ? (
              <button type="button" className="change-summary" onClick={onShowChanges}>
                <span className="change-summary-icon"><Icon name="diff" size={18} /></span>
                <span><strong>{patches.length} proposed change{patches.length === 1 ? '' : 's'}</strong>
                  <small>Review the diff before applying</small></span><b>Review</b>
              </button>
            ) : null}
          </>
        )}
      </div>
      <ModeSelector mode={mode} projectName={repo.name} onChange={onMode} />
      {intakeShown ? null : (
        <div className="context-meter-row">
          <ContextRing fill={contextFill(state.turns.at(-1)?.context)} />
        </div>
      )}
      {intakeShown ? (
        <IntakeComposer controller={intake} inputRef={inputRef}
          chat={{ settings: state.settings, error: null, setAgent: workbench.setAgent, setModel: workbench.setModel }} />
      ) : (
        <AgentRunForm state={{ settings: state.settings,
          prompt: state.prompt, busy: running, files: workspace.files.map((file) => file.path) }}
          actions={{ onPrompt: workbench.setPrompt,
            onAgent: workbench.setAgent,
            onModel: workbench.setModel, onRun: () => void workbench.run(), onStop: () => void workbench.stop() }}
          attach={<AttachControl state={workbench.attachments} onAttach={workbench.attach}
            onRemove={workbench.removeAttachment} />} />
      )}
    </>
  );
}
