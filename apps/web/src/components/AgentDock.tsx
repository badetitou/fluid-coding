import { useEffect, useRef, useState } from 'react';
import type { CSSProperties } from 'react';
import { Link } from 'react-router-dom';
import { useAgentWorkbench } from '../hooks/useAgentWorkbench';
import {
  conversationHandoffEvent,
  takePendingConversationHandoff,
  taskWorkStartedEvent,
  takePendingTaskWork,
  newTaskEvent,
  takePendingNewTask,
  showChangesEvent, takePendingShowChanges,
  type ConversationHandoff,
  type TaskWorkStarted,
} from '../lib/agentEvents';
import { agentIdentity } from '../lib/agentIdentity';
import { useIntake } from './agent/IntakeProvider';
import { toggledSheet, type DockSheet } from '../layout/dockSheet';
import { DockHeader } from './agent/DockHeader';
import { DockChat } from './agent/DockChat';
import { useDockMode } from './agent/useDockMode';
import { DockResizer } from './agent/DockResizer';
import { useDockWidth } from './agent/useDockWidth';
import { ChatHistory } from './agent/ChatHistory';
import { CheckpointPanel } from './agent/CheckpointPanel';
import { NarrativePanel } from './agent/NarrativePanel';
import { PatchList } from './agent/PatchList';

interface AgentDockProps { onClose(): void; }
type DockTab = 'chat' | 'changes' | 'history';

export function AgentDock({ onClose }: AgentDockProps) {
  const [tab, setTab] = useState<DockTab>('chat');
  const [sheet, setSheet] = useState<DockSheet>('peek');
  const workbench = useAgentWorkbench();
  const dockMode = useDockMode(workbench.setTrust);
  const { choose: chooseMode, showConversation } = dockMode;
  const [focusRequest, setFocusRequest] = useState(0);
  const intakeInput = useRef<HTMLTextAreaElement>(null);
  const intake = useIntake();
  const dockWidth = useDockWidth();
  const { state } = workbench;
  const patches = state.response?.patches ?? [];
  const identity = agentIdentity(state.settings);
  // A Start work run keeps its conversation pending after the request returned: that is still work.
  const running = state.busy || Boolean(state.turns.at(-1)?.pending);
  const status = running ? 'Working' : identity.configured ? 'Ready' : 'Setup needed';
  const dockStyle = { '--dock-width': `${dockWidth.width}px` } as CSSProperties;

  useEffect(() => {
    const showRun = (conversationId: string) => {
      setTab('chat');
      showConversation();
      void workbench.openSession(conversationId);
    };
    const onTaskWorkStarted = (event: Event) => {
      const detail = (event as CustomEvent<TaskWorkStarted>).detail;
      if (detail) {
        takePendingTaskWork();
        showRun(detail.conversationId);
      }
    };
    const onConversationHandoff = (event: Event) => {
      const detail = (event as CustomEvent<ConversationHandoff>).detail;
      if (detail) {
        takePendingConversationHandoff();
        showRun(detail.conversationId);
      }
    };
    // Home and Board "New task": Create a task, selected and focused, the panel as a full sheet on a phone.
    const showNewTask = () => {
      takePendingNewTask();
      setTab('chat');
      chooseMode('task');
      setSheet('full');
      setFocusRequest((count) => count + 1);
    };
    const showChanges = () => { takePendingShowChanges(); setTab('changes'); setSheet('full'); };
    if (takePendingNewTask()) showNewTask();
    else if (takePendingShowChanges()) showChanges();
    window.addEventListener(showChangesEvent, showChanges);
    window.addEventListener(newTaskEvent, showNewTask);
    const waitingWork = takePendingTaskWork();
    const waitingConversation = takePendingConversationHandoff();
    if (waitingWork) showRun(waitingWork.conversationId);
    if (waitingConversation) showRun(waitingConversation.conversationId);
    window.addEventListener(taskWorkStartedEvent, onTaskWorkStarted);
    window.addEventListener(conversationHandoffEvent, onConversationHandoff);
    return () => {
      window.removeEventListener(taskWorkStartedEvent, onTaskWorkStarted);
      window.removeEventListener(conversationHandoffEvent, onConversationHandoff);
      window.removeEventListener(newTaskEvent, showNewTask);
      window.removeEventListener(showChangesEvent, showChanges);
    };
  }, [workbench.openSession, chooseMode, showConversation]);

  // The field exists once the Chat tab shows the Create a task mode: focus it after that render.
  useEffect(() => {
    if (focusRequest > 0) intakeInput.current?.focus();
  }, [focusRequest]);

  return (
    <aside className="agent-dock" id="agent-dock" aria-label="AI coding assistant" data-sheet={sheet} style={dockStyle}>
      <DockResizer width={dockWidth.width} onResize={dockWidth.resize}
        onCommit={dockWidth.commit} onReset={dockWidth.reset} />
      <DockHeader configured={identity.configured} label={identity.label} status={status}
        sheetFull={sheet === 'full'} onNewConversation={() => { workbench.reset(); setTab('chat'); }}
        onToggleSheet={() => setSheet(toggledSheet)} onClose={onClose} />

      <nav className="dock-tabs" aria-label="Agent views">
        {(['chat', 'changes', 'history'] as DockTab[]).map((item) => (
          <button key={item} type="button" data-active={tab === item} onClick={() => setTab(item)}>
            {item === 'chat' ? 'Chat' : item === 'changes' ? 'Changes' : 'History'}
            {item === 'changes' && patches.length > 0 ? <b>{patches.length}</b> : null}
            {item === 'history' && state.sessions.length > 0 ? <b>{state.sessions.length}</b> : null}
          </button>
        ))}
      </nav>

      {state.error ? <p className="task-error dock-error">{state.error}</p> : null}
      {state.notice ? <p className="dock-notice">{state.notice}</p> : null}

      {tab === 'chat' ? (
        <DockChat workbench={workbench} intake={intake} mode={dockMode.mode} onMode={chooseMode}
          inputRef={intakeInput} onShowChanges={() => setTab('changes')} />
      ) : null}

      {tab === 'changes' ? (
        <div className="dock-scroll">
          <PatchList patches={patches} trust={state.trust} applied={state.applied}
            onApply={(patch) => void workbench.apply(patch)} />
          <CheckpointPanel checkpoints={state.checkpoints}
            onRestore={(checkpoint) => void workbench.restore(checkpoint)} />
          <NarrativePanel pluginId={state.narrativeId} response={state.narrative} busy={state.busy}
            onPlugin={workbench.setNarrativeId} onNarrate={() => void workbench.narrate()} />
        </div>
      ) : null}

      {tab === 'history' ? (
        <ChatHistory sessions={state.sessions} activeId={state.activeConversationId} running={running}
          onOpen={(id) => { void workbench.openSession(id); setTab('chat'); showConversation(); }}
          onRename={(id, title) => void workbench.renameSession(id, title)}
          onDelete={(id) => void workbench.deleteSession(id)} />
      ) : null}

      <footer className="dock-foot"><span>Context stays in this workspace</span><Link to="/agents">Configure</Link></footer>
    </aside>
  );
}
