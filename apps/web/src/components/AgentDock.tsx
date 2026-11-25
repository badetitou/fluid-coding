import { Link } from 'react-router-dom';
import { useAgentWorkbench } from '../hooks/useAgentWorkbench';
import { AgentActivity } from './agent/AgentActivity';
import { AgentRunForm } from './agent/AgentRunForm';
import { CheckpointPanel } from './agent/CheckpointPanel';
import { NarrativePanel } from './agent/NarrativePanel';
import { PatchList } from './agent/PatchList';
import { Pill } from './Pill';

interface AgentDockProps {
  onClose(): void;
}

export function AgentDock({ onClose }: AgentDockProps) {
  const workbench = useAgentWorkbench();
  const { state } = workbench;
  const patches = state.response?.patches ?? [];

  return (
    <aside className="agent-dock" id="agent-dock" aria-label="Agent dock">
      <header className="dock-head">
        <div className="dock-heading">
          <span className="dock-eyebrow">chat-driven editing</span>
          <div className="dock-title">
            <Pill tone="violet">{state.pluginId}</Pill>
            <span>{state.trust}</span>
          </div>
        </div>
        <button type="button" className="icon-btn" onClick={onClose} aria-label="Close agent dock">
          ×
        </button>
      </header>

      {state.error ? <p className="task-error dock-error">{state.error}</p> : null}
      {state.notice ? <p className="dock-notice">{state.notice}</p> : null}

      <div className="dock-scroll">
        <AgentRunForm
          state={{
            plugins: state.plugins,
            pluginId: state.pluginId,
            taskKey: state.taskKey,
            prompt: state.prompt,
            trust: state.trust,
            busy: state.busy,
          }}
          actions={{
            onPlugin: workbench.setPlugin,
            onTaskKey: workbench.setTaskKey,
            onPrompt: workbench.setPrompt,
            onTrust: workbench.setTrust,
            onRun: () => void workbench.run(),
          }}
        />
        <AgentActivity messages={state.response?.messages ?? []} agent={state.response?.agent} />
        <PatchList
          patches={patches}
          trust={state.trust}
          applied={state.applied}
          onApply={(patch) => void workbench.apply(patch)}
        />
        <CheckpointPanel
          checkpoints={state.checkpoints}
          onRestore={(checkpoint) => void workbench.restore(checkpoint)}
        />
        <NarrativePanel
          pluginId={state.narrativeId}
          response={state.narrative}
          busy={state.busy}
          onPlugin={workbench.setNarrativeId}
          onNarrate={() => void workbench.narrate()}
        />
      </div>

      <footer className="dock-foot">
        <span>patches · checkpoints · enrichment</span>
        <Link to="/agents">Agent settings</Link>
      </footer>
    </aside>
  );
}
